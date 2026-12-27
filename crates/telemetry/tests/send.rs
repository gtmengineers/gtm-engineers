//! The hourly send against a fake PostHog: one `usage` event with route patterns and job counts under the install's
//! random id; nothing when nothing happened; nothing at all once switched off.
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn usage_counts_go_to_posthog_and_stop_when_switched_off() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ph = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/batch/"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&ph)
        .await;
    gtm_telemetry::set_target("phc_test", &ph.uri());
    assert!(gtm_telemetry::enabled());

    gtm_telemetry::count_route("POST", "/api/abm/linkedin/campaigns/{id}", false);
    gtm_telemetry::count_route("POST", "/api/abm/linkedin/campaigns/{id}", true);
    gtm_telemetry::count_route("GET", "/api/abm/accounts/ana@nova.com", false);
    gtm_telemetry::count_job("search.write", true);
    gtm_telemetry::count_job("search.write", false);
    gtm_telemetry::flush(Some(&db)).await;

    let got = ph.received_requests().await.expect("requests");
    assert_eq!(got.len(), 1);
    let body: Value = serde_json::from_slice(&got[0].body).expect("json");
    assert_eq!(body["api_key"], "phc_test");
    let e = &body["batch"][0];
    assert_eq!(e["event"], "usage");
    let id: uuid::Uuid = sqlx::query_scalar("select id from install")
        .fetch_one(&db)
        .await
        .expect("install id");
    assert_eq!(e["distinct_id"], id.to_string());
    let p = &e["properties"];
    assert_eq!(
        p["routes"],
        json!({ "POST /api/abm/linkedin/campaigns/{id}": [2, 1] }),
        "a real address is never counted"
    );
    assert_eq!(p["jobs"], json!({ "search.write": [2, 1] }));
    assert_eq!(
        (
            &p["route_calls"],
            &p["jobs_failed"],
            &p["$process_person_profile"]
        ),
        (&json!(2), &json!(1), &json!(false))
    );
    assert!(gtm_telemetry::allowed(e));
    let text = String::from_utf8_lossy(&got[0].body).to_string();
    assert!(!text.contains("nova"), "{text}");

    // Nothing happened → nothing sent.
    gtm_telemetry::flush(Some(&db)).await;
    assert_eq!(ph.received_requests().await.expect("requests").len(), 1);

    // Switched off: nothing is counted or sent.
    gtm_telemetry::set_enabled(false);
    gtm_telemetry::count_route("POST", "/api/abm/flow", false);
    gtm_telemetry::flush(Some(&db)).await;
    gtm_telemetry::set_enabled(true);
    gtm_telemetry::flush(Some(&db)).await;
    assert_eq!(ph.received_requests().await.expect("requests").len(), 1);
}
