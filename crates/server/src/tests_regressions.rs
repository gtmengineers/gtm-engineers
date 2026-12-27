//! Regression tests: problems found once that must not come back. The ones still open are ignored, with the reason:
//! switch them on when the fix lands.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn call(app: &Router, m: &str, uri: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(m)
                .uri(uri)
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(if b.is_null() {
                    Body::empty()
                } else {
                    Body::from(b.to_string())
                })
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

struct Co {
    db: gtm_db::PgPool,
    co: String,
    user: String,
    cookie: String,
}

async fn company(pg: &gtm_db::testing::TempPg) -> Co {
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Regressco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let u = gtm_auth::own::user_by_email(&db, "owner@regress.example", "Ola")
        .await
        .expect("user");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&u.id)
        .bind(&co)
        .execute(&db)
        .await
        .expect("role");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &u.id).await.expect("sid")
    );
    Co {
        db,
        co,
        user: u.id,
        cookie,
    }
}

fn app(db: &gtm_db::PgPool, composio: Option<&MockServer>) -> Router {
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    if let Some(f) = composio {
        api.composio_base = f.uri();
    }
    crate::api::routes(api, true)
}

// the AI got only the first 300 characters of each tool result and 20 items per list. The desktop CLI path gets
// the result whole (a 6,000-character field and 50 items).
#[test]
fn cli_tool_results_arrive_whole() {
    let long = "x".repeat(5_990) + "THE-END";
    let items: Vec<Value> = (1..=50)
        .map(|i| json!({ "n": i, "title": format!("Item {i}") }))
        .collect();
    let v = json!({ "body": long, "items": items });
    let s = crate::api::actions::chat_tools::whole(&v, 0);
    assert!(s.contains("THE-END"), "the long field was cut");
    assert!(s.contains("Item 50"), "the list was shortened");
    assert!(
        !s.contains("more characters") && !s.contains("…and "),
        "{}",
        &s[..200]
    );
}

// (the open half) the API-key step loop still shortens every result to 300 characters / 20 items.
#[test]
#[ignore = "partly: the API-key path still uses compact() 300 chars / 20 items / 8,000 total (chat_tools.rs capped)"]
fn api_key_tool_results_arrive_whole_or_say_how_to_read_on() {
    let long = "x".repeat(5_990) + "THE-END";
    let items: Vec<Value> = (1..=50)
        .map(|i| json!({ "n": i, "title": format!("Item {i}") }))
        .collect();
    let v = json!({ "body": long, "items": items });
    let s = crate::api::actions::chat_tools::capped(&v);
    let read_on = s.contains("_offset");
    assert!(
        (s.contains("THE-END") && s.contains("Item 50")) || read_on,
        "cut with no way to read the rest: {}",
        &s[s.len().saturating_sub(300)..]
    );
}

// the app sign-in expired after 30 days with no renewal. A session used on day 29 is still valid on day 31.
#[tokio::test]
#[ignore = "partly: session_of only touches last_seen; expires_at is never extended (auth/own.rs)"]
async fn a_session_used_on_day_29_is_valid_on_day_31() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    // Day 29: one day left.
    sqlx::query("update sessions set created_at = now() - interval '29 days', expires_at = now() + interval '1 day'")
        .execute(&c.db)
        .await
        .expect("day 29");
    let s = gtm_auth::own::session_of(&c.db, &c.cookie, "")
        .await
        .expect("read");
    assert!(s.is_some(), "valid on day 29");
    // Two days pass.
    sqlx::query("update sessions set created_at = created_at - interval '2 days', expires_at = expires_at - interval '2 days', last_seen = last_seen - interval '2 days'")
        .execute(&c.db)
        .await
        .expect("day 31");
    let s = gtm_auth::own::session_of(&c.db, &c.cookie, "")
        .await
        .expect("read");
    assert!(s.is_some(), "signed out on day 31 although used on day 29");
}

// A test run (chat-walk reg-connections, both tries): "Which of my tools are connected?" got "None of your tools are
// connected yet", never naming the person's AI. The tool's answer now starts with it.
#[tokio::test]
async fn connections_name_your_ai_first() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let v = crate::api::actions::chat_tools::connections(&c.db, &c.co).await;
    let say = v["say"].as_str().unwrap_or("");
    assert!(say.starts_with("Name these in your answer: Your AI"), "{v}");
    assert!(
        say.contains("Settings › Your AI")
            && say.contains("None of your other tools are connected yet."),
        "{say}"
    );
}

// Settings and Chief disagreed on what's connected; Chief said "connect Kit in Settings" but Kit isn't there.
// Every tool Chief can name appears in Settings › Connections.
#[tokio::test]
#[ignore = "partly: Chief's connections list (ROUTES) names tools Settings › Connections doesn't list"]
async fn every_tool_chief_names_is_in_settings_connections() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let v = crate::api::actions::chat_tools::connections(&c.db, &c.co).await;
    let named: Vec<String> = ["connected", "notConnected"]
        .iter()
        .flat_map(|k| v[*k].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x.as_str().map(str::to_owned))
        .chain(
            v["needsReconnecting"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x["tool"].as_str().map(str::to_owned)),
        )
        .collect();
    assert!(!named.is_empty(), "{v}");
    let settings: Vec<String> = gtm_areas::b::frame_company::TOOL_CATALOG
        .iter()
        .filter_map(|t| t["tool"].as_str().map(str::to_lowercase))
        .collect();
    let missing: Vec<&String> = named
        .iter()
        .filter(|n| {
            let n = n.to_lowercase();
            !settings
                .iter()
                .any(|s| n == *s || n.ends_with(s.as_str()) || s.ends_with(n.as_str()))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "Chief can name these, Settings › Connections doesn't list them: {missing:?}"
    );
}

// Disconnect removed the badge but left the sign-in usable. Disconnect calls the provider's disconnect for the
// account and the row is revoked.
#[tokio::test]
async fn disconnect_revokes_the_account_at_the_provider() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let fake = MockServer::start().await;
    gtm_connections::keys::secrets::put(&c.db, &c.co, "key:composio", Some("ak_wiremock_only_123"))
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'slack', 'composio', 'ca_sl', 'active')")
        .bind(&c.co)
        .execute(&c.db)
        .await
        .expect("row");
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [
            { "id": "ca_sl", "status": "ACTIVE", "toolkit": { "slug": "slack" } },
        ] })))
        .mount(&fake)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v3/connected_accounts/ca_sl"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .named("the account revoked at the provider")
        .mount(&fake)
        .await;
    let app = app(&c.db, Some(&fake));
    let (st, v) = call(
        &app,
        "POST",
        "/api/a/frame.removeConnection",
        json!({ "id": "slack" }),
        &c.cookie,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let out = if v.get("result").is_some() {
        &v["result"]
    } else {
        &v
    };
    assert!(
        out["revoked"]
            .as_array()
            .is_some_and(|r| r.iter().any(|x| x == "slack sign-in")),
        "{v}"
    );
    let st: String = sqlx::query_scalar(
        "select status from connections where company_id::text = $1 and tool_key = 'slack'",
    )
    .bind(&c.co)
    .fetch_one(&c.db)
    .await
    .expect("status");
    assert_eq!(st, "revoked");
    let _ = &c.user;
}

// Instantly connected through Composio never got its replies checked: the reply poll reads only companies
// with a pasted INSTANTLY_API_KEY. A Composio-connected Instantly is polled and its reply reaches the inbox.
#[tokio::test]
#[ignore = "open: poll_replies reads only client_secrets INSTANTLY_API_KEY companies (outbound/replies.rs); no Composio path"]
async fn a_composio_instantly_gets_its_replies_checked() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    gtm_connections::keys::secrets::put(&c.db, &c.co, "key:composio", Some("ak_wiremock_only_123"))
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'instantly', 'composio', 'ca_in', 'active')")
        .bind(&c.co)
        .execute(&c.db)
        .await
        .expect("row");
    // Whatever Composio call the fix makes, it reads this company: today the poll never looks at it.
    gtm_areas::outbound::replies::poll_replies(&c.db)
        .await
        .expect("poll");
    let polled: i64 = sqlx::query_scalar(
        "select count(*) from connections where company_id::text = $1 and tool_key = 'instantly' and last_checked_at is not null",
    )
    .bind(&c.co)
    .fetch_one(&c.db)
    .await
    .expect("checked");
    let replies: i64 =
        sqlx::query_scalar("select count(*) from outbound_replies where workspace_id::text = $1")
            .bind(&c.co)
            .fetch_one(&c.db)
            .await
            .expect("replies");
    assert!(
        polled > 0 || replies > 0,
        "the Composio-connected Instantly wasn't polled for replies"
    );
}
