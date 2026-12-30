//! Chat tool calls under faults on real Postgres: identical calls at once run
//! once; a Continue replays the stopped run's calls; a process killed between a tool's work and its saved result
//! (a child process aborted at that exact point) is not done again and is reported as "may have gone through", while
//! one killed before any change runs again; a result or an Approve card that can't be saved is an error; a Stop or a
//! lost lease that lands while a handler is mid-flight stops its write (checked in the write's own transaction); a
//! proposed Approve card is kept at once and the chat tools see it; a Continue whose session is gone is seeded with
//! the task, the conversation and the partial answer.
use crate::api::actions::chat_mcp::{Grant, call};
use serde_json::{Value, json};
use std::time::Duration;

struct World {
    _pg: Option<gtm_db::testing::TempPg>,
    url: String,
    db: gtm_db::PgPool,
    co: String,
    user: String,
}

async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres (set PG_BIN)");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 12).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Toolco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let user: String = sqlx::query_scalar(
        "insert into users (email) values ('me@toolco.test') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("user");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&user)
        .bind(&co)
        .execute(&db)
        .await
        .expect("member");
    Some(World {
        url: pg.url.clone(),
        _pg: Some(pg),
        db,
        co,
        user,
    })
}

/// A running chat answer held by launch `owner` under fence 1.
async fn ask_job(db: &gtm_db::PgPool, co: &str, owner: &str, input: Value) -> String {
    sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, attempts, started_at, lease_owner, lease_fence, lease_expires_at, chat_id)
         values ($1::uuid, 'chief.ask', 'running', $3, 1, now(), $2, 1, now() + interval '5 minutes', $3->>'chatId') returning id::text",
    )
    .bind(co)
    .bind(owner)
    .bind(&input)
    .fetch_one(db)
    .await
    .expect("job")
}

fn grant(w: &World, job: &str, root: &str, fence: Option<i64>, ask: &str) -> Grant {
    Grant {
        company: w.co.clone(),
        user: w.user.clone(),
        agent: "chief".into(),
        agent_name: "Chief".into(),
        ask: ask.into(),
        ask_job: job.into(),
        asked: std::sync::Mutex::new(None),
        fence,
        replay_root: root.into(),
    }
}

async fn notes(db: &gtm_db::PgPool, co: &str, like: &str) -> i64 {
    sqlx::query_scalar(
        "select count(*) from memory_notes where company_id = $1::uuid and forgotten_at is null and text ilike $2",
    )
    .bind(co)
    .bind(format!("%{like}%"))
    .fetch_one(db)
    .await
    .expect("count")
}

fn is_error(v: &Value) -> bool {
    v["isError"] == true
}

/// Claude Code may send the same call twice at once (parallel tool use, a retry racing the first): one runs, the other
/// waits for its result and gets the same one.
#[tokio::test]
async fn identical_tool_calls_at_once_run_once() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let g = grant(&w, &job, &job, Some(1), "Remember we never call on Fridays");
    let args = json!({ "text": "we never call prospects on Fridays" });
    let all =
        futures_util::future::join_all((0..8).map(|_| call(&api, &g, "remember", &args))).await;
    assert_eq!(notes(&w.db, &w.co, "Fridays").await, 1, "{all:?}");
    assert!(
        all.iter().all(|r| r == &all[0]),
        "same result for each: {all:?}"
    );
    assert!(!is_error(&all[0]), "{}", all[0]);
}

/// Continue is a new job, but its tool calls replay the stopped job's (its continueOf): the work isn't redone.
#[tokio::test]
async fn continue_replays_the_stopped_runs_tool_calls() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let first = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let args = json!({ "text": "our fiscal year starts in April" });
    let r1 = call(
        &api,
        &grant(&w, &first, &first, Some(1), "x"),
        "remember",
        &args,
    )
    .await;
    assert_eq!(notes(&w.db, &w.co, "fiscal year").await, 1);
    sqlx::query("update jobs set state = 'done' where id::text = $1")
        .bind(&first)
        .execute(&w.db)
        .await
        .expect("stopped");
    // Dropped by hand (deleted, not forgotten: a forgotten note is filtered out of a replayed result): a call that
    // ran again would bring it back.
    sqlx::query("delete from memory_notes where company_id = $1::uuid")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("drop");
    let cont = ask_job(
        &w.db,
        &w.co,
        "boot-1",
        json!({ "continueOf": first, "continued": true }),
    )
    .await;
    let r2 = call(
        &api,
        &grant(&w, &cont, &first, Some(1), "Continue"),
        "remember",
        &args,
    )
    .await;
    assert_eq!(r2, r1, "the stopped run's saved result");
    assert_eq!(
        notes(&w.db, &w.co, "fiscal year").await,
        0,
        "not done again"
    );
}

/// The child half of the crash tests: runs one tool call against the parent's database and is killed by GTM_FAULT
/// at the boundary it names. Does nothing in a normal test run.
#[tokio::test]
async fn tool_call_child() {
    let Ok(spec) = std::env::var("GTM_TOOL_CHILD") else {
        return;
    };
    let s: Value = serde_json::from_str(&spec).expect("spec");
    let db = gtm_db::connect(s["url"].as_str().expect("url"), 2)
        .await
        .expect("connect");
    let api = crate::api::Api::from_env(db.clone());
    let g = Grant {
        company: s["co"].as_str().expect("co").into(),
        user: s["user"].as_str().expect("user").into(),
        agent: "chief".into(),
        agent_name: "Chief".into(),
        ask: "x".into(),
        ask_job: s["job"].as_str().expect("job").into(),
        asked: std::sync::Mutex::new(None),
        fence: Some(1),
        replay_root: s["job"].as_str().expect("job").into(),
    };
    let r = call(&api, &g, "remember", &s["args"]).await;
    println!("child finished without a fault: {r}");
}

/// Run `tool_call_child` in a child process killed at `point`; true when it died there.
fn crash_at(w: &World, job: &str, args: &Value, point: &str) -> bool {
    let spec = json!({ "url": w.url, "co": w.co, "user": w.user, "job": job, "args": args });
    let out = std::process::Command::new(std::env::current_exe().expect("exe"))
        .args([
            "--exact",
            "tests_tools::tool_call_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("GTM_TOOL_CHILD", spec.to_string())
        .env("GTM_FAULT", point)
        .output()
        .expect("child");
    !out.status.success()
}

/// Killed between the work and its saved result: the retry doesn't do it again and says it may have gone through.
#[tokio::test]
async fn killed_between_work_and_result_is_not_done_again() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let args = json!({ "text": "we never discount above 20 percent" });
    assert!(
        crash_at(&w, &job, &args, "tool-before-result"),
        "the child died at the fault"
    );
    assert_eq!(
        notes(&w.db, &w.co, "discount").await,
        1,
        "the work was done once"
    );
    let (state, applied): (String, bool) = sqlx::query_as(
        "select state, applied_at is not null from chat_tool_calls where job_id::text = $1",
    )
    .bind(&job)
    .fetch_one(&w.db)
    .await
    .expect("reservation");
    assert_eq!((state.as_str(), applied), ("started", true));
    // The CLI retries the same call.
    let again = call(
        &api,
        &grant(&w, &job, &job, Some(1), "x"),
        "remember",
        &args,
    )
    .await;
    assert_eq!(
        notes(&w.db, &w.co, "discount").await,
        1,
        "not done twice: {again}"
    );
    assert!(
        is_error(&again) && again.to_string().contains("may have gone through"),
        "{again}"
    );
}

/// Killed after the call was reserved but before it changed anything: the retry runs it (once).
#[tokio::test]
async fn killed_before_any_change_runs_again() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let args = json!({ "text": "our sales cycle is about 45 days" });
    assert!(
        crash_at(&w, &job, &args, "tool-after-reserve"),
        "the child died at the fault"
    );
    assert_eq!(notes(&w.db, &w.co, "sales cycle").await, 0);
    let again = call(
        &api,
        &grant(&w, &job, &job, Some(1), "x"),
        "remember",
        &args,
    )
    .await;
    assert!(!is_error(&again), "{again}");
    assert_eq!(notes(&w.db, &w.co, "sales cycle").await, 1);
}

/// A trigger that refuses writes to `table` (a full disk, a lost connection at the worst moment).
async fn refuse(db: &gtm_db::PgPool, table: &str, on: &str, when: &str) {
    sqlx::query(
        "create or replace function refuse_write() returns trigger language plpgsql as $$ begin raise exception 'could not write: disk full'; end $$",
    )
    .execute(db)
    .await
    .expect("fn");
    sqlx::query(&format!(
        "create trigger refuse_{table} before {on} on {table} for each row {when} execute function refuse_write()"
    ))
    .execute(db)
    .await
    .expect("trigger");
}

/// The work went through but its result couldn't be saved: an error that says so (not a log line and a normal result).
#[tokio::test]
async fn a_result_that_cant_be_saved_is_an_error() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    // Only the result's save (the work's own "applied" mark goes through).
    refuse(
        &w.db,
        "chat_tool_calls",
        "update",
        "when (new.state = 'done')",
    )
    .await;
    let r = call(
        &api,
        &grant(&w, &job, &job, Some(1), "x"),
        "remember",
        &json!({ "text": "we sell only to US companies" }),
    )
    .await;
    assert!(is_error(&r), "{r}");
    assert!(r.to_string().contains("couldn't be saved"), "{r}");
    assert_eq!(
        notes(&w.db, &w.co, "only to US").await,
        1,
        "it was done, and says so"
    );
}

/// Stop (or another run taking the job) lands while a handler is mid-flight, before its write: the write checks in its
/// own transaction and does nothing. The test holds the job row so the handler waits right at its write.
#[tokio::test]
async fn stop_or_lease_loss_mid_handler_writes_nothing() {
    let Some(w) = world().await else { return };
    for (what, change) in [
        (
            "stop",
            "progress = progress || '{\"stopAsked\": true}'::jsonb",
        ),
        ("lease", "lease_fence = 2"),
    ] {
        let api = crate::api::Api::from_env(w.db.clone());
        let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
        let mut hold = w.db.begin().await.expect("tx");
        sqlx::query("select 1 from jobs where id::text = $1 for update")
            .bind(&job)
            .execute(&mut *hold)
            .await
            .expect("hold");
        let text = format!("we never cold call in {what} week");
        let (api2, g) = (api.clone(), grant(&w, &job, &job, Some(1), "x"));
        let args = json!({ "text": text });
        let running = tokio::spawn(async move { call(&api2, &g, "remember", &args).await });
        tokio::time::sleep(Duration::from_millis(400)).await;
        sqlx::query(&format!("update jobs set {change} where id::text = $1"))
            .bind(&job)
            .execute(&mut *hold)
            .await
            .expect("stop");
        hold.commit().await.expect("commit");
        let r = running.await.expect("call");
        assert_eq!(
            notes(&w.db, &w.co, &format!("{what} week")).await,
            0,
            "{what}: {r}"
        );
        assert!(r.to_string().contains("stopped"), "{what}: {r}");
    }
    // The guard itself: a write under it after Stop is refused inside its transaction.
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    sqlx::query(
        "update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where id::text = $1",
    )
    .bind(&job)
    .execute(&w.db)
    .await
    .expect("stop");
    let g = gtm_areas::b::runs::Guard {
        job: job.clone(),
        fence: Some(1),
        op: None,
    };
    let rec = gtm_areas::b::records::Rec {
        key: "k".into(),
        doc: json!({}),
        sort: 0,
    };
    let r = gtm_areas::b::runs::guarded(
        g,
        gtm_areas::b::records::put(&w.db, &w.co, "search", "tracked", &[rec], false),
    )
    .await;
    assert!(r.is_err(), "a stopped run's write is refused");
}

/// An Approve card is kept the moment the tool proposes it (approval row + the answer's card), so a Stop, crash or
/// failure later doesn't lose it; the chat tools then see it as waiting; a card that can't be saved is an error.
#[tokio::test]
async fn a_proposed_approve_card_is_kept_at_once_and_seen() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let job = ask_job(&w.db, &w.co, "boot-1", json!({ "chatId": "c-approve" })).await;
    let g = grant(&w, &job, &job, Some(1), "find fintech CMOs");
    crate::api::actions::chat_tools::script::set(
        &w.co,
        &[r#"{"titles": ["CMO"], "industries": ["Fintech"]}"#],
    );
    let r = call(
        &api,
        &g,
        "outbound_find_people",
        &json!({ "who": "fintech CMOs", "how_many": 20 }),
    )
    .await;
    assert!(!is_error(&r), "{r}");
    // Before the run ends: kept.
    let (state, card): (String, Value) = sqlx::query_as(
        "select a.state, j.progress->'approve' from approvals a join jobs j on j.id = a.job_id where a.id = $1",
    )
    .bind(&job)
    .fetch_one(&w.db)
    .await
    .expect("kept at once");
    assert_eq!(state, "pending");
    assert_eq!(card["state"], "asked");
    // The answer is stopped now: the card stays, and another answer's tools see it waiting.
    sqlx::query("update jobs set state = 'done', progress = progress || '{\"stopped\": true}'::jsonb where id::text = $1")
        .bind(&job)
        .execute(&w.db)
        .await
        .expect("stop");
    let other = ask_job(&w.db, &w.co, "boot-1", json!({ "chatId": "c-other" })).await;
    let needs = call(
        &api,
        &grant(&w, &other, &other, Some(1), "anything waiting?"),
        "needs",
        &json!({}),
    )
    .await;
    let t = needs.to_string();
    assert!(
        t.contains("Find 20 people: CMO at Fintech") && t.contains("c-approve"),
        "{t}"
    );
    // A card that can't be saved: an error, and nothing announced or kept.
    refuse(&w.db, "approvals", "insert", "").await;
    let third = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let g3 = grant(&w, &third, &third, Some(1), "x");
    let r = call(
        &api,
        &g3,
        "search_keyword_research",
        &json!({ "seed": "contract software" }),
    )
    .await;
    assert!(
        is_error(&r) && r.to_string().contains("couldn't be saved"),
        "{r}"
    );
    assert!(g3.asked.lock().expect("slot").is_none());
    let card: Option<Value> =
        sqlx::query_scalar("select progress->'approve' from jobs where id::text = $1")
            .bind(&third)
            .fetch_one(&w.db)
            .await
            .expect("job");
    assert!(card.is_none(), "no half-kept card");
}

/// A Continue whose CLI session is gone ("no rollout found", a restore): the fresh run gets the original task, the
/// conversation and the partial answer, not "carry on" with nothing behind it. A fake AI bridge records the prompts.
#[tokio::test]
async fn continue_without_its_session_is_seeded() {
    use axum::{Json, Router, routing::post};
    use std::sync::{Arc, Mutex};
    let Some(w) = world().await else { return };
    let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
    let s2 = seen.clone();
    let app = Router::new().route(
        "/runs",
        post(move |Json(b): Json<Value>| {
            let s2 = s2.clone();
            async move {
                let first = {
                    let mut v = s2.lock().expect("seen");
                    v.push(b.clone());
                    v.len() == 1
                };
                let end = if first && b["resume"].is_object() {
                    json!({ "error": { "kind": "invalid", "message": "No conversation found with that session" } })
                } else {
                    json!({ "done": { "text": "Here is the rest.", "by": "Claude Code" } })
                };
                format!("data: {end}\n")
            }
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = l.local_addr().expect("addr").port();
    tokio::spawn(async move { axum::serve(l, app).await });
    let api = crate::api::Api::from_env(w.db.clone());
    let stopped = ask_job(
        &w.db,
        &w.co,
        "boot-1",
        json!({ "ask": "Draft a launch plan for our Boston event", "chatId": "c-cont" }),
    )
    .await;
    sqlx::query(
        "update jobs set state = 'done', progress = progress || $2::jsonb where id::text = $1",
    )
    .bind(&stopped)
    .bind(json!({ "stopped": true, "text": "Week 1: book the venue.\n\n(Stopped)" }))
    .execute(&w.db)
    .await
    .expect("stopped");
    let input = json!({ "ask": "Continue", "chatId": "c-cont", "continueOf": stopped, "continueFrom": stopped,
        "continued": true, "resume": { "engine": "claude", "id": "gone-session" } });
    let cont = ask_job(&w.db, &w.co, "boot-1", input.clone()).await;
    let ctx = crate::api::actions::runner::JobCtx {
        api: &api,
        id: cont.clone(),
        company: w.co.clone(),
        input,
        user: Some(w.user.clone()),
    };
    let at = crate::api::actions::chat_tools::At {
        api: &api,
        company: &w.co,
        user: &w.user,
        agent: "chief",
        agent_name: "Chief",
        ask: "Continue",
        said: "",
        background: "",
        write_in: "",
        ask_job: Some(&cont),
        team: false,
    };
    let out = crate::api::actions::chat_mcp::TEST_BRIDGE
        .scope(
            format!("http://127.0.0.1:{port}"),
            crate::api::actions::chat_mcp::cli_turn(&ctx, &at, "c-cont", "quick"),
        )
        .await;
    assert!(matches!(
        out,
        crate::api::actions::chat_mcp::CliOut::Done { .. }
    ));
    let v = seen.lock().expect("seen").clone();
    assert_eq!(v.len(), 2, "tried the session, then fresh");
    let p0 = v[0]["prompt"].as_str().unwrap_or("");
    assert!(
        p0.starts_with("Carry on from where you stopped and finish your answer."),
        "{p0}"
    );
    let p = v[1]["prompt"].as_str().unwrap_or("");
    assert!(v[1]["resume"].is_null(), "fresh");
    assert!(
        p.contains("Draft a launch plan for our Boston event"),
        "{p}"
    );
    assert!(p.contains("Week 1: book the venue."), "{p}");
    assert!(!p.starts_with("Carry on"), "{p}");
}

/// A Continue after a Stop names where the stopped words ended, so it finishes that sentence.
#[test]
fn continue_names_where_it_stopped() {
    use crate::api::actions::chat_mcp::continue_prompt;
    assert_eq!(
        continue_prompt(""),
        "Carry on from where you stopped and finish your answer."
    );
    let p = continue_prompt("Week 1: book the venue.\nWeek 2: the speakers change");
    assert!(
        p.contains("ends with \"Week 1: book the venue. Week 2: the speakers change\""),
        "{p}"
    );
    assert!(
        p.contains("very next word") && p.contains("don't say it was already complete"),
        "{p}"
    );
    let long = "word ".repeat(100);
    assert!(
        continue_prompt(&long).contains("\"…"),
        "long text is cut to its end"
    );
}

/// "We'll send the app" on a page was told to the person as what happens, with advice to add the button already there.
#[test]
fn a_pages_words_are_not_what_it_does() {
    let p = crate::api::actions::chat_tools::PAGES;
    for x in ["the page says", "haven't tried it", "may already be there"] {
        assert!(p.contains(x), "{x}");
    }
    let src = include_str!("api/actions/chat_tools.rs");
    assert_eq!(
        src.matches("{PRICES} {PAGES} {goals}").count(),
        2,
        "both kinds of AI get it"
    );
}

/// The prompts tell the AI to quote prices only from pages it read in this answer (the CLI's and the key path's).
#[tokio::test]
async fn prices_only_from_pages_read_now() {
    let p = crate::api::actions::chat_tools::PRICES;
    assert!(p.contains("only from page text"));
    assert!(p.contains("never guess one"));
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let at = crate::api::actions::chat_tools::At {
        api: &api,
        company: &w.co,
        user: &w.user,
        agent: "chief",
        agent_name: "Chief",
        ask: "What does the Pro plan cost?",
        said: "",
        background: "",
        write_in: "",
        ask_job: None,
        team: false,
    };
    assert!(crate::api::actions::chat_tools::cli_system(&at).contains(p));
    assert!(crate::api::actions::chat_tools::system_for(&at).contains(p));
}

/// What comes before a chat run starts (item 4: first words): the prompt's parts are read at once, not one after
/// another, and a typical chat's system prompt stays small. Prints each part's time and size.
#[tokio::test]
async fn chat_prompt_is_ready_fast_and_small() {
    let Some(w) = world().await else { return };
    let (db, co, user) = (&w.db, w.co.as_str(), w.user.as_str());
    let chat = "c-speed";
    gtm_areas::b::chat_store::ensure(db, co, chat, Some(user), "chief")
        .await
        .expect("chat");
    for i in 0..40 {
        let (role, text) = if i % 2 == 0 {
            (
                "user",
                format!(
                    "Question {i}: how are our LinkedIn posts doing this week, and what should we post next?"
                ),
            )
        } else {
            ("assistant", format!("Answer {i}: posts are steady; post about the launch, the customer story and the webinar. ").repeat(4))
        };
        gtm_areas::b::chat_store::append(
            db,
            co,
            chat,
            role,
            &text,
            None,
            Some(&format!("k{i}")),
            None,
        )
        .await
        .expect("append");
    }
    let src = gtm_areas::b::memory::Source {
        user,
        agent: "chief",
        chat: Some(chat),
    };
    for n in [
        "we never target companies in Ireland",
        "our team is 40 people",
        "the webinar code word is LANTERN",
    ] {
        gtm_areas::b::memory::save_note(db, co, n, "fact", None, false, None, &src)
            .await
            .expect("note");
    }
    let t = std::time::Instant::now();
    let bg = gtm_areas::b::memory::background(db, co, user, "chief", chat)
        .await
        .expect("background");
    let bg_ms = t.elapsed().as_millis();
    let t = std::time::Instant::now();
    let seed = gtm_areas::b::memory::session_seed(db, co, chat)
        .await
        .expect("seed");
    let seed_ms = t.elapsed().as_millis();
    let api = crate::api::Api::from_env(w.db.clone());
    let at = crate::api::actions::chat_tools::At {
        api: &api,
        company: co,
        user,
        agent: "chief",
        agent_name: "Chief of staff",
        ask: "What should we post on LinkedIn this week?",
        said: "",
        background: &bg,
        write_in: "",
        ask_job: None,
        team: false,
    };
    let system = crate::api::actions::chat_tools::cli_system(&at);
    eprintln!(
        "background {bg_ms} ms, {} chars; seed {seed_ms} ms, {} chars; system {} chars",
        bg.len(),
        seed.len(),
        system.len()
    );
    assert!(system.contains("LANTERN"), "pinned notes stay in");
    assert!(
        !system.contains("          "),
        "no runs of spaces from line breaks in the source"
    );
    assert!(
        system.len() < 12_000,
        "system prompt {} chars",
        system.len()
    );
}

/// The chat said a competitor was added when it had no way to. It adds and removes on the one list every screen reads,
/// keeps the others, and a repeat changes nothing.
#[tokio::test]
async fn competitors_are_added_and_removed_from_the_chat() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let edit = async |a: Value| {
        let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
        let g = grant(&w, &job, &job, Some(1), "edit my competitors");
        call(&api, &g, "edit_competitors", &a).await
    };
    let r = edit(json!({ "add": ["https://www.Acme.com/pricing", "beta.io"] })).await;
    assert!(r.to_string().contains("acme.com"), "{r}");
    let r = edit(json!({ "add": ["gamma.co", "beta.io"], "remove": ["acme.com"] })).await;
    let said = r.to_string();
    assert!(said.contains("beta.io") && said.contains("gamma.co"), "{r}");
    assert!(!said.contains("acme.com"), "{r}");
    let doc: Value = sqlx::query_scalar(
        "select doc->'competitors' from company_state where company_id = $1 and key = 'search'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("list");
    let on: Vec<&str> = doc
        .as_array()
        .expect("array")
        .iter()
        .filter(|c| c["on"] == true)
        .filter_map(|c| c["domain"].as_str())
        .collect();
    assert_eq!(on, ["beta.io", "gamma.co"]);
    let (a, b) = tokio::join!(
        edit(json!({ "add": ["one.com"] })),
        edit(json!({ "add": ["two.com"] }))
    );
    assert!(a["failed"].is_null() && b["failed"].is_null(), "{a} {b}");
    let r = edit(json!({ "remove": ["none.com"] })).await.to_string();
    assert!(r.contains("one.com") && r.contains("two.com"), "{r}");
    let r = edit(json!({ "add": ["linkedin"] })).await;
    assert!(r.to_string().contains("say which websites"), "{r}");
}

/// Untracking a keyword is fenced and accounted like every other change. A Stop that lands while
/// the call is mid-flight leaves the keyword tracked; a call that goes through marks itself applied in the same
/// commit (so a crash before its result is never run again). The old code moved the keyword straight on the pool:
/// past the Stop, and with no applied mark.
#[tokio::test]
async fn untracking_a_keyword_is_fenced_and_marked_applied() {
    let Some(w) = world().await else { return };
    let tracked = |kw: &str| gtm_areas::b::records::Rec {
        key: kw.into(),
        doc: json!({ "kw": kw }),
        sort: 0,
    };
    gtm_areas::b::records::put(
        &w.db,
        &w.co,
        "search",
        "tracked",
        &[tracked("crm software"), tracked("contract software")],
        false,
    )
    .await
    .expect("seed");
    let kind_of = |kw: &'static str| {
        let (db, co) = (w.db.clone(), w.co.clone());
        async move {
            sqlx::query_scalar::<_, String>(
                "select kind from wh.records where company_id = $1::uuid and key = $2",
            )
            .bind(co)
            .bind(kw)
            .fetch_one(&db)
            .await
            .expect("record")
        }
    };
    let search_grant = |job: &str| Grant {
        agent: "search".into(),
        agent_name: "Search".into(),
        ..grant(&w, job, job, Some(1), "stop tracking it")
    };
    let api = crate::api::Api::from_env(w.db.clone());
    // Stop lands mid-flight: nothing moves.
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let mut hold = w.db.begin().await.expect("tx");
    sqlx::query("select 1 from jobs where id::text = $1 for update")
        .bind(&job)
        .execute(&mut *hold)
        .await
        .expect("hold");
    let (api2, g) = (api.clone(), search_grant(&job));
    let running = tokio::spawn(async move {
        call(
            &api2,
            &g,
            "search_untrack",
            &json!({ "keywords": ["crm software"] }),
        )
        .await
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    sqlx::query(
        "update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where id::text = $1",
    )
    .bind(&job)
    .execute(&mut *hold)
    .await
    .expect("stop");
    hold.commit().await.expect("commit");
    let r = running.await.expect("call");
    assert_eq!(
        kind_of("crm software").await,
        "tracked",
        "past the Stop: {r}"
    );
    // Goes through: moved, and the call is marked applied in the same commit.
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let r = call(
        &api,
        &search_grant(&job),
        "search_untrack",
        &json!({ "keywords": ["contract software"] }),
    )
    .await;
    assert!(!is_error(&r), "{r}");
    assert_eq!(kind_of("contract software").await, "tracked_off");
    let applied: bool = sqlx::query_scalar(
        "select applied_at is not null from chat_tool_calls where job_id::text = $1",
    )
    .bind(&job)
    .fetch_one(&w.db)
    .await
    .expect("reservation");
    assert!(applied, "the change carries its applied mark");
}

/// Stop is pressed while a forget waits on the AI to pick the note. The Stop goes through at once
/// (nothing holds the job row while the AI thinks), and the forget, finishing after it, changes nothing. The old code
/// held the job row share-locked across the AI call: the Stop waited behind it and the forget committed first.
#[tokio::test]
async fn stop_while_memory_matching_wins_and_forgets_nothing() {
    use gtm_areas::b::memory;
    use std::sync::Arc;
    use tokio::sync::Notify;
    let Some(w) = world().await else { return };
    let src = memory::Source {
        user: &w.user,
        agent: "chief",
        chat: None,
    };
    memory::save_note(
        &w.db,
        &w.co,
        "we never email on weekends",
        "fact",
        None,
        false,
        None,
        &src,
    )
    .await
    .expect("note");
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let (started, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let (s2, r2) = (started.clone(), release.clone());
    let picker: Box<memory::Ai> = Box::new(move |_, _, _, prompt: String| -> memory::AiFut {
        let (s2, r2) = (s2.clone(), r2.clone());
        Box::pin(async move {
            s2.notify_one();
            r2.notified().await;
            let id = prompt
                .lines()
                .find(|l| l.contains("weekends"))
                .and_then(|l| l.split(": ").next())
                .unwrap_or("")
                .to_owned();
            Ok(json!({ "id": id }).to_string())
        })
    });
    let (db, co, user) = (w.db.clone(), w.co.clone(), w.user.clone());
    let g = gtm_areas::b::runs::Guard {
        job: job.clone(),
        fence: Some(1),
        op: None,
    };
    let forgetting = tokio::spawn(async move {
        let src = memory::Source {
            user: &user,
            agent: "chief",
            chat: None,
        };
        let cmd = memory::Cmd::Forget("the Saturday rule".into());
        gtm_areas::b::runs::guarded(g, memory::handle_with(&db, &co, &cmd, &src, Some(&*picker)))
            .await
    });
    tokio::time::timeout(Duration::from_secs(10), started.notified())
        .await
        .expect("the AI was asked");
    // Stop, as the Stop button records it: must not wait on the forget.
    let stop = sqlx::query(
        "update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where id::text = $1",
    )
    .bind(&job)
    .execute(&w.db);
    let stopped = tokio::time::timeout(Duration::from_secs(3), stop).await;
    release.notify_one();
    assert!(
        matches!(stopped, Ok(Ok(_))),
        "Stop waited behind the AI call"
    );
    let r = forgetting.await.expect("task");
    assert!(r.is_err(), "a stopped run forgets nothing: {r:?}");
    assert_eq!(notes(&w.db, &w.co, "weekends").await, 1, "still kept");
}

/// A fake AI bridge that records each run's body and answers "done". (port, bodies)
async fn recording_bridge() -> (u16, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    use axum::{Json, Router, routing::post};
    let seen: std::sync::Arc<std::sync::Mutex<Vec<Value>>> = Default::default();
    let s2 = seen.clone();
    let app = Router::new().route(
        "/runs",
        post(move |Json(b): Json<Value>| {
            let s2 = s2.clone();
            async move {
                s2.lock().expect("seen").push(b);
                format!(
                    "data: {}\n",
                    json!({ "done": { "text": "Here is the rest.", "by": "Claude Code" } })
                )
            }
        }),
    );
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = l.local_addr().expect("addr").port();
    tokio::spawn(async move { axum::serve(l, app).await });
    (port, seen)
}

/// Run one CLI chat turn for job `id` with `input` against the bridge on `port`.
async fn turn_on(w: &World, port: u16, id: &str, input: Value, chat: &str) {
    let api = crate::api::Api::from_env(w.db.clone());
    let ctx = crate::api::actions::runner::JobCtx {
        api: &api,
        id: id.to_owned(),
        company: w.co.clone(),
        input: input.clone(),
        user: Some(w.user.clone()),
    };
    let at = crate::api::actions::chat_tools::At {
        api: &api,
        company: &w.co,
        user: &w.user,
        agent: "chief",
        agent_name: "Chief",
        ask: input["ask"].as_str().unwrap_or(""),
        said: "",
        background: "",
        write_in: "",
        ask_job: Some(id),
        team: false,
    };
    crate::api::actions::chat_mcp::TEST_BRIDGE
        .scope(
            format!("http://127.0.0.1:{port}"),
            crate::api::actions::chat_mcp::cli_turn(&ctx, &at, chat, "quick"),
        )
        .await;
}

/// A stopped answer whose task and partial text say `fact`. Its id.
async fn stopped_with(w: &World, chat: &str, task: &str, partial: &str) -> String {
    let stopped = ask_job(
        &w.db,
        &w.co,
        "boot-1",
        json!({ "ask": task, "chatId": chat }),
    )
    .await;
    sqlx::query(
        "update jobs set state = 'done', progress = progress || $2::jsonb where id::text = $1",
    )
    .bind(&stopped)
    .bind(json!({ "stopped": true, "text": format!("{partial}\n\n(Stopped)") }))
    .execute(&w.db)
    .await
    .expect("stopped");
    stopped
}

/// Stop an answer that says a remembered fact, forget the fact, then Continue. The old session is
/// refused (memory moved on), and the fresh session's prompt has the rest of the task and partial answer but not the
/// forgotten fact. The old code put the raw task and partial text back in.
#[tokio::test]
async fn forget_then_continue_keeps_the_fact_out() {
    use gtm_areas::b::memory;
    let Some(w) = world().await else { return };
    let src = memory::Source {
        user: &w.user,
        agent: "chief",
        chat: Some("c-forget"),
    };
    memory::handle(
        &w.db,
        &w.co,
        &memory::Cmd::Remember("our webinar code word is LANTERN".into()),
        &src,
    )
    .await
    .expect("remember");
    let gen_before = memory::generation(&w.db, &w.co).await.expect("gen");
    let stopped = stopped_with(
        &w,
        "c-forget",
        "Draft the webinar invite. Our webinar code word is LANTERN.",
        "Subject: Join our spring webinar.\nOur webinar code word is LANTERN, so use it to join.",
    )
    .await;
    let said = memory::handle(
        &w.db,
        &w.co,
        &memory::Cmd::Forget("webinar code word".into()),
        &src,
    )
    .await
    .expect("forget");
    assert!(said.starts_with("Forgotten"), "{said}");
    let (port, seen) = recording_bridge().await;
    let input = json!({ "ask": "Continue", "chatId": "c-forget", "continueOf": stopped, "continueFrom": stopped,
        "continued": true, "memGen": gen_before, "resume": { "engine": "claude", "id": "old-session" } });
    let cont = ask_job(&w.db, &w.co, "boot-1", input.clone()).await;
    turn_on(&w, port, &cont, input, "c-forget").await;
    let v = seen.lock().expect("seen").clone();
    assert!(v[0]["resume"].is_null(), "the old session is refused");
    for k in ["prompt", "fresh_prompt"] {
        let p = v[0][k].as_str().unwrap_or("");
        assert!(p.contains("Draft the webinar invite"), "{k}: {p}");
        assert!(p.contains("Join our spring webinar"), "{k}: {p}");
        assert!(
            !p.contains("LANTERN"),
            "{k} brought the forgotten fact back: {p}"
        );
    }
}

/// A Continue that can resume its session still sends the fresh-session seed beside the resume
/// prompt, so a bridge that picks another engine (Codex for a Claude session) starts from the task and partial answer.
#[tokio::test]
async fn a_resumable_continue_carries_a_seed_for_another_engine() {
    let Some(w) = world().await else { return };
    let stopped = stopped_with(
        &w,
        "c-switch",
        "Draft a launch plan for our Boston event",
        "Week 1: book the venue.",
    )
    .await;
    let gen_now = gtm_areas::b::memory::generation(&w.db, &w.co)
        .await
        .expect("gen");
    let (port, seen) = recording_bridge().await;
    let input = json!({ "ask": "Continue", "chatId": "c-switch", "continueOf": stopped, "continueFrom": stopped,
        "continued": true, "memGen": gen_now, "resume": { "engine": "claude", "id": "sess-1" } });
    let cont = ask_job(&w.db, &w.co, "boot-1", input.clone()).await;
    turn_on(&w, port, &cont, input, "c-switch").await;
    let v = seen.lock().expect("seen").clone();
    assert_eq!(v[0]["resume"]["id"], "sess-1", "resumes where it can");
    let p0 = v[0]["prompt"].as_str().unwrap_or("");
    assert!(
        p0.starts_with("Carry on from where you stopped and finish your answer."),
        "{p0}"
    );
    let seed = v[0]["fresh_prompt"].as_str().unwrap_or("");
    assert!(
        seed.contains("Draft a launch plan for our Boston event"),
        "{seed}"
    );
    assert!(seed.contains("Week 1: book the venue."), "{seed}");
}

/// The standing notes can't be read: the turn's background is an error (the turn stops with a
/// try-again), never a background without the restrictions. Only the related notes failing keeps the standing ones.
/// The old code turned either failure into no notes at all.
#[tokio::test]
async fn a_memory_read_error_never_drops_the_standing_rules() {
    use gtm_areas::b::memory;
    let Some(w) = world().await else { return };
    let src = memory::Source {
        user: &w.user,
        agent: "chief",
        chat: None,
    };
    memory::handle(
        &w.db,
        &w.co,
        &memory::Cmd::Remember("we never target companies in Ireland".into()),
        &src,
    )
    .await
    .expect("remember");
    // The related notes' query fails (its search column is gone): the standing rule stays.
    sqlx::query("alter table memory_notes rename column tsv to tsv_gone")
        .execute(&w.db)
        .await
        .expect("break related");
    let bg = memory::background(&w.db, &w.co, &w.user, "chief", "")
        .await
        .expect("standing notes still read");
    assert!(bg.contains("Ireland"), "{bg}");
    sqlx::query("alter table memory_notes rename column tsv_gone to tsv")
        .execute(&w.db)
        .await
        .expect("mend");
    // Every notes read fails: an error, not a background without the rule.
    sqlx::query("alter table memory_notes rename to memory_notes_gone")
        .execute(&w.db)
        .await
        .expect("break all");
    let r = memory::background(&w.db, &w.co, &w.user, "chief", "").await;
    assert!(r.is_err(), "ran without its standing rules: {r:?}");
}

/// A Continue replays a stopped run's saved tool result; a fact forgotten since is filtered out of
/// it, and a result that is JSON stays JSON.
#[tokio::test]
async fn a_replayed_result_leaves_out_what_was_forgotten() {
    let Some(w) = world().await else { return };
    let api = crate::api::Api::from_env(w.db.clone());
    let first = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    let args = json!({ "text": "our webinar code word is LANTERN" });
    let r1 = call(
        &api,
        &grant(&w, &first, &first, Some(1), "x"),
        "remember",
        &args,
    )
    .await;
    assert!(r1.to_string().contains("LANTERN"), "{r1}");
    sqlx::query("update jobs set state = 'done' where id::text = $1")
        .bind(&first)
        .execute(&w.db)
        .await
        .expect("stopped");
    gtm_areas::b::memory::handle(
        &w.db,
        &w.co,
        &gtm_areas::b::memory::Cmd::Forget("webinar code word".into()),
        &gtm_areas::b::memory::Source {
            user: &w.user,
            agent: "chief",
            chat: None,
        },
    )
    .await
    .expect("forget");
    let cont = ask_job(
        &w.db,
        &w.co,
        "boot-1",
        json!({ "continueOf": first, "continued": true }),
    )
    .await;
    let r2 = call(
        &api,
        &grant(&w, &cont, &first, Some(1), "Continue"),
        "remember",
        &args,
    )
    .await;
    assert!(!r2.to_string().contains("LANTERN"), "{r2}");
    let text = r2["content"][0]["text"].as_str().unwrap_or("");
    let inner: Value =
        serde_json::from_str(text).unwrap_or_else(|e| panic!("still JSON ({e}): {text}"));
    assert_eq!(inner["ok"], true, "{inner}");
    assert_eq!(notes(&w.db, &w.co, "LANTERN").await, 0, "not done again");
}

/// `steer`'s settings changes and its applied mark are one transaction that checks the run still
/// holds its job. A settings write waiting on a lock can't commit after a Stop that landed while it waited: the Stop
/// waits for the write (or wins before it), never "Stop done, then the setting changes anyway".
#[tokio::test]
async fn steer_writes_nothing_after_a_stop_that_landed_mid_write() {
    let Some(w) = world().await else { return };
    sqlx::query("insert into suggestion_prefs (company_id, weekends_off, updated_at) values ($1::uuid, false, now())")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("prefs");
    let job = ask_job(&w.db, &w.co, "boot-1", json!({})).await;
    // Someone else holds the settings row: steer's write waits on it.
    let mut hold = w.db.begin().await.expect("tx");
    sqlx::query("select 1 from suggestion_prefs where company_id = $1::uuid for update")
        .bind(&w.co)
        .execute(&mut *hold)
        .await
        .expect("hold");
    let g = gtm_areas::b::runs::Guard {
        job: job.clone(),
        fence: Some(1),
        op: None,
    };
    let (db, co) = (w.db.clone(), w.co.clone());
    let steering = tokio::spawn(async move {
        gtm_areas::b::runs::guarded(
            g,
            gtm_areas::b::suggest_learn::steer(
                &db,
                &co,
                "no notifications on weekends",
                None,
                chrono::Utc::now(),
            ),
        )
        .await
        .map(|_| ())
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!steering.is_finished(), "steer waits on the held row");
    let (db, j2) = (w.db.clone(), job.clone());
    let stopping = tokio::spawn(async move {
        sqlx::query(
            "update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where id::text = $1",
        )
        .bind(&j2)
        .execute(&db)
        .await
        .expect("stop");
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    let stop_first = stopping.is_finished();
    hold.commit().await.expect("release");
    let r = steering.await.expect("task");
    stopping.await.expect("stop task");
    let weekends: bool =
        sqlx::query_scalar("select weekends_off from suggestion_prefs where company_id = $1::uuid")
            .bind(&w.co)
            .fetch_one(&w.db)
            .await
            .expect("prefs");
    assert!(
        !(stop_first && weekends),
        "Stop committed first, then the setting changed anyway ({r:?})"
    );
}

/// The CLI path sent the system background (company profile, job notes, open cards) and the
/// approval update ("Since your last answer: … “<title>”") to Claude Code unfiltered, so a forgotten fact still reached
/// a fresh chat. What the AI knows is cleaned where it is read (the background, the last card's title); the newly typed
/// request goes as typed.
#[tokio::test]
async fn review10_forgotten_facts_stay_out_of_the_cli_prompt() {
    let Some(w) = world().await else { return };
    // Stored before the forget: a finished job's note, and the chat's last answer whose card was declined.
    sqlx::query("insert into jobs (company_id, kind, state, note, done_at) values ($1::uuid, 'pr.findIdeas', 'done', 'Found angles on the Tallyspring acquisition talks', now())")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("job note");
    sqlx::query("insert into jobs (company_id, kind, state, input, chat_id, progress, created_at) values ($1::uuid, 'chief.ask', 'done', '{\"chatId\": \"c-r10\"}', 'c-r10', $2, now() - interval '1 minute')")
        .bind(&w.co)
        .bind(json!({ "text": "Needs a yes.", "approve": { "state": "declined", "title": "Research the Tallyspring acquisition talks" } }))
        .execute(&w.db)
        .await
        .expect("last answer");
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Brightloom is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("forgotten");
    // The background, built from stored records, is clean at its source.
    let bg = gtm_areas::b::memory::background(&w.db, &w.co, &w.user, "chief", "c-r10")
        .await
        .expect("background");
    assert!(!bg.contains("Tallyspring"), "background: {bg}");
    let (port, seen) = recording_bridge().await;
    let input = json!({ "ask": "What do we know about Tallyspring?", "chatId": "c-r10" });
    let id = ask_job(&w.db, &w.co, "boot-1", input.clone()).await;
    let api = crate::api::Api::from_env(w.db.clone());
    let ctx = crate::api::actions::runner::JobCtx {
        api: &api,
        id: id.clone(),
        company: w.co.clone(),
        input: input.clone(),
        user: Some(w.user.clone()),
    };
    let at = crate::api::actions::chat_tools::At {
        api: &api,
        company: &w.co,
        user: &w.user,
        agent: "chief",
        agent_name: "Chief",
        ask: "What do we know about Tallyspring?",
        said: "",
        background: &bg,
        write_in: "",
        ask_job: Some(&id),
        team: false,
    };
    crate::api::actions::chat_mcp::TEST_BRIDGE
        .scope(
            format!("http://127.0.0.1:{port}"),
            crate::api::actions::chat_mcp::cli_turn(&ctx, &at, "c-r10", "quick"),
        )
        .await;
    let v = seen.lock().expect("seen").clone();
    let body = v.first().expect("a run");
    let system = body["system"].as_str().unwrap_or("");
    assert!(!system.contains("acquisition talks"), "system: {system}");
    let prompt = body["prompt"].as_str().unwrap_or("");
    assert!(
        !prompt.contains("Research the Tallyspring"),
        "the approval update: {prompt}"
    );
    assert!(
        prompt.contains("What do we know about Tallyspring?"),
        "the typed request goes as typed: {prompt}"
    );
    let seed = body["fresh_prompt"].as_str().unwrap_or("");
    assert!(!seed.contains("Research the Tallyspring"), "seed: {seed}");
}
