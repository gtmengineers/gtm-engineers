use gtm_providers::*;
use serde_json::{Value, json};
use std::{process::Command, time::Duration};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};
fn client(base: &str, mode: Mode, token: Option<String>, max_attempts: usize) -> Providers {
    Providers::new(
        mode,
        base,
        token,
        HttpPolicy {
            timeout: Duration::from_secs(2),
            max_attempts,
            backoff: Duration::from_millis(1),
        },
    )
    .expect("client")
}
fn opts() -> CallOptions {
    CallOptions::new("company", "hold-1")
}
async fn call(p: &Providers, a: &mut Attempts) -> Response {
    p.call(
        "treg.google.keywords.ideas",
        &json!({"q":"test"}),
        &opts(),
        a,
        12345,
    )
    .await
    .expect("response")
}
#[tokio::test]
async fn success() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/call/treg.google.keywords.ideas"))
        .and(header("X-Treg-Meta", "customer=company"))
        .and(header("Idempotency-Key", "hold-1"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Treg-Cost-Micro", "850")
                .insert_header("X-Treg-Call-Id", "call-1")
                .insert_header("X-Treg-Served-By", "anyapi.google")
                .set_body_json(
                    json!({"output":{"keywords":["a","b"]},"_treg":{"served_by":"anyapi"}}),
                ),
        )
        .expect(1)
        .mount(&s)
        .await;
    let mut a = Attempts::default();
    let r = call(
        &client(&s.uri(), Mode::Live, Some("test-token".into()), 3),
        &mut a,
    )
    .await;
    assert_eq!(r.cost_usd, 0.00085);
    assert_eq!(r.call_id.as_deref(), Some("call-1"));
    assert_eq!(
        serde_json::to_value(a.claim("company", 12345)).expect("rows"),
        json!([{"provider":"AnyAPI","what":"related searches","outcome":"answered","usd":0.00085,"rows":2}])
    );
    assert!(a.claim("company", 12345).is_empty());
    assert_eq!(r.into_result(|b| Some(b.clone()))["kind"], "hit");
}
#[tokio::test]
async fn fallback_to_second_provider() {
    let s = MockServer::start().await;
    Mock::given(method("POST")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"output":{"rows":[1,2]},"_treg":{"tried":[{"provider":"serpstat","outcome":"error","status":503,"charged_micro":0},{"provider":"anyapi","outcome":"hit","charged_micro":850}]}}))).expect(1).mount(&s).await;
    let mut a = Attempts::default();
    call(
        &client(&s.uri(), Mode::Live, Some("test-token".into()), 3),
        &mut a,
    )
    .await;
    assert_eq!(
        serde_json::to_value(a.all()).expect("rows"),
        json!([{"provider":"Serpstat","what":"related searches","outcome":"refused","usd":0.0},{"provider":"AnyAPI","what":"related searches","outcome":"answered","usd":0.00085,"rows":2}])
    );
    assert_eq!(
        backup_line(&steps(&a.all())).as_deref(),
        Some("Serpstat was out of capacity; AnyAPI answered")
    );
}
#[tokio::test]
async fn all_providers_fail() {
    let s = MockServer::start().await;
    Mock::given(method("POST")).respond_with(ResponseTemplate::new(503).set_body_json(json!({"_treg":{"tried":[{"endpoint_id":"serpstat.search","status":503},{"provider":"anyapi","status":400}]}}))).expect(3).mount(&s).await;
    let mut a = Attempts::default();
    let r = call(
        &client(&s.uri(), Mode::Live, Some("test-token".into()), 3),
        &mut a,
    )
    .await;
    assert_eq!(a.all()[0].outcome, Outcome::Refused);
    assert_eq!(a.all()[1].outcome, Outcome::Error);
    assert_eq!(a.all().len(), 6);
    assert_eq!(r.into_result(|_| None)["message"], "Provider error 503");
}
#[tokio::test]
async fn retry_503_then_success() {
    let s = MockServer::start().await;
    // wiremock answers with the first mounted match: the one-off 503 goes first.
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[1]})))
        .expect(1)
        .mount(&s)
        .await;
    let mut a = Attempts::default();
    assert_eq!(
        call(
            &client(&s.uri(), Mode::Live, Some("test-token".into()), 3),
            &mut a
        )
        .await
        .status,
        200
    );
}
#[tokio::test]
async fn no_retry_400() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error":"bad"})))
        .expect(1)
        .mount(&s)
        .await;
    let mut a = Attempts::default();
    let r = call(
        &client(&s.uri(), Mode::Live, Some("test-token".into()), 3),
        &mut a,
    )
    .await;
    assert_eq!(a.all()[0].outcome, Outcome::Error);
    assert_eq!(r.into_result(|_| None)["message"], "Bad request 400");
}
#[tokio::test]
async fn missing_token_is_explicit_and_no_request() {
    let s = MockServer::start().await;
    let p = client(&s.uri(), Mode::Live, None, 3);
    let err = p
        .call(
            "anyapi.test",
            &json!({}),
            &opts(),
            &mut Attempts::default(),
            0,
        )
        .await
        .expect_err("missing token");
    assert_eq!(err.to_string(), gtm_providers::NEED_DATA_KEY);
    assert!(s.received_requests().await.expect("requests").is_empty());
}
// A child process supplies HOME safely without mutating this test process's environment.
#[test]
fn mock_ignores_fake_home_token() {
    let home = std::env::temp_dir().join(format!("gtm-providers-home-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".treg")).expect("home");
    std::fs::write(
        home.join(".treg/config.json"),
        r#"{"token":"fake-must-never-be-used"}"#,
    )
    .expect("fake config");
    let status = Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", "mock_child", "--nocapture"])
        .env_clear()
        .env("HOME", &home)
        .env("PROVIDER_MODE", "mock")
        .env("GTM_MOCK_CHILD", "1")
        .status()
        .expect("child");
    std::fs::remove_dir_all(home).expect("cleanup");
    assert!(status.success());
}
#[tokio::test]
async fn mock_child() {
    if std::env::var("GTM_MOCK_CHILD").is_err() {
        return;
    }
    let s = MockServer::start().await;
    assert!(std::env::var("TREG_TOKEN").is_err());
    let p = client(
        &s.uri(),
        Mode::from_provider_mode(std::env::var("PROVIDER_MODE").ok().as_deref()),
        None,
        3,
    )
    .with_mock(
        "test",
        Response {
            status: 200,
            body: json!({"data":[1]}),
            cost_usd: 0.,
            call_id: None,
            treg_error: false,
            pending: false,
            served_by: None,
            metered: false,
        },
    );
    let mut a = Attempts::default();
    assert_eq!(
        p.call("test", &json!({}), &opts(), &mut a, 0)
            .await
            .expect("mock")
            .status,
        200
    );
    assert!(
        p.call("unconfigured", &json!({}), &opts(), &mut a, 0)
            .await
            .is_err()
    );
    assert!(p.catalog("ws_1", "test").await.expect("catalog").is_none());
    assert!(p.balance_usd().await.is_none());
    assert!(
        p.apollo_company_search(&s.uri(), "", &json!({}))
            .await
            .is_err()
    );
    assert!(
        p.apollo_decision_maker(&s.uri(), "", &json!({}))
            .await
            .is_err()
    );
    assert!(s.received_requests().await.expect("requests").is_empty());
}
#[tokio::test]
async fn apollo_adapters() {
    let s = MockServer::start().await;
    Mock::given(path("/mixed_companies/search"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"organizations":[{"name":"Acme","website_url":"https://www.acme.test/path"}]}),
        ))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(path("/mixed_people/search"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({"people":[{"first_name":"A","last_name":"B","title":"CEO"}]}),
            ),
        )
        .expect(1)
        .mount(&s)
        .await;
    let p = client(&s.uri(), Mode::Live, None, 3);
    let r = p
        .apollo_company_search(&s.uri(), "test-key", &json!({}))
        .await
        .expect("company");
    assert_eq!(
        r["data"],
        json!([{"company":"Acme","domain":"acme.test","employees":null,"country":null,"linkedin_url":null}])
    );
    let r = p
        .apollo_decision_maker(&s.uri(), "test-key", &json!({"domain":"acme.test"}))
        .await
        .expect("person");
    assert_eq!(
        r["data"],
        json!({"name":"A B","first_name":"A","title":"CEO"})
    );
}
#[test]
fn names_and_result_shapes() {
    assert_eq!(names::provider_name(Some("treg.people.email.find")), None);
    assert_eq!(
        names::provider_name(Some("mock-email-a")).as_deref(),
        Some("Blitz")
    );
    assert_eq!(
        names::provider_name(Some("new_vendor.endpoint")).as_deref(),
        Some("New Vendor")
    );
    for (status, pending, treg_error, message) in [
        (202, true, false, "Pending async result, retry"),
        (402, false, false, "Over the per-row cost ceiling"),
        (400, false, false, "Bad request 400"),
        (429, false, false, "Provider error 429"),
        (403, false, true, "Treg refused: denied"),
    ] {
        let r = Response {
            status,
            body: json!({"error":"denied"}),
            cost_usd: 0.,
            call_id: None,
            treg_error,
            pending,
            served_by: None,
            metered: false,
        };
        assert_eq!(r.into_result(|_| Some(Value::Null))["message"], message);
    }
}

#[tokio::test]
async fn mock_fixture_and_claims_without_transport() {
    let p = client("not-an-http-url", Mode::Mock, None, 3).with_mock("demo", Response {
        status: 200, body: json!({"output":{"count":7},"_treg":{"tried":[{"provider":"spyfu","outcome":"hit","charged_micro":1200}]}}),
        cost_usd: 0.0012, call_id: None, treg_error: false, pending: false, served_by: None,metered: false,
    });
    let mut a = Attempts::default();
    let r = p
        .call("demo", &json!({}), &opts(), &mut a, 5000)
        .await
        .expect("mock fixture before URL parsing or token check");
    assert_eq!(
        r.into_result(|b| Some(b.clone()))["data"],
        json!({"count":7})
    );
    assert!(a.claim("other-company", 5000).is_empty());
    assert!(a.claim("company", 6001).is_empty());
    assert_eq!(
        a.claim("company", 6000),
        vec![Attempt {
            provider: "SpyFu".into(),
            what: "data".into(),
            outcome: Outcome::Answered,
            usd: 0.0012,
            rows: Some(7.),
            reason: None
        }]
    );
    assert!(a.claim("company", 5000).is_empty());
    assert_eq!(a.all().len(), 1);
    assert!(
        p.call("missing", &json!({}), &opts(), &mut a, 0)
            .await
            .expect_err("missing fixture")
            .to_string()
            .contains("No mock response configured")
    );
}

#[test]
fn folded_steps_keep_first_reason_and_round_costs() {
    let a = Attempt {
        provider: "Hunter".into(),
        what: "email find".into(),
        outcome: Outcome::Answered,
        usd: 0.0000006,
        rows: Some(2.),
        reason: None,
    };
    let out = steps(&[a.clone(), a]);
    assert_eq!(out[0].calls, 2);
    assert_eq!(out[0].attempt.usd, 0.000002);
    assert_eq!(out[0].attempt.rows, Some(4.));
    assert!(backup_line(&out).is_none());
    assert_eq!(what_of("Custom.Google.fetch_items"), "fetch items");
    assert_eq!(
        names::chain_text(&[names::ChainStep {
            provider: None,
            result: "valid".into(),
            verify: true
        }]),
        "Tried Verifier (valid)"
    );
}
#[tokio::test]
async fn no_company_never_borrows_a_saved_key() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/catalog/endpoints/test"))
        .and(header("X-Treg-Token", "tk_only_one"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id":"test"})))
        .mount(&s)
        .await;
    set_saved_key("co-only", Some("tk_only_one".into()));
    let p = client(&s.uri(), Mode::Live, None, 1);
    assert!(!p.data_connected_for(""));
    assert!(p.data_connected_for("co-only"));
    let err = p
        .call(
            "treg.companies.search",
            &json!({}),
            &CallOptions::new("", "k"),
            &mut Attempts::default(),
            0,
        )
        .await
        .expect_err("no company, no key");
    assert_eq!(err.to_string(), NEED_DATA_KEY);
    // The free catalog read without a company may still use the one saved key.
    assert_eq!(
        p.catalog("", "test").await.expect("catalog"),
        Some(json!({"id":"test"}))
    );
    set_saved_key("co-only", None);
}
