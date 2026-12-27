//! A person's own API key (the app's pipeline/ai/keys.check.ts): Anthropic, OpenAI and OpenRouter against a stand-in
//! provider on this machine (no real calls, no spend), real Postgres. Out of credit: the key is marked "Stopped
//! working" with the app's words, the company stops counting it as connected, the run fails once in plain words (no
//! retry) and /api/ai gives the screen what its banner reads.

use axum::{
    Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, Request, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use gtm_areas::b::ai;
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const GOOD_ANT: &str = concat!("sk", "-ant-api03-GOODKEYgoodkeyGOODKEY1234");
const GOOD_OAI: &str = concat!("sk", "-proj-GOODKEYgoodkeyGOODKEY5678");
const GOOD_OR: &str = concat!("sk", "-or-v1-GOODKEYgoodkeyGOODKEY9abc");

#[derive(Default)]
struct Fake {
    seen: Vec<(String, HeaderMap, Value)>,
    refuse: bool,
    broke: bool,
}
type Shared = Arc<Mutex<Fake>>;

/// The stand-in provider: model lists, OpenRouter's key check, and an answer that repeats what it was sent.
async fn provider(State(f): State<Shared>, uri: Uri, h: HeaderMap, body: Bytes) -> Response {
    let url = uri.path().to_owned()
        + uri
            .query()
            .map(|q| format!("?{q}"))
            .as_deref()
            .unwrap_or("");
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let key = h
        .get("x-api-key")
        .or_else(|| h.get("authorization"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim_start_matches("Bearer ")
        .to_owned();
    let (refuse, broke) = {
        let mut f = f.lock().expect("lock");
        f.seen.push((url.clone(), h.clone(), body.clone()));
        (f.refuse, f.broke)
    };
    let j = |v: Value, s: u16| {
        (
            StatusCode::from_u16(s).expect("status"),
            [(header::CONTENT_TYPE, "application/json")],
            v.to_string(),
        )
            .into_response()
    };
    if ![GOOD_ANT, GOOD_OAI, GOOD_OR].contains(&key.as_str()) || refuse {
        return j(
            json!({ "error": { "type": "authentication_error", "message": format!("invalid x-api-key {key}") } }),
            401,
        );
    }
    if broke {
        return j(
            json!({ "error": { "message": "Your credit balance is too low to access the API" } }),
            400,
        );
    }
    match url.as_str() {
        "/anthropic/v1/models?limit=100" => j(
            json!({ "data": [
                { "id": "claude-opus-9", "display_name": "Claude Opus 9", "created_at": "2026-11-01T00:00:00Z" },
                { "id": "claude-sonnet-9", "display_name": "Claude Sonnet 9", "created_at": "2026-11-01T00:00:00Z" }] }),
            200,
        ),
        "/openai/v1/models" => j(
            json!({ "data": [{ "id": "gpt-9", "created": 3 }, { "id": "gpt-9-mini", "created": 4 }, { "id": "gpt-4o-audio-preview", "created": 5 },
                { "id": "text-embedding-3-large", "created": 6 }, { "id": "gpt-9-2026-10-01", "created": 2 }] }),
            200,
        ),
        "/openrouter/v1/key" => j(json!({ "data": { "label": "x" } }), 200),
        "/openrouter/v1/models" => j(
            json!({ "data": [{ "id": "anthropic/claude-sonnet-9", "name": "Anthropic: Claude Sonnet 9", "created": 9 },
                { "id": "anthropic/claude-sonnet-8", "name": "old", "created": 1 }, { "id": "openai/gpt-9-mini", "name": "mini", "created": 8 },
                { "id": "openai/gpt-9", "name": "OpenAI: GPT-9", "created": 7 }, { "id": "meta/llama", "name": "Llama", "created": 6 }] }),
            200,
        ),
        "/anthropic/v1/messages" => {
            let kinds: Vec<&str> = body["messages"][0]["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["type"].as_str())
                .collect();
            j(
                json!({ "content": [{ "type": "text", "text": format!("anthropic:{}:{}:{}", body["model"].as_str().unwrap_or(""),
                    body["system"].as_str().unwrap_or(""), kinds.join("+")) }], "stop_reason": "end_turn" }),
                200,
            )
        }
        u if u.ends_with("/v1/chat/completions") => {
            let roles: Vec<&str> = body["messages"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m["role"].as_str())
                .collect();
            let who = if u.starts_with("/openrouter") {
                "openrouter"
            } else {
                "openai"
            };
            // A table cell asks for one JSON field (the app's writeOrExtract).
            if body["messages"]
                .to_string()
                .contains("B2B prospecting table")
            {
                return j(
                    json!({ "choices": [{ "message": { "content": format!("Sure: {{\"text\":\"Hi Ana, from {}\"}}", body["model"].as_str().unwrap_or("")) }, "finish_reason": "stop" }] }),
                    200,
                );
            }
            j(
                json!({ "choices": [{ "message": { "content": format!("{who}:{}:{}", body["model"].as_str().unwrap_or(""), roles.join("+")) }, "finish_reason": "stop" }] }),
                200,
            )
        }
        _ => j(json!({ "error": { "message": "not found" } }), 404),
    }
}

async fn send(
    app: &Router,
    m: &str,
    uri: &str,
    b: Value,
    cookie: &str,
) -> (StatusCode, Value, String) {
    let req = Request::builder()
        .method(m)
        .uri(uri)
        .header("host", "app.test")
        .header("content-type", "application/json")
        .header(header::COOKIE, cookie)
        .body(if b.is_null() {
            Body::empty()
        } else {
            Body::from(b.to_string())
        })
        .expect("req");
    let r = app.clone().oneshot(req).await.expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    let text = String::from_utf8_lossy(&bytes).into_owned();
    (
        st,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        text,
    )
}

async fn ask(
    db: &gtm_db::PgPool,
    ws: &str,
    user: &str,
    system: Option<&str>,
) -> Result<String, String> {
    ai::ask(
        db,
        ws,
        Some(user),
        ai::Ask {
            system,
            prompt: "Write a post",
            model: Some("haiku"),
            ..Default::default()
        },
    )
    .await
    .map(|a| a.text)
    .map_err(|e| e.to_string())
}

#[tokio::test]
async fn own_key_checked_used_and_out_of_credit_stops_it() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");

    // The stand-in provider on this machine; every provider's address points at it.
    let fake: Shared = Arc::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let fapp = Router::new().fallback(provider).with_state(fake.clone());
    tokio::spawn(async move {
        let _ = axum::serve(listener, fapp).await;
    });
    ai::set_test_base(Some(&format!("http://{addr}")));
    let last = |f: &Shared| {
        f.lock()
            .expect("lock")
            .seen
            .last()
            .cloned()
            .expect("a call")
    };

    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Keys') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let me = gtm_auth::own::user_by_email(&db, "keys@example.com", "Kim Keys")
        .await
        .expect("me");
    let mate = gtm_auth::own::user_by_email(&db, "mate-keys@example.com", "Mo Mate")
        .await
        .expect("mate");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $3::uuid, 'owner'), ($2::uuid, 'company', $3::uuid, 'editor')")
        .bind(&me.id).bind(&mate.id).bind(&ws).execute(&db).await.expect("roles");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &me.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api.clone(), true);
    let connected = || gtm_areas::outbound::settings::writer_connected(&db, &ws);
    let key_of = |who: &'static str| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            ai::key_for(&db, who, &ws)
                .await
                .expect("key_for")
                .map(|k| k.user_id)
        }
    };

    // Nothing connected yet.
    assert!(!connected().await.expect("conn"));
    assert!(!gtm_areas::abm_lp::base::writer_connected(&db, &ws).await);
    let (st, v, _) = send(&app, "GET", "/api/ai", Value::Null, &cookie).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["writer"].clone(), v["key"].clone(), v["waiting"].clone()),
        (Value::Null, Value::Null, json!(false))
    );

    // A wrong key is refused in plain words, never echoed, and isn't saved; a garbled one too.
    let (st, v, text) = send(&app, "POST", "/api/ai", json!({ "action": "key_save", "provider": "anthropic", "key": concat!("sk", "-ant-WRONGwrongWRONGwrong00") }), &cookie).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Anthropic didn't accept this key · check it and add it again")
        )
    );
    assert!(!text.contains("WRONG"));
    let (st, v, _) = send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "anthropic", "key": "short" }),
        &cookie,
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("That doesn't look like a Anthropic key · copy it again")
        )
    );
    assert_eq!(
        send(&app, "GET", "/api/ai", Value::Null, &cookie).await.1["key"],
        Value::Null
    );

    // Anthropic: checked by listing models (free), Sonnet recommended, sealed, only …1234 readable.
    let (st, v, _) = send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "anthropic", "key": format!("  {GOOD_ANT}\n") }),
        &cookie,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["model"], "claude-sonnet-9");
    assert_eq!(
        v["models"]
            .as_array()
            .map(|m| m.iter().map(|x| x["id"].clone()).collect::<Vec<_>>()),
        Some(vec![json!("claude-opus-9"), json!("claude-sonnet-9")])
    );
    let row: Value = sqlx::query_scalar("select to_jsonb(k) from ai_keys k where user_id = $1")
        .bind(&me.id)
        .fetch_one(&db)
        .await
        .expect("row");
    assert!(
        !row.to_string().contains(&GOOD_ANT[8..]),
        "the key is stored sealed"
    );
    assert_eq!(row["hint"], "1234");

    // The screen's view: the key writes; no key material.
    let (_, v, text) = send(&app, "GET", "/api/ai", Value::Null, &cookie).await;
    assert_eq!(
        (
            v["writer"].as_str(),
            v["key"]["provider"].as_str(),
            v["key"]["hint"].as_str()
        ),
        (Some("key"), Some("anthropic"), Some("1234"))
    );
    assert!(!text.contains(&GOOD_ANT[8..]));

    // Writing goes to the provider with the person's key, model and system prompt; the caller's "haiku" is ignored.
    assert_eq!(
        ask(&db, &ws, &me.id, Some("Be brief")).await.as_deref(),
        Ok("anthropic:claude-sonnet-9:Be brief:text")
    );
    let (_, h, b) = last(&fake);
    assert_eq!(
        h.get("x-api-key").and_then(|v| v.to_str().ok()),
        Some(GOOD_ANT)
    );
    assert_eq!(b["max_tokens"], 16000);

    // Teammates' and scheduled work use the company's working key; the company counts as connected.
    assert!(connected().await.expect("conn"));
    assert!(gtm_areas::abm_lp::base::writer_connected(&db, &ws).await);
    assert_eq!(key_of("system").await.as_deref(), Some(me.id.as_str()));
    assert_eq!(
        key_of("MATE-KEYS@EXAMPLE.COM").await.as_deref(),
        Some(me.id.as_str())
    );

    // Changing the model takes effect on the next draft.
    let (st, _, _) = send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_model", "model": "claude-opus-9" }),
        &cookie,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        ask(&db, &ws, &me.id, None)
            .await
            .expect("ask")
            .contains("claude-opus-9")
    );

    // OpenAI: chat models only, the newest full model recommended, system message first, a Bearer key.
    let (_, v, _) = send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "openai", "key": GOOD_OAI }),
        &cookie,
    )
    .await;
    assert_eq!(
        v["models"]
            .as_array()
            .map(|m| m.iter().map(|x| x["id"].clone()).collect::<Vec<_>>()),
        Some(vec![json!("gpt-9-mini"), json!("gpt-9")])
    );
    assert_eq!(v["model"], "gpt-9");
    assert_eq!(
        ask(&db, &ws, &me.id, Some("s")).await.as_deref(),
        Ok("openai:gpt-9:system+user")
    );
    let (_, h, _) = last(&fake);
    assert_eq!(
        h.get("authorization").and_then(|v| v.to_str().ok()),
        Some(format!("Bearer {GOOD_OAI}").as_str())
    );

    // OpenRouter: key checked on its own endpoint, a short list of the newest from each lab, any model id works.
    let (_, v, _) = send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "openrouter", "key": GOOD_OR }),
        &cookie,
    )
    .await;
    assert_eq!(
        v["models"]
            .as_array()
            .map(|m| m.iter().map(|x| x["id"].clone()).collect::<Vec<_>>()),
        Some(vec![
            json!("anthropic/claude-sonnet-9"),
            json!("openai/gpt-9")
        ])
    );
    assert_eq!(v["model"], "anthropic/claude-sonnet-9");
    assert!(
        fake.lock()
            .expect("lock")
            .seen
            .iter()
            .any(|s| s.0 == "/openrouter/v1/key")
    );
    assert_eq!(
        ask(&db, &ws, &me.id, None).await.as_deref(),
        Ok("openrouter:anthropic/claude-sonnet-9:user")
    );
    send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_model", "model": "meta/llama" }),
        &cookie,
    )
    .await;
    assert_eq!(
        ask(&db, &ws, &me.id, None).await.as_deref(),
        Ok("openrouter:meta/llama:user")
    );

    // Out of credit, in a background run: it fails once with the app's words (no retry), shows on Work, the key is
    // marked, the company stops counting it, and /api/ai gives the banner what it reads.
    sqlx::query("insert into needs_attention (company_id, id, agent, grp, title) values ($1::uuid, 'n1', 'search', 'needs', 'Approve the plan')")
        .bind(&ws).execute(&db).await.expect("need");
    fake.lock().expect("lock").broke = true;
    let calls = fake.lock().expect("lock").seen.len();
    let (job, _) = gtm_areas::b::jobs::enqueue(
        &db,
        &ws,
        "chief.brief",
        &json!({ "userId": me.id }),
        Default::default(),
    )
    .await
    .expect("job");
    crate::api::actions::runner::run_job(&api, &job)
        .await
        .expect("run");
    fake.lock().expect("lock").broke = false;
    let credit = "Your OpenRouter account is out of credit · add credit there, then try again";
    let (state, error, attempts): (String, Option<String>, i32) =
        sqlx::query_as("select state, error, attempts from jobs where id::text = $1")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("job row");
    assert_eq!(
        (state.as_str(), error.as_deref(), attempts),
        ("failed", Some(credit), 1)
    );
    assert_eq!(
        fake.lock().expect("lock").seen.len(),
        calls + 1,
        "asked once, not retried"
    );
    let card: String = sqlx::query_scalar(
        "select sub from needs_attention where company_id = $1::uuid and id = 'failed:chief.brief'",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("work card");
    assert_eq!(card, credit);
    assert!(!connected().await.expect("conn"));
    assert!(!gtm_areas::abm_lp::base::writer_connected(&db, &ws).await);
    assert_eq!(key_of("system").await, None);
    let (_, v, _) = send(&app, "GET", "/api/ai", Value::Null, &cookie).await;
    assert_eq!(
        (
            v["writer"].clone(),
            v["waiting"].clone(),
            v["key"]["last_error"].as_str(),
            v["key"]["provider"].as_str()
        ),
        (Value::Null, json!(true), Some(credit), Some("openrouter"))
    );

    // A 402 reads the same; adding the key again clears it.
    assert_eq!(
        ai::key_fail("anthropic", 402, "{}"),
        ai::KeyFail::Refused(ai::out_of_credit("anthropic"))
    );
    assert_eq!(
        ai::key_fail(
            "openai",
            429,
            r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details"}}"#
        ),
        ai::KeyFail::Refused(
            "Your OpenAI account is out of credit · add credit there, then try again".into()
        )
    );
    send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "openrouter", "key": GOOD_OR }),
        &cookie,
    )
    .await;
    assert_eq!(
        send(&app, "GET", "/api/ai", Value::Null, &cookie).await.1["key"]["last_error"],
        Value::Null
    );
    assert!(connected().await.expect("conn"));

    // A key revoked at the provider: marked the same way.
    fake.lock().expect("lock").refuse = true;
    assert!(ask(&db, &ws, &me.id, None).await.is_err());
    fake.lock().expect("lock").refuse = false;
    let (_, v, _) = send(&app, "GET", "/api/ai", Value::Null, &cookie).await;
    assert_eq!(
        v["key"]["last_error"],
        "OpenRouter didn't accept this key · check it and add it again"
    );

    // Table AI cells write on the company's key (the app's askCompanyAi); out of credit, the cell waits with the
    // provider's words and the key is marked.
    send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_save", "provider": "openrouter", "key": GOOD_OR }),
        &cookie,
    )
    .await;
    let engine = gtm_engine::executor::Engine::mock(db.clone()).with_writer(ai::cell_writer());
    let col = gtm_engine::ColumnRecord {
        id: uuid::Uuid::new_v4(),
        table_id: uuid::Uuid::new_v4(),
        key: "line".into(),
        name: "First line".into(),
        kind: "ai".into(),
        config: json!({ "prompt": "Write a first line for {{first_name}}", "context": { "first_name": "{{first_name}}" } }),
        run_condition: None,
        depends_on: vec![],
        position: 0,
        version: 1,
    };
    let mut values = gtm_engine::RowValues::new();
    values.insert("first_name".into(), json!("Ana"));
    let o = gtm_engine::data::CallOptions::new(uuid::Uuid::parse_str(&ws).expect("ws id"));
    let out = engine.execute(&col, &values, &o).await.expect("cell");
    assert_eq!(
        (out.status.as_str(), out.display.as_str()),
        ("done", "Hi Ana, from anthropic/claude-sonnet-9")
    );
    let (_, _, b) = last(&fake);
    let asked = b["messages"][0]["content"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(
        asked.contains("Write a first line for Ana") && asked.contains("\"first_name\": \"Ana\""),
        "{asked}"
    );
    fake.lock().expect("lock").broke = true;
    let out = engine.execute(&col, &values, &o).await.expect("cell");
    fake.lock().expect("lock").broke = false;
    assert_eq!(
        (out.status.as_str(), out.error.as_deref()),
        ("on_hold", Some(credit))
    );
    assert_eq!(key_of("system").await, None, "the key is marked");
    // No working key and no connected writer: the cell waits for one.
    let out = engine.execute(&col, &values, &o).await.expect("cell");
    assert_eq!(
        (out.status.as_str(), out.error.as_deref()),
        (
            "on_hold",
            Some("Waiting for your Claude or ChatGPT · reconnect it to carry on")
        )
    );

    // Remove deletes the key.
    send(
        &app,
        "POST",
        "/api/ai",
        json!({ "action": "key_remove" }),
        &cookie,
    )
    .await;
    assert_eq!(
        send(&app, "GET", "/api/ai", Value::Null, &cookie).await.1["key"],
        Value::Null
    );
    assert!(!connected().await.expect("conn"));
    ai::set_test_base(None);
}
