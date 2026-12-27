//! Sends that can't be lost or cut, on real Postgres: a send's question, job,
//! queue entry and link are kept in one commit (sends racing for a chat's one live answer leave no question without
//! a job), a retry with the same key repairs a send that broke off before its job was kept instead of answering
//! `id: null`, a settled answer still carries its Approve card and Stop/Continue after a reload, and long asks,
//! answers and notes are kept whole or refused with a reason, never cut.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

async fn post(app: &Router, name: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/a/{name}"))
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(b.to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 24)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

struct Env {
    _pg: gtm_db::testing::TempPg,
    db: gtm_db::PgPool,
    co: String,
    user: String,
    cookie: String,
    app: Router,
}

async fn env() -> Option<Env> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres (set PG_BIN)");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 12).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Sendco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@sendco.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id)
        .bind(&co)
        .execute(&db)
        .await
        .expect("role");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    Some(Env {
        _pg: pg,
        db,
        co,
        user: ann.id,
        cookie,
        app,
    })
}

async fn orphans(db: &gtm_db::PgPool, co: &str) -> i64 {
    sqlx::query_scalar(
        "select count(*) from chat_message where company_id = $1::uuid and role = 'user' and job_id is null and client_key not like 'seed:%'",
    )
    .bind(co)
    .fetch_one(db)
    .await
    .expect("orphans")
}

#[tokio::test]
async fn a_retry_repairs_a_send_that_broke_off_before_its_job() {
    let Some(e) = env().await else { return };
    // An older version kept the question, then crashed before queueing its job: a question with no job.
    sqlx::query("insert into chat (company_id, id, user_id, agent, next_seq) values ($1::uuid, 'c-broke', $2::uuid, 'chief', 2)")
        .bind(&e.co)
        .bind(&e.user)
        .execute(&e.db)
        .await
        .expect("chat");
    sqlx::query("insert into chat_message (company_id, chat_id, seq, role, text, client_key) values ($1::uuid, 'c-broke', 1, 'user', 'Who are our best accounts?', 'send-broke-1')")
        .bind(&e.co)
        .execute(&e.db)
        .await
        .expect("question");
    // The screen's Retry sends the same key: it gets a job, not `id: null`.
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Who are our best accounts?", "chatId": "c-broke", "clientKey": "send-broke-1" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let id = r["id"].as_str().expect("a job, not null").to_owned();
    let (job, queued): (Option<String>, bool) = sqlx::query_as(
        "select m.job_id, exists (select 1 from pipeline.job_queue q where q.key = m.job_id) from chat_message m where m.company_id = $1::uuid and m.chat_id = 'c-broke' and m.seq = 1",
    )
    .bind(&e.co)
    .fetch_one(&e.db)
    .await
    .expect("linked");
    assert_eq!(
        job.as_deref(),
        Some(id.as_str()),
        "the question took the job"
    );
    assert!(queued, "the job is in the queue");
    // Again: the same job, nothing new.
    let (_, r2) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Who are our best accounts?", "chatId": "c-broke", "clientKey": "send-broke-1" }),
        &e.cookie,
    )
    .await;
    assert_eq!(r2["id"].as_str(), Some(id.as_str()));
    let n: i64 = sqlx::query_scalar(
        "select count(*) from chat_message where company_id = $1::uuid and chat_id = 'c-broke'",
    )
    .bind(&e.co)
    .fetch_one(&e.db)
    .await
    .expect("n");
    assert_eq!(n, 1);
    assert_eq!(orphans(&e.db, &e.co).await, 0);

    // A memory command that broke off the same way is finished on retry too.
    sqlx::query("insert into chat_message (company_id, chat_id, seq, role, text, client_key) values ($1::uuid, 'c-broke', 2, 'user', 'remember that our fiscal year starts in April', 'send-broke-2')")
        .bind(&e.co)
        .execute(&e.db)
        .await
        .expect("question 2");
    sqlx::query("update chat set next_seq = 3 where company_id = $1::uuid and id = 'c-broke'")
        .bind(&e.co)
        .execute(&e.db)
        .await
        .expect("seq");
    sqlx::query("update jobs set state = 'done' where company_id = $1::uuid")
        .bind(&e.co)
        .execute(&e.db)
        .await
        .expect("done");
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "remember that our fiscal year starts in April", "chatId": "c-broke", "clientKey": "send-broke-2" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(r["id"].is_string(), "{r}");
    assert_eq!(orphans(&e.db, &e.co).await, 0);
}

#[tokio::test]
async fn sends_racing_for_the_one_live_answer_leave_no_question_without_a_job() {
    let Some(e) = env().await else { return };
    for round in 0..3 {
        let chat = format!("c-race-{round}");
        let sends = (0..8).map(|i| {
            let (app, cookie, chat) = (e.app.clone(), e.cookie.clone(), chat.clone());
            async move {
                post(
                    &app,
                    "chief.ask",
                    json!({ "agent": "chief", "ask": format!("Question {i}"), "chatId": chat, "clientKey": format!("race-{round}-{i}") }),
                    &cookie,
                )
                .await
            }
        });
        let out = futures_util::future::join_all(sends).await;
        let ok: Vec<&Value> = out
            .iter()
            .filter(|(s, _)| *s == StatusCode::OK)
            .map(|(_, r)| r)
            .collect();
        assert_eq!(ok.len(), 1, "one live answer per chat: {out:?}");
        assert!(ok[0]["id"].is_string());
        for (s, r) in out.iter().filter(|(s, _)| *s != StatusCode::OK) {
            assert_eq!(*s, StatusCode::BAD_REQUEST, "{r}");
            assert_eq!(r["error"], gtm_areas::b::jobs::BUSY_CHAT, "{r}");
        }
        // The losers kept nothing: no question waiting forever for a job that never came.
        assert_eq!(orphans(&e.db, &e.co).await, 0, "round {round}");
        let kept: i64 = sqlx::query_scalar(
            "select count(*) from chat_message where company_id = $1::uuid and chat_id = $2 and role = 'user'",
        )
        .bind(&e.co)
        .bind(&chat)
        .fetch_one(&e.db)
        .await
        .expect("kept");
        assert_eq!(kept, 1);
    }
}

#[tokio::test]
async fn a_settled_answer_keeps_its_approve_card_and_continue() {
    let Some(e) = env().await else { return };
    let db = &e.db;
    sqlx::query("insert into chat (company_id, id, user_id, agent, next_seq) values ($1::uuid, 'c-cards', $2::uuid, 'chief', 3)")
        .bind(&e.co)
        .bind(&e.user)
        .execute(db)
        .await
        .expect("chat");
    let job = |progress: Value| {
        let (db, co, user) = (db.clone(), e.co.clone(), e.user.clone());
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into jobs (company_id, kind, state, input, progress, created_by, done_at) values ($1::uuid, 'chief.ask', 'done', '{\"chatId\": \"c-cards\"}', $2, $3::uuid, now()) returning id::text",
            )
            .bind(&co)
            .bind(&progress)
            .bind(&user)
            .fetch_one(&db)
            .await
            .expect("job")
        }
    };
    let ap = job(json!({ "text": "I can send 40 emails. It needs your yes first.", "approve": { "callId": "x", "title": "Send 40 emails", "state": "asked", "kind": "action" } })).await;
    let st = job(json!({ "text": "Half an answer\n\n(Stopped)", "stopped": true, "session": { "engine": "claude", "id": "s1" } })).await;
    for (seq, j) in [(1, &ap), (2, &st)] {
        sqlx::query("insert into chat_message (company_id, chat_id, seq, role, text, job_id) values ($1::uuid, 'c-cards', $2, 'user', 'q', $3)")
            .bind(&e.co)
            .bind(seq)
            .bind(j)
            .execute(db)
            .await
            .expect("q");
    }
    // A reload: the answers settle into messages, and still carry their cards.
    for _ in 0..2 {
        let v = gtm_areas::b::chat_store::view_chat(db, &e.co, &e.user, "c-cards", None)
            .await
            .expect("view");
        let rows = v["rows"].as_array().expect("rows");
        let answer = |j: &str| {
            rows.iter()
                .find(|r| r["role"] == "assistant" && r["job"] == json!(j))
                .cloned()
                .unwrap_or_else(|| panic!("answer for {j}: {v}"))
        };
        let a = answer(&ap);
        assert_eq!(a["approve"]["state"], "asked", "{a}");
        assert_eq!(a["approve"]["title"], "Send 40 emails");
        let s = answer(&st);
        assert_eq!(s["stopped"], true, "{s}");
        assert_eq!(s["canContinue"], true, "{s}");
    }
}

#[tokio::test]
async fn long_asks_answers_and_notes_are_kept_whole_or_refused_with_a_reason() {
    let Some(e) = env().await else { return };
    let db = &e.db;
    // A long brief, its last line the one that matters: kept to the last character, in the chat and in the job.
    let brief = format!(
        "{}\nLast rule: never mention pricing.",
        "Context line. ".repeat(10_000)
    );
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": brief, "chatId": "c-long", "clientKey": "long-1" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let id = r["id"].as_str().expect("id").to_owned();
    let (kept, input): (String, String) = sqlx::query_as(
        "select m.text, j.input->>'ask' from chat_message m join jobs j on j.id::text = m.job_id where m.company_id = $1::uuid and m.chat_id = 'c-long' and m.role = 'user'",
    )
    .bind(&e.co)
    .fetch_one(db)
    .await
    .expect("kept");
    assert_eq!(kept, brief.trim());
    assert_eq!(input, brief.trim());
    assert!(kept.ends_with("never mention pricing."));
    // Too long for one message: refused, saying so, and nothing kept.
    let huge = "x".repeat(gtm_areas::b::chat_store::ASK_MAX + 1);
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": huge, "chatId": "c-huge", "clientKey": "huge-1" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let why = r["error"].as_str().unwrap_or("");
    assert!(
        why.contains("200,000") && why.contains("Nothing was sent"),
        "{why}"
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from chat_message where company_id = $1::uuid and chat_id = 'c-huge'",
    )
    .bind(&e.co)
    .fetch_one(db)
    .await
    .expect("n");
    assert_eq!(n, 0);
    // A long answer: whole when the chat is reopened (it was cut at 20,000).
    let answer = format!("{}THE END", "An answer sentence. ".repeat(3_000));
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = jsonb_build_object('text', $2::text) where id::text = $1")
        .bind(&id)
        .bind(&answer)
        .execute(db)
        .await
        .expect("answer");
    let v = gtm_areas::b::chat_store::view_chat(db, &e.co, &e.user, "c-long", None)
        .await
        .expect("view");
    let shown = v["rows"]
        .as_array()
        .and_then(|rs| rs.iter().find(|r| r["role"] == "assistant"))
        .and_then(|r| r["text"].as_str())
        .unwrap_or("")
        .to_owned();
    assert_eq!(shown, answer.trim());
    // The prompt gets the whole earlier answer too.
    let convo = gtm_areas::b::memory::conversation(db, &e.co, "c-long", None, "next")
        .await
        .expect("conversation");
    assert!(convo.contains("THE END") && convo.contains("never mention pricing."));
    // Notes: a long one kept whole; one over the limit refused with a reason (it was cut at 400).
    use gtm_areas::b::memory;
    let src = memory::Source {
        user: &e.user,
        agent: "chief",
        chat: None,
    };
    let note = format!(
        "Our ICP: {} and the deciding rule: only US firms.",
        "mid-size law firms with in-house counsel, ".repeat(15)
    );
    assert!(note.chars().count() > 400);
    memory::save_note(db, &e.co, &note, "fact", None, false, None, &src)
        .await
        .expect("save")
        .expect("kept");
    let saved: String = sqlx::query_scalar("select text from memory_notes where company_id = $1::uuid order by created_at desc limit 1")
        .bind(&e.co)
        .fetch_one(db)
        .await
        .expect("note");
    assert!(saved.ends_with("only US firms"), "{saved}");
    let long = "word ".repeat(1_000);
    let err = memory::save_note(db, &e.co, &long, "fact", None, false, None, &src)
        .await
        .expect_err("refused");
    assert!(err.to_string().contains("up to 4000"), "{err}");
}

/// A chat ask with an Approve card for "find 40 people" (it queues an outbound.find job on a yes).
async fn approval(e: &Env, chat: &str) -> String {
    let id: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, progress, created_by, done_at) values ($1::uuid, 'chief.ask', 'done', jsonb_build_object('chatId', $2::text), $3, $4::uuid, now()) returning id::text",
    )
    .bind(&e.co)
    .bind(chat)
    .bind(json!({
        "text": "I can find 40 people who fit. It needs your yes first.",
        "approve": { "callId": "x", "title": "Find 40 people who fit", "state": "asked", "kind": "action" },
        "pending": { "name": "outbound.findLeads", "body": { "icp": "Heads of legal ops", "limit": 40, "mode": "people" }, "estUsd": 0.4 }
    }))
    .bind(&e.user)
    .fetch_one(&e.db)
    .await
    .expect("ask");
    crate::api::actions::runs::put_approval(
        &e.db,
        &id,
        &e.co,
        Some(&id),
        "Find 40 people who fit",
        None,
        true,
    )
    .await
    .expect("approval");
    id
}

async fn effect(db: &gtm_db::PgPool, id: &str) -> Option<String> {
    sqlx::query_scalar("select state from side_effects where key = $1")
        .bind(format!("approval:{id}"))
        .fetch_optional(db)
        .await
        .expect("effect")
}

async fn finds(db: &gtm_db::PgPool, co: &str) -> i64 {
    sqlx::query_scalar(
        "select count(*) from jobs where company_id = $1::uuid and kind like 'outbound.find%'",
    )
    .bind(co)
    .fetch_one(db)
    .await
    .expect("finds")
}

#[tokio::test]
async fn a_yes_is_never_used_up_without_running() {
    let Some(e) = env().await else { return };
    let mut api = crate::api::Api::from_env(e.db.clone());
    api.auth = Arc::new(Auth::Own);
    let (role, user) = (
        gtm_areas::b::Role::Owner,
        gtm_auth::own::SessionUser {
            id: e.user.clone(),
            email: "ann@sendco.example".into(),
            name: "Ann Owner".into(),
        },
    );
    let s = gtm_areas::b::CompanySession {
        user,
        company_id: e.co.clone(),
        role,
        session_id: None,
    };
    let h = crate::api::actions::chat_tools::local_headers();
    let cx = crate::api::actions::Cx {
        api: &api,
        s: &s,
        h: &h,
    };
    use crate::api::actions::{chat_tools, runs};

    // Crash right after the yes, before anything was started: the yes and the record of what it starts were kept
    // together, so a second click says it's decided, and the next start runs it (once).
    let id = approval(&e, "c-ap-1").await;
    chat_tools::decide(&cx, &id).await.expect("decided");
    assert_eq!(effect(&e.db, &id).await.as_deref(), Some("queued"));
    assert_eq!(finds(&e.db, &e.co).await, 0);
    let (st, r) = post(&e.app, "chief.runCall", json!({ "callId": id }), &e.cookie).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    assert!(
        r["error"]
            .as_str()
            .unwrap_or("")
            .starts_with("Already decided"),
        "{r}"
    );
    runs::sweep(&e.db, true).await.expect("sweep");
    assert_eq!(
        effect(&e.db, &id).await.as_deref(),
        Some("queued"),
        "a queued yes isn't 'may have run'"
    );
    assert_eq!(chat_tools::recover_dispatches(&api, true).await, 1);
    assert_eq!(finds(&e.db, &e.co).await, 1, "it ran");
    assert_eq!(effect(&e.db, &id).await.as_deref(), Some("done"));
    let p: Value = sqlx::query_scalar("select progress from jobs where id::text = $1")
        .bind(&id)
        .fetch_one(&e.db)
        .await
        .expect("p");
    assert_eq!(p["approve"]["state"], "done", "{p}");
    assert!(
        p["text"]
            .as_str()
            .unwrap_or("")
            .contains("Approved by Ann Owner"),
        "{p}"
    );
    assert_eq!(
        chat_tools::recover_dispatches(&api, true).await,
        0,
        "never twice"
    );
    assert_eq!(finds(&e.db, &e.co).await, 1);

    // In the minute sweep a just-decided yes is left to its click (it dispatches in milliseconds).
    let id2 = approval(&e, "c-ap-2").await;
    chat_tools::decide(&cx, &id2).await.expect("decided");
    assert_eq!(chat_tools::recover_dispatches(&api, false).await, 0);
    sqlx::query("update side_effects set started_at = now() - interval '3 minutes' where key = $1")
        .bind(format!("approval:{id2}"))
        .execute(&e.db)
        .await
        .expect("age");
    assert_eq!(chat_tools::recover_dispatches(&api, false).await, 1);
    assert_eq!(effect(&e.db, &id2).await.as_deref(), Some("done"));
    // (The second find joins the first, still queued: one find of a kind at a time.)
    assert_eq!(finds(&e.db, &e.co).await, 1);

    // Crash after it had started going out: never run again; the chat says it may have run.
    let id3 = approval(&e, "c-ap-3").await;
    chat_tools::decide(&cx, &id3).await.expect("decided");
    sqlx::query("update side_effects set state = 'started' where key = $1")
        .bind(format!("approval:{id3}"))
        .execute(&e.db)
        .await
        .expect("started");
    runs::sweep(&e.db, true).await.expect("sweep");
    assert_eq!(effect(&e.db, &id3).await.as_deref(), Some("unknown"));
    assert_eq!(chat_tools::recover_dispatches(&api, true).await, 0);
    assert_eq!(finds(&e.db, &e.co).await, 1, "not run again");
    let p: Value = sqlx::query_scalar("select progress from jobs where id::text = $1")
        .bind(&id3)
        .fetch_one(&e.db)
        .await
        .expect("p");
    assert_eq!(p["approve"]["state"], "unknown", "{p}");
    assert!(
        p["text"].as_str().unwrap_or("").contains("may have gone"),
        "{p}"
    );

    // The click itself: decided and run in one go.
    let id4 = approval(&e, "c-ap-4").await;
    let (st, r) = post(&e.app, "chief.runCall", json!({ "callId": id4 }), &e.cookie).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(effect(&e.db, &id4).await.as_deref(), Some("done"));
    assert!(r["jobId"].is_string(), "{r}");
}

/// A stopped answer, with its CLI session, queued at memory generation `gen` (a Continue of `root` when given).
async fn stopped(e: &Env, chat: &str, mem_gen: i64, root: Option<&str>) -> String {
    let mut input =
        json!({ "agent": "chief", "ask": "Plan Q3 outreach", "chatId": chat, "memGen": mem_gen });
    if let Some(r) = root {
        input["continueOf"] = json!(r);
        input["continued"] = json!(true);
    }
    sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, progress, created_by, done_at) values ($1::uuid, 'chief.ask', 'done', $2, $3, $4::uuid, now()) returning id::text",
    )
    .bind(&e.co)
    .bind(&input)
    .bind(json!({ "text": "Half an answer\n\n(Stopped)", "stopped": true, "session": { "engine": "claude", "id": format!("s-{chat}") } }))
    .bind(&e.user)
    .fetch_one(&e.db)
    .await
    .expect("stopped job")
}

async fn continue_input(e: &Env, chat: &str, from: &str) -> Value {
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": chat, "continueFrom": from, "clientKey": format!("cont-{chat}") }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    sqlx::query_scalar("select input from jobs where id::text = $1")
        .bind(r["id"].as_str().expect("id"))
        .fetch_one(&e.db)
        .await
        .expect("input")
}

/// Continue carries on a stopped run's CLI session only when it was made at the current memory generation; after a
/// forget it starts fresh (the session may hold the forgotten fact), and every Continue says which job it continues
/// and the first one of the line, so it can be seeded with the original task and keep its tool calls.
#[tokio::test]
async fn continue_after_a_forget_never_resumes_the_old_session() {
    let Some(e) = env().await else { return };
    let before = stopped(&e, "c-cont-1", 0, None).await;
    let v = continue_input(&e, "c-cont-1", &before).await;
    assert_eq!(
        v["resume"]["id"], "s-c-cont-1",
        "nothing forgotten: carried on: {v}"
    );
    assert_eq!(v["continueOf"], json!(before), "{v}");
    assert_eq!(v["continueFrom"], json!(before), "{v}");
    assert_eq!(v["continued"], true, "{v}");
    // Stopped, then something is forgotten (in another chat), then Continue.
    let old = stopped(&e, "c-cont-2", 0, None).await;
    let chained = stopped(&e, "c-cont-3", 0, Some(&old)).await;
    gtm_areas::b::memory::add(&e.db, &e.co, &e.user, "Our Q3 codename is Bluebird", None)
        .await
        .expect("note");
    let id: String = sqlx::query_scalar(
        "select id::text from memory_notes where company_id = $1::uuid and text like '%Bluebird%'",
    )
    .bind(&e.co)
    .fetch_one(&e.db)
    .await
    .expect("id");
    gtm_areas::b::memory::forget_note(&e.db, &e.co, &e.user, &id)
        .await
        .expect("forget");
    let v = continue_input(&e, "c-cont-2", &old).await;
    assert!(
        v.get("resume").is_none(),
        "a session from before the forget: {v}"
    );
    assert_eq!(v["continueOf"], json!(old), "{v}");
    assert_eq!(v["continued"], true, "{v}");
    assert_eq!(v["memGen"], 1, "{v}");
    // A Continue of a Continue: the first job of the line.
    let v = continue_input(&e, "c-cont-3", &chained).await;
    assert!(v.get("resume").is_none(), "{v}");
    assert_eq!(v["continueOf"], json!(old), "{v}");
    assert_eq!(v["continueFrom"], json!(chained), "{v}");
}

async fn counts(e: &Env, chat: &str, key: &str, note: &str) -> (i64, i64, i64) {
    let notes: i64 = sqlx::query_scalar(
        "select count(*) from memory_notes where company_id = $1::uuid and text like $2",
    )
    .bind(&e.co)
    .bind(format!("%{note}%"))
    .fetch_one(&e.db)
    .await
    .expect("notes");
    let asks: i64 = sqlx::query_scalar(
        "select count(*) from chat_message where company_id = $1::uuid and chat_id = $2 and role = 'user' and client_key = $3",
    )
    .bind(&e.co)
    .bind(chat)
    .bind(key)
    .fetch_one(&e.db)
    .await
    .expect("asks");
    let jobs: i64 = sqlx::query_scalar(
        "select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and input->>'chatId' = $2",
    )
    .bind(&e.co)
    .bind(chat)
    .fetch_one(&e.db)
    .await
    .expect("jobs");
    (notes, asks, jobs)
}

///: "Remember …", "Forget …" and "What do you know about me?" are never answered by a word match before the
/// AI. Each is a queued AI turn (the AI keeps or drops notes with its own tools); the same send eight times at once is
/// still one question and one job.
#[tokio::test]
async fn memory_words_go_to_the_ai_not_a_word_match() {
    let Some(e) = env().await else { return };
    let sends = (0..8).map(|_| {
        let (app, cookie) = (e.app.clone(), e.cookie.clone());
        async move {
            post(
                &app,
                "chief.ask",
                json!({ "agent": "chief", "ask": "Remember that our HQ moved to Austin", "chatId": "c-mem-race", "clientKey": "mem-race-1" }),
                &cookie,
            )
            .await
        }
    });
    let out = futures_util::future::join_all(sends).await;
    assert!(
        out.iter()
            .all(|(s, r)| *s == StatusCode::OK && r["id"].is_string() && r["id"] == out[0].1["id"]),
        "{out:?}"
    );
    // No note yet (the AI's remember tool keeps it), one question, one job, and that job is the AI's, not "Memory".
    assert_eq!(
        counts(&e, "c-mem-race", "mem-race-1", "Austin").await,
        (0, 1, 1)
    );
    for (i, ask) in [
        "Forget the Ireland outreach note",
        "What do you know about me?",
        "what do you remember?",
    ]
    .iter()
    .enumerate()
    {
        sqlx::query("update jobs set state = 'done' where company_id = $1::uuid")
            .bind(&e.co)
            .execute(&e.db)
            .await
            .expect("done");
        let (s, r) = post(
            &e.app,
            "chief.ask",
            json!({ "agent": "chief", "ask": ask, "chatId": format!("c-mem-ai-{i}"), "clientKey": format!("mem-ai-{i}") }),
            &e.cookie,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        let (state, provider): (String, Option<String>) =
            sqlx::query_as("select state, provider from jobs where id::text = $1")
                .bind(r["id"].as_str().expect("id"))
                .fetch_one(&e.db)
                .await
                .expect("job");
        assert_eq!(state, "queued", "{ask}: answered before any AI");
        assert_ne!(provider.as_deref(), Some("Memory"), "{ask}");
    }
}

/// Two members of one company. Bea sends to Ann's private chat id (seen on a company-wide card):
/// refused, nothing appended to Ann's chat, no job, no read of it. Bea can't continue Ann's stopped answer either,
/// nor Ann one of her own from another chat. The old code appended Bea's question to Ann's chat and answered it from
/// Ann's transcript and session.
#[tokio::test]
async fn a_private_chat_is_only_its_owners() {
    let Some(e) = env().await else { return };
    let bea = gtm_auth::own::user_by_email(&e.db, "bea@sendco.example", "Bea Member")
        .await
        .expect("bea");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'editor')")
        .bind(&bea.id)
        .bind(&e.co)
        .execute(&e.db)
        .await
        .expect("role");
    let bea_cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&e.db, &bea.id)
            .await
            .expect("sid")
    );
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Our pricing is secret: $40k", "chatId": "c-ann-own", "clientKey": "ann-1-key" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let count = || async {
        sqlx::query_scalar::<_, i64>(
            "select count(*) from chat_message where company_id = $1::uuid and chat_id = 'c-ann-own'",
        )
        .bind(&e.co)
        .fetch_one(&e.db)
        .await
        .expect("count")
    };
    let before = count().await;
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "What did Ann say about pricing?", "chatId": "c-ann-own", "clientKey": "bea-1-key" }),
        &bea_cookie,
    )
    .await;
    assert_ne!(s, StatusCode::OK, "Bea asked in Ann's chat: {r}");
    assert_eq!(count().await, before, "nothing appended to Ann's chat");
    let bea_jobs: i64 = sqlx::query_scalar(
        "select count(*) from jobs where company_id = $1::uuid and created_by = $2::uuid",
    )
    .bind(&e.co)
    .bind(&bea.id)
    .fetch_one(&e.db)
    .await
    .expect("jobs");
    assert_eq!(bea_jobs, 0, "no job for Bea in Ann's chat");
    // Continue: Ann's stopped answer, from Bea's own chat; and Ann's, from another chat of Ann's.
    let anns = stopped(&e, "c-ann-stop", 0, None).await;
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": "c-bea-own", "continueFrom": anns, "clientKey": "bea-2-key" }),
        &bea_cookie,
    )
    .await;
    assert_ne!(s, StatusCode::OK, "Bea continued Ann's answer: {r}");
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": "c-ann-other", "continueFrom": anns, "clientKey": "ann-2-key" }),
        &e.cookie,
    )
    .await;
    assert_ne!(s, StatusCode::OK, "continued from another chat: {r}");
    // Ann in her own chat still works.
    let (s, r) = post(
        &e.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": "c-ann-stop", "continueFrom": anns, "clientKey": "ann-3-key" }),
        &e.cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
}
