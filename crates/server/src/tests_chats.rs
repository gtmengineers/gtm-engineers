//! Chats on real Postgres: a team-chat post queues each @agent's answer with the post,
//! once, so a lost response or a reload never leaves a placeholder Thinking for good, and one that can't get an answer
//! says so; a thread on an older team-chat message opens; Past chats reaches every chat, a page at a time.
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
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn view(app: &Router, id: &str, q: &str, cookie: &str) -> Value {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v/{id}{q}"))
                .header("host", "app.test")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

struct W {
    _pg: gtm_db::testing::TempPg,
    db: gtm_db::PgPool,
    app: Router,
    co: String,
    me: String,
    cookie: String,
}

async fn world(name: &str) -> Option<W> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres (set PG_BIN)");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, &format!("ann@{name}.example"), "Ann Owner")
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
    // One connection for the server: it has two, and an open tab's live channel holds one. An action that asks for a
    // second while its transaction is open hangs there, so it hangs here.
    let one = gtm_db::connect(&pg.url, 1).await.expect("connect");
    let mut api = crate::api::Api::from_env(one);
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    Some(W {
        _pg: pg,
        db,
        app,
        co,
        me: ann.id,
        cookie,
    })
}

impl W {
    async fn act(&self, name: &str, b: Value) -> Value {
        let (s, r) = post(&self.app, name, b, &self.cookie).await;
        assert_eq!(s, StatusCode::OK, "{name}: {r}");
        r
    }
    async fn team_chat(&self) -> String {
        let r = self
            .act(
                "frame.createTeamChat",
                json!({ "name": "Launch room", "agents": ["abm"] }),
            )
            .await;
        r["id"].as_str().expect("chat id").to_owned()
    }
    /// The answer jobs queued for one placeholder.
    async fn answers(&self, chat: &str, msg: &str) -> Vec<(String, Option<String>)> {
        sqlx::query_as(
            "select state, client_key from jobs where company_id = $1::uuid and kind = 'chief.chatAnswer'
               and input->>'chatId' = $2 and input->>'msgId' = $3",
        )
        .bind(&self.co)
        .bind(chat)
        .bind(msg)
        .fetch_all(&self.db)
        .await
        .expect("answers")
    }
    async fn placeholder(&self, chat: &str, msg: &str) -> (bool, Option<String>) {
        sqlx::query_as(
            "select thinking, text from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3",
        )
        .bind(&self.co)
        .bind(chat)
        .bind(msg)
        .fetch_one(&self.db)
        .await
        .expect("placeholder")
    }
}

/// #7: the post queues the @agent's answer itself, in its own transaction. Before, the answer was a second request
/// from the screen (`askInChat`), so a lost response or a reload after the post left the Thinking line with no job.
#[tokio::test]
async fn area_chats_a_team_post_queues_each_answer_with_the_post() {
    let Some(w) = world("teampost").await else {
        return;
    };
    let chat = w.team_chat().await;
    let post_once = || async {
        w.act(
            "frame.postInChat",
            json!({ "chatId": chat, "msgs": [
                { "id": "m1", "from": w.me, "text": "@ABM research these accounts" },
                { "id": "q1", "from": "abm", "thinking": true },
            ] }),
        )
        .await
    };
    post_once().await;
    // The screen never got to ask (its response was lost, or the page reloaded): the answer is queued anyway.
    let jobs = w.answers(&chat, "q1").await;
    assert_eq!(
        jobs.len(),
        1,
        "the post queues the agent's answer: {jobs:?}"
    );
    // The same post again (Send again after a lost answer) and an older screen's askInChat: still the one job.
    post_once().await;
    w.act(
        "frame.askInChat",
        json!({ "chatId": chat, "msgId": "q1", "agent": "abm", "ask": "@ABM research these accounts" }),
    )
    .await;
    assert_eq!(
        w.answers(&chat, "q1").await.len(),
        1,
        "one answer per placeholder"
    );
}

/// #7: a placeholder that can't get an answer any more (its job failed, or it was posted with no job by an older
/// screen) says so after the sweep instead of Thinking forever.
#[tokio::test]
async fn area_chats_a_stranded_placeholder_says_so() {
    let Some(w) = world("stranded").await else {
        return;
    };
    let chat = w.team_chat().await;
    // An older screen's post: the placeholder only, three minutes ago, and no answer job ever queued.
    sqlx::query("insert into chat_messages (company_id, chat_id, id, author, thinking, at, created_at) values ($1::uuid, $2, 'old', 'abm', true, 'Mon', now() - interval '3 minutes')")
        .bind(&w.co)
        .bind(&chat)
        .execute(&w.db)
        .await
        .expect("old placeholder");
    // A placeholder whose answer job failed.
    w.act(
        "frame.postInChat",
        json!({ "chatId": chat, "msgs": [
            { "id": "m2", "from": w.me, "text": "@ABM what's new?" },
            { "id": "q2", "from": "abm", "thinking": true },
        ] }),
    )
    .await;
    sqlx::query("update jobs set state = 'failed', error = 'boom' where company_id = $1::uuid and kind = 'chief.chatAnswer'")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("fail it");
    let job_failed = sqlx::query_scalar::<_, i64>(
        "select count(*) from jobs where company_id = $1::uuid and kind = 'chief.chatAnswer'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("count");
    if job_failed == 0 {
        // Before the fix the post queued nothing: stand in for the screen's askInChat, then fail it.
        w.act(
            "frame.askInChat",
            json!({ "chatId": chat, "msgId": "q2", "agent": "abm", "ask": "@ABM what's new?" }),
        )
        .await;
        sqlx::query("update jobs set state = 'failed', error = 'boom' where company_id = $1::uuid and kind = 'chief.chatAnswer'")
            .bind(&w.co)
            .execute(&w.db)
            .await
            .expect("fail it");
    }
    crate::api::actions::runs::sweep(&w.db, false)
        .await
        .expect("sweep");
    for id in ["old", "q2"] {
        let (thinking, text) = w.placeholder(&chat, id).await;
        assert!(
            !thinking,
            "{id}: a placeholder with no answer coming isn't Thinking for good"
        );
        assert!(
            text.as_deref().is_some_and(|t| !t.trim().is_empty()),
            "{id}: it says what happened: {text:?}"
        );
    }
}

/// #6: a thread on a message older than the newest 50 opens (the screen asks for that message by id).
#[tokio::test]
async fn area_chats_a_thread_on_an_older_message_opens() {
    let Some(w) = world("threads").await else {
        return;
    };
    let chat = w.team_chat().await;
    for i in 0..60 {
        sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, at, created_at) values ($1::uuid, $2, $3, $4, $5, 'Mon', now() - make_interval(mins => 100 - $6))")
            .bind(&w.co)
            .bind(&chat)
            .bind(format!("m{i}"))
            .bind(&w.me)
            .bind(format!("message {i}"))
            .bind(i)
            .execute(&w.db)
            .await
            .expect("msg");
    }
    sqlx::query("insert into chat_messages (company_id, chat_id, id, thread_id, author, text, at) values ($1::uuid, $2, 'r1', 'm0', $3, 'a reply to the first', 'Mon')")
        .bind(&w.co)
        .bind(&chat)
        .bind(&w.me)
        .execute(&w.db)
        .await
        .expect("reply");
    let v = view(
        &w.app,
        "frame.chatHistory",
        &format!("?chatId={chat}&msgId=m0"),
        &w.cookie,
    )
    .await;
    let rows = v["rows"].as_array().cloned().unwrap_or_default();
    assert_eq!(rows.len(), 1, "the one message asked for: {v}");
    assert_eq!(rows[0]["id"], "m0");
    let replies = rows[0]["replies"].as_array().cloned().unwrap_or_default();
    assert_eq!(replies.len(), 1, "with its replies: {}", rows[0]);
    assert_eq!(replies[0]["text"], "a reply to the first");
}

/// #2: Past chats reaches every chat: a page of 100, then the next page from its cursor, then the end.
#[tokio::test]
async fn area_chats_past_chats_reach_every_chat() {
    let Some(w) = world("manychats").await else {
        return;
    };
    for i in 0..105 {
        let id = format!("c-many-{i:03}");
        gtm_areas::b::chat_store::ensure(&w.db, &w.co, &id, Some(&w.me), "search")
            .await
            .expect("chat");
        gtm_areas::b::chat_store::append(
            &w.db,
            &w.co,
            &id,
            "user",
            &format!("question {i}"),
            None,
            None,
            None,
        )
        .await
        .expect("msg");
        // Distinct, and two chats with the same time (the cursor still keeps them apart).
        sqlx::query("update chat set updated_at = now() - make_interval(mins => $3) where company_id = $1::uuid and id = $2")
            .bind(&w.co)
            .bind(&id)
            .bind(i / 2)
            .execute(&w.db)
            .await
            .expect("time");
    }
    let first = view(&w.app, "chief.chats", "?agent=search", &w.cookie).await;
    let mut seen: Vec<String> = first["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|c| c["id"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(seen.len(), 100, "a page of 100");
    let next = first["nextCursor"]
        .as_str()
        .unwrap_or_else(|| {
            panic!(
                "more chats than a page: a cursor to them ({})",
                first["nextCursor"]
            )
        })
        .to_owned();
    let second = view(
        &w.app,
        "chief.chats",
        &format!("?agent=search&before={}", urlencoding(&next)),
        &w.cookie,
    )
    .await;
    seen.extend(
        second["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|c| c["id"].as_str().unwrap_or("").to_owned()),
    );
    assert!(
        second["nextCursor"].is_null(),
        "the end: {}",
        second["nextCursor"]
    );
    let unique: std::collections::BTreeSet<&String> = seen.iter().collect();
    assert_eq!(unique.len(), 105, "every chat once, the oldest too");
    assert!(
        seen.contains(&"c-many-104".to_owned()),
        "the oldest chat is reachable"
    );
}

fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
