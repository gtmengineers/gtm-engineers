//! live updates silently dropped changes when the server was busy (lagged
//! events skipped). Its own test binary: the live hub is one per process.
use axum::{
    body::Body,
    http::{Request, header},
};
use futures_util::StreamExt;
use gtm_auth::member::Auth;
use gtm_db::testing::TempPg;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

// a stream that falls behind (more changes than the hub keeps) must get a resync, never silence.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "open: /api/live skips RecvError::Lagged with `continue` and sends no resync (api/data.rs)"]
async fn a_lagged_live_stream_is_told_to_resync() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Liveco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let u = gtm_auth::own::user_by_email(&db, "live@live.example", "Liv")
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
    let mut api = gtm_server::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = gtm_server::api::routes(api, true);
    let r = app
        .oneshot(
            Request::builder()
                .uri("/api/live")
                .header("host", "app.test")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert!(r.status().is_success(), "{}", r.status());
    let mut body = r.into_body().into_data_stream();
    let mut text = String::new();
    // Up to "ready": the hub is listening.
    while !text.contains("event: ready") {
        let c = tokio::time::timeout(Duration::from_secs(10), body.next())
            .await
            .expect("ready in time")
            .expect("open")
            .expect("chunk");
        text.push_str(&String::from_utf8_lossy(&c));
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    // A burst while nobody reads the stream: far more than the hub's 256 plus the stream's 64.
    let mut tx = db.begin().await.expect("tx");
    for v in 0..1500 {
        sqlx::query("select pg_notify('gtm_changed', $1)")
            .bind(json!({ "company": co, "keys": ["work"], "version": v }).to_string())
            .execute(&mut *tx)
            .await
            .expect("notify");
    }
    tx.commit().await.expect("commit");
    tokio::time::sleep(Duration::from_secs(3)).await;
    // Now read everything that comes.
    while let Ok(Some(Ok(c))) = tokio::time::timeout(Duration::from_secs(3), body.next()).await {
        text.push_str(&String::from_utf8_lossy(&c));
    }
    let changed = text.matches("event: changed").count();
    assert!(
        changed < 1500,
        "the stream didn't fall behind ({changed} changes): the test needs a bigger burst"
    );
    assert!(
        text.contains("resync"),
        "{changed} of 1500 changes arrived and no resync was sent"
    );
}
