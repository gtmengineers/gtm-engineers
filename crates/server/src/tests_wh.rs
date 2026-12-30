//! `/api/wh/schedule` against real Postgres (Node `sync-every.check.ts`, route half): the list, every, now, pause,
//! resume and the plain 400s. Local sign-in is the owner, so `admin` is true.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn call(app: &axum::Router, method: &str, b: Value) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri("/api/wh/schedule")
                .header("host", "127.0.0.1")
                .header("origin", "http://127.0.0.1")
                .header("content-type", "application/json")
                .body(if b.is_null() {
                    Body::empty()
                } else {
                    Body::from(b.to_string())
                })
                .expect("request"),
        )
        .await
        .expect("response");
    let status = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

#[tokio::test]
async fn wh_schedule_route() {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must provide real Postgres");
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces(name) values('Wh Co') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);

    assert_eq!(
        call(&app, "GET", Value::Null).await,
        (StatusCode::OK, json!({ "sources": [], "admin": true }))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            json!({ "source": "linkedin_ads", "every": 360 })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That source isn't connected" })
        )
    );
    gtm_areas::wh::sync::enable_source(&db, gtm_areas::wh::BUILTIN, &ws, "linkedin_ads", None)
        .await
        .expect("enable");
    let (st, v) = call(&app, "GET", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let s = &v["sources"][0];
    assert_eq!(
        (
            &s["source"],
            &s["everyMinutes"],
            &s["isDefault"],
            &s["defaultMinutes"],
            &s["enabled"],
            &s["status"]
        ),
        (
            &json!("linkedin_ads"),
            &json!(1440),
            &json!(true),
            &json!(1440),
            &json!(true),
            &json!("new")
        ),
        "{v}"
    );
    assert!(s["nextRunAt"].as_str().is_some_and(|t| t.ends_with('Z')));
    assert!(s["lastSyncAt"].is_null() && s["lastError"].is_null());

    let (st, v) = call(
        &app,
        "POST",
        json!({ "source": "linkedin_ads", "every": "360" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            &v["sources"][0]["everyMinutes"],
            &v["sources"][0]["isDefault"]
        ),
        (&json!(360), &json!(false))
    );
    assert!(v.get("admin").is_none());
    assert_eq!(
        call(
            &app,
            "POST",
            json!({ "source": "linkedin_ads", "every": 7 })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick every hour, 6 hours, 12 hours, day, 2 days or week" })
        )
    );
    assert_eq!(
        call(&app, "POST", json!({ "source": "nope", "every": 60 })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown source" })
        )
    );
    let (st, v) = call(
        &app,
        "POST",
        json!({ "source": "linkedin_ads", "every": null }),
    )
    .await;
    assert_eq!(
        (
            st,
            &v["sources"][0]["everyMinutes"],
            &v["sources"][0]["isDefault"]
        ),
        (StatusCode::OK, &json!(1440), &json!(true))
    );
    let (st, v) = call(
        &app,
        "POST",
        json!({ "source": "linkedin_ads", "action": "pause" }),
    )
    .await;
    assert_eq!(
        (st, &v["sources"][0]["enabled"]),
        (StatusCode::OK, &json!(false))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            json!({ "source": "linkedin_ads", "action": "now" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That source isn't connected or is paused" })
        )
    );
    let (st, v) = call(
        &app,
        "POST",
        json!({ "source": "linkedin_ads", "action": "resume" }),
    )
    .await;
    assert_eq!(
        (st, &v["sources"][0]["enabled"]),
        (StatusCode::OK, &json!(true))
    );
    let (st, _) = call(
        &app,
        "POST",
        json!({ "source": "linkedin_ads", "action": "now" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let soon: bool = sqlx::query_scalar(
        "select run_at < now() + interval '30 seconds' from pipeline.job_queue where key = $1",
    )
    .bind(format!("wh:{ws}:linkedin_ads"))
    .fetch_one(&db)
    .await
    .expect("job");
    assert!(soon);
    assert_eq!(
        call(&app, "POST", json!({ "source": "zzz", "action": "resume" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown source zzz" })
        )
    );
    // A body that isn't JSON reads as {}: no source.
    let (st, _) = call(&app, "POST", json!("not an object")).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
