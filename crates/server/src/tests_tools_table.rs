//! Route expectations hand-written from tools/route.ts and tools/to-table.ts.
//! Requires PG_BIN outside the sandbox; no test silently skips a missing database.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;
async fn call(app: &axum::Router, method: &str, url: &str, body: Value) -> (StatusCode, Value) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(url)
                .header("host", "127.0.0.1")
                .header("origin", "http://127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("test value"),
        )
        .await
        .expect("test value");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2_000_000)
        .await
        .expect("test value");
    (status, serde_json::from_slice(&bytes).expect("test value"))
}
#[tokio::test]
async fn tools_table_routes() {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must start real Postgres");
    let db = gtm_db::connect(&pg.url, 8).await.expect("test value");
    let ws = gtm_engine::tables::create_workspace(&db, "Tools routes")
        .await
        .expect("test value")
        .to_string();
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = std::sync::Arc::new(gtm_auth::member::Auth::Local {
        workspace_id: Some(ws.clone()),
    });
    api.search.data = None;
    let app = crate::api::routes(api, true);
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/tools?tables_for=companies-enrich",
            Value::Null
        )
        .await,
        (StatusCode::OK, json!({"tables":[]}))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/tools",
            json!({"action":"to_column","id":"unknown"})
        )
        .await,
        (StatusCode::BAD_REQUEST, json!({"error":"No such tool"}))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/tools",
            json!({"action":"to_table","id":"unknown"})
        )
        .await,
        (StatusCode::NOT_FOUND, json!({"error":"No such tool"}))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/tools",
            json!({"action":"to_column","id":"companies-jobs","table_id":"missing"})
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"That table is gone"})
        )
    );
    let (status,r) = call(&app,"POST","/api/tools",json!({"action":"to_table","id":"people-search","input":{"company_domain":"example.test","limit":2},"every":"daily"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(r["kind"], "person");
    assert_eq!(r["note"], "2 new (0 already here)");
    assert_eq!(r["every"], "daily");
    assert_eq!(r.as_object().expect("test value").len(), 4);
    let table = r["tableId"].as_str().expect("test value");
    let (status, listed) = call(
        &app,
        "GET",
        "/api/tools?tables_for=people-enrich",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["tables"][0]["id"], table);
    assert_eq!(listed["tables"][0]["row_count"], 2);
    assert_eq!(
        listed["tables"][0].as_object().expect("test value").len(),
        3
    );
    let (status, col) = call(
        &app,
        "POST",
        "/api/tools",
        json!({"action":"to_column","id":"linkedin-user-posts","table_id":table}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(col["tableId"], table);
    assert_eq!(col["ran"], 2);
    assert_eq!(col.as_object().expect("test value").len(), 4);
    let (status,r) = call(&app,"POST","/api/tools",json!({"action":"to_table","id":"people-search","input":{"company_domain":"example.test","limit":2},"table_id":table})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(r["tableId"], table);
    assert_eq!(r["note"], "0 new (2 already here)");
    assert_eq!(r["every"], "once");
    let (status, error) = call(
        &app,
        "POST",
        "/api/tools",
        json!({"action":"to_table","id":"people-search","input":{}}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .expect("test value")
            .starts_with("Fill in one of:")
    );
    let empty = gtm_engine::tables::create_table(&db, &ws, "No suitable input", "record")
        .await
        .expect("test value")
        .to_string();
    let (status, error) = call(
        &app,
        "POST",
        "/api/tools",
        json!({"action":"to_column","id":"linkedin-user-posts","table_id":empty}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error["error"]
            .as_str()
            .expect("test value")
            .contains("needs a linkedin link column in that table")
    );
}
