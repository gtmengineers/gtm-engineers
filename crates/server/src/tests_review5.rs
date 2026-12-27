//! A test run on real Postgres, through the HTTP routes: another member can't read a private chat answer's
//! events; a Stop that loses the race with the worker claiming its job still stops the run.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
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

struct Two {
    _pg: gtm_db::testing::TempPg,
    db: gtm_db::PgPool,
    co: String,
    ann: String,
    app: Router,
    /// Ann (owner) and Vic (viewer) cookies.
    ca: String,
    cv: String,
}

async fn two() -> Option<Two> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fiveco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@fiveco.example", "Ann")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, "vic@fiveco.example", "Vic")
        .await
        .expect("vic");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $3::uuid, 'owner'), ($2::uuid, 'company', $3::uuid, 'viewer')")
        .bind(&ann.id).bind(&vic.id).bind(&co).execute(&db).await.expect("roles");
    let cookie = |sid: String| format!("gtm_sid={sid}");
    let ca = cookie(
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid"),
    );
    let cv = cookie(
        gtm_auth::own::start_session(&db, &vic.id)
            .await
            .expect("sid"),
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    Some(Two {
        _pg: pg,
        db,
        co,
        ann: ann.id,
        app,
        ca,
        cv,
    })
}

/// A chief.ask job by `by` in `chat` (state `state`), with one streamed text event and a site read.
async fn answer(t: &Two, by: &str, chat: &str, state: &str) -> String {
    sqlx::query(
        "insert into chat (company_id, id, user_id, agent) values ($1::uuid, $2, $3::uuid, 'chief') on conflict do nothing",
    )
    .bind(&t.co)
    .bind(chat)
    .bind(by)
    .execute(&t.db)
    .await
    .expect("chat");
    let id: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, created_by, chat_id, progress)
         values ($1::uuid, 'chief.ask', $4, jsonb_build_object('chatId', $3::text), $2::uuid, $3,
                 '{\"reads\": [{\"url\": \"https://x.test\", \"text\": \"private read\"}]}'::jsonb) returning id::text",
    )
    .bind(&t.co)
    .bind(by)
    .bind(chat)
    .bind(state)
    .fetch_one(&t.db)
    .await
    .expect("job");
    sqlx::query("insert into run_events (run_id, seq, kind, data) values ($1::uuid, 1, 'text', '{\"t\": \"our private margin is 41%\"}')")
        .bind(&id)
        .execute(&t.db)
        .await
        .expect("event");
    id
}

#[tokio::test]
async fn run_events_of_a_private_chat_are_its_owners_only() {
    let Some(t) = two().await else { return };
    let ann = t.ann.clone();
    let job = answer(&t, &ann, "c-ann-private", "done").await;
    // Ann sees her answer.
    let (s, r) = post(&t.app, "chief.runEvents", json!({ "id": job }), &t.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(r.to_string().contains("private margin"), "{r}");
    // Vic, a member of the same company holding the job id: nothing of it.
    let (s, r) = post(&t.app, "chief.runEvents", json!({ "id": job }), &t.cv).await;
    let txt = r.to_string();
    assert!(
        s != StatusCode::OK && !txt.contains("private margin") && !txt.contains("private read"),
        "{s} {r}"
    );
    // Nor its state through Stop.
    let (_, r) = post(&t.app, "chief.stopAsk", json!({ "id": job }), &t.cv).await;
    assert!(!r.to_string().contains("done"), "{r}");
}

/// Stop reads `queued`, the worker claims the job before Stop's update lands: the update changes nothing, so Stop
/// must carry on as a running stop (stopAsked), not answer "ok" with the run going on.
#[tokio::test]
async fn stop_that_loses_the_race_to_the_worker_still_stops() {
    let Some(t) = two().await else { return };
    let ann = t.ann.clone();
    let job = answer(&t, &ann, "c-ann-race", "queued").await;
    // The worker's claim, held open: Stop's read sees `queued`, its update waits on this row.
    let mut worker = t.db.begin().await.expect("tx");
    sqlx::query(
        "update jobs set state = 'running', started_at = now(), attempts = attempts + 1, lease_owner = 'w',
                lease_fence = lease_fence + 1, lease_expires_at = now() + interval '5 minutes' where id::text = $1 and state = 'queued'",
    )
    .bind(&job)
    .execute(&mut *worker)
    .await
    .expect("claim");
    let (app, ca, j2) = (t.app.clone(), t.ca.clone(), job.clone());
    let stopping =
        tokio::spawn(async move { post(&app, "chief.stopAsk", json!({ "id": j2 }), &ca).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    worker.commit().await.expect("commit");
    let (s, r) = stopping.await.expect("stop");
    assert_eq!(s, StatusCode::OK, "{r}");
    let (state, asked): (String, Option<bool>) = sqlx::query_as(
        "select state, (progress->>'stopAsked')::boolean from jobs where id::text = $1",
    )
    .bind(&job)
    .fetch_one(&t.db)
    .await
    .expect("job");
    assert_eq!(state, "running");
    assert_eq!(asked, Some(true), "Stop said ok but the run goes on: {r}");
}
