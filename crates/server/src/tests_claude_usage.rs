//!: the person's own Claude account said something about its usage. An answer the desktop bridge
//! marked (its `notice` event, kept as `progress.usage`), an answer whose words say it, and a failure with Claude's plan
//! limit each carry `usage` in chief.asks, so the chat shows the plain card; an ordinary answer and a Codex limit don't.
use axum::{
    body::Body,
    http::{Request, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

#[tokio::test]
async fn claude_usage_messages_reach_the_chat() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Usageco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@usageco.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    let job = |ask: &str, state: &str, progress: Value, error: Option<&str>| {
        let (db, co, by) = (db.clone(), co.clone(), ann.id.clone());
        let (ask, state, error) = (ask.to_owned(), state.to_owned(), error.map(str::to_owned));
        async move {
            sqlx::query("insert into jobs (company_id, created_by, kind, input, state, progress, error) values ($1::uuid, $2::uuid, 'chief.ask', $3, $4, $5, $6)")
                .bind(&co)
                .bind(&by)
                .bind(json!({ "agent": "chief", "ask": ask, "via": "desktop", "chatId": "c-usage" }))
                .bind(&state)
                .bind(progress)
                .bind(error)
                .execute(&db)
                .await
                .expect("job");
        }
    };
    job(
        "marked",
        "done",
        json!({ "text": "Here is today.", "usage": "extra_usage" }),
        None,
    )
    .await;
    job(
        "in words",
        "done",
        json!({ "text": "Third-party apps now draw from your extra usage." }),
        None,
    )
    .await;
    job(
        "limit",
        "failed",
        json!({ "failKind": "limit" }),
        Some("Your Claude plan limit is reached; it resets at 3:00 PM"),
    )
    .await;
    job(
        "codex limit",
        "failed",
        json!({ "failKind": "limit" }),
        Some("Your ChatGPT plan limit for Codex is reached"),
    )
    .await;
    job(
        "plain",
        "done",
        json!({ "text": "Your keyword usage is up 12%." }),
        None,
    )
    .await;
    let r = app
        .oneshot(
            Request::builder()
                .uri("/api/v/chief.asks?chatId=c-usage")
                .header("host", "app.test")
                .header(header::COOKIE, &ca)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    let v: Value = serde_json::from_slice(&bytes).expect("json");
    let usage = |ask: &str| {
        v["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|a| a["ask"] == ask)
            .map(|a| a["usage"].clone())
            .unwrap_or_else(|| panic!("no ask {ask}: {v}"))
    };
    assert_eq!(usage("marked"), json!("extra_usage"));
    assert_eq!(usage("in words"), json!("extra_usage"));
    assert_eq!(usage("limit"), json!("limit"));
    assert_eq!(usage("codex limit"), Value::Null);
    assert_eq!(usage("plain"), Value::Null);
}
