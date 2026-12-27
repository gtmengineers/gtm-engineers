//! The whole connections flow against a fake Composio (127.0.0.1) and a real database: the company's own key
//! (stored sealed), Connect (sign-in setting made once, link), statuses (a working account beats a newer unfinished
//! one; gone ones revoked), a webhook event, Disconnect.
use gtm_connections::{Nothing, keys, service::Service};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

#[tokio::test]
async fn connect_status_webhook_disconnect() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = MockServer::start().await;
    let key = "ak_test_company_key";
    Mock::given(method("GET"))
        .and(path("/api/v3.1/auth_configs"))
        .and(header("x-api-key", key))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
        .expect(1)
        .mount(&fake)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3.1/auth_configs"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"auth_config": {"id": "ac_hubspot"}})),
        )
        .expect(1)
        .mount(&fake)
        .await;
    Mock::given(method("POST")).and(path("/api/v3/connected_accounts/link"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"redirect_url": "https://connect.example/sign-in", "connected_account_id": "ca_new"}))).mount(&fake).await;
    Mock::given(method("GET")).and(path("/api/v3/connected_accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [
            {"id": "ca_unfinished", "status": "INITIATED", "status_reason": "Auth not completed", "toolkit": {"slug": "hubspot"}, "updated_at": "2026-12-18T10:00:00Z"},
            {"id": "ca_works", "status": "ACTIVE", "toolkit": {"slug": "hubspot"}, "updated_at": "2026-12-01T10:00:00Z"},
            {"id": "ca_slack", "status": "EXPIRED", "toolkit": {"slug": "slack"}}
        ]}))).mount(&fake).await;
    Mock::given(method("DELETE"))
        .and(path("/api/v3/connected_accounts/ca_works"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .expect(1)
        .mount(&fake)
        .await;

    let svc = Service {
        db: &db,
        base: fake.uri(),
        app_url: "https://app.example.com".into(),
        after: &Nothing,
    };
    // No key anywhere yet.
    assert_eq!(
        svc.connect(&co, "hubspot", "ann@fernway.com")
            .await
            .expect_err("no key")
            .to_string(),
        "Connections aren't set up yet"
    );
    keys::save(&db, &co, key).await.expect("save key");
    let stored: String = sqlx::query_scalar("select value from client_secrets")
        .fetch_one(&db)
        .await
        .expect("stored");
    assert!(!stored.contains(key), "the key is sealed, never plain");

    assert_eq!(
        svc.connect(&co, "hubspot", "ann@fernway.com")
            .await
            .expect("link"),
        "https://connect.example/sign-in"
    );
    assert_eq!(
        svc.connect(&co, "hubspot", "ann@fernway.com")
            .await
            .expect("again")
            .len(),
        31,
        "sign-in setting cached (made once)"
    );
    assert_eq!(
        svc.connect(&co, "google-ads", "ann")
            .await
            .expect_err("native")
            .to_string(),
        "This one connects somewhere else"
    );
    // A GitHub row that Composio no longer has.
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'github', 'composio', 'ca_gone', 'active')")
        .bind(&co).execute(&db).await.expect("github");

    svc.refresh(&co).await.expect("refresh");
    let rows: Vec<(String, String, Option<String>)> =
        sqlx::query_as("select tool_key, status, account_id from connections order by tool_key")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(
        rows,
        [
            ("github".into(), "revoked".into(), Some("ca_gone".into())),
            ("hubspot".into(), "active".into(), Some("ca_works".into())),
            ("slack".into(), "expired".into(), Some("ca_slack".into())),
        ]
    );

    let changed = svc
        .handle_event(
            &json!({"type": "composio.connected_account.expired", "data": {"id": "ca_works"}}),
        )
        .await
        .expect("event");
    assert!(changed);
    let st: String =
        sqlx::query_scalar("select status from connections where tool_key = 'hubspot'")
            .fetch_one(&db)
            .await
            .expect("st");
    assert_eq!(st, "expired");

    svc.disconnect(&co, "hubspot").await.expect("disconnect");
    let st: String =
        sqlx::query_scalar("select status from connections where tool_key = 'hubspot'")
            .fetch_one(&db)
            .await
            .expect("st");
    assert_eq!(st, "revoked");
    let status = svc.status(&co, false).await.expect("status");
    assert_eq!(status.len(), 3);
}
