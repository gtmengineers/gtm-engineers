//! One tool run on its own (fake live errors, raw rows, in memory). In a program of its own: the database tests in
//! `tools_table.rs` switch on the spend guard for the whole process, and these runs have no company or database.
use gtm_providers::{HttpPolicy, Mode, Providers};
use serde_json::{Value, json};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

#[tokio::test]
async fn tool_operation_fake_live_errors_and_raw_rows() {
    let mock = MockServer::start().await;
    let provider = Providers::new(
        Mode::Live,
        mock.uri(),
        Some("fixture-token".into()),
        HttpPolicy {
            max_attempts: 1,
            ..Default::default()
        },
    )
    .expect("test value");
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"items":[{"domain":"example.test","name":"Example"}]})),
        )
        .mount(&mock)
        .await;
    let tool = gtm_engine::toolkit::get("companies-enrich").expect("test value");
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "fixture",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(
        r.data,
        Some(json!([{"domain":"example.test","name":"Example"}]))
    );
    mock.reset().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({"error":"busy"})))
        .mount(&mock)
        .await;
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "error",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "error");
    assert_eq!(r.message.as_deref(), Some("The source didn't answer"));
    assert_eq!(r.retryable, Some(true));
}

#[tokio::test]
async fn tool_operation_in_memory() {
    let tool = gtm_engine::toolkit::get("companies-enrich").expect("test value");
    let response = |body: Value| gtm_providers::Response {
        status: 200,
        body,
        cost_usd: 0.,
        call_id: None,
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    };
    let provider = Providers::new(
        Mode::Mock,
        "http://127.0.0.1:1",
        Some("synthetic-fixture".into()),
        HttpPolicy::default(),
    )
    .expect("test value")
    .with_mock(
        &tool.endpoint,
        response(
            json!({"output":{"companies":[{"name":"Example","domain":"example.test"}]},"_treg":{}}),
        ),
    );
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "rows",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(
        r.data,
        Some(json!([{"name":"Example","domain":"example.test"}]))
    );
    let provider = provider.with_mock(&tool.endpoint, response(Value::Null));
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "empty",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "miss");
    let mut pending = response(json!({}));
    pending.pending = true;
    let provider = provider.with_mock(&tool.endpoint, pending);
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test"}),
        "workspace",
        "pending",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "error");
    assert_eq!(r.message.as_deref(), Some("The source didn't answer"));
    assert_eq!(r.retryable, Some(true));
    let r = gtm_engine::toolkit::run(Some(&provider), tool, &json!({}), "workspace", "invalid")
        .await
        .expect("test value");
    assert_eq!(r.kind, "error");
    assert!(
        r.message
            .as_deref()
            .expect("test value")
            .starts_with("Fill in one of:")
    );
    let tool = gtm_engine::toolkit::get("linkedin-user-posts").expect("test value");
    let r = gtm_engine::toolkit::run(
        None,
        tool,
        &json!({"linkedin_url":"https://linkedin.com/in/jane","limit":2}),
        "workspace",
        "sample",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(r.cost_usd, 0.);
    assert_eq!(
        r.data.as_ref().expect("test value")["data"]["posts"]
            .as_array()
            .expect("test value")
            .len(),
        2
    );
}
