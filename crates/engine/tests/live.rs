use chrono::Utc;
use gtm_engine::{data::CallOptions, live, registry};
use gtm_providers::{HttpPolicy, Mode, Providers, Response};
use serde_json::{Value, json};
use uuid::Uuid;
fn providers() -> Providers {
    Providers::new(
        Mode::Mock,
        "invalid://no-network",
        None,
        HttpPolicy::default(),
    )
    .expect("mock client")
}
fn response(body: Value, status: u16, cost: f64) -> Response {
    Response {
        body,
        status,
        cost_usd: cost,
        call_id: Some("fixture-call".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
async fn run(p: &Providers, id: &str, input: Value) -> gtm_engine::OpResult {
    let op = registry::get_operation(id).expect("operation");
    let clean = op.validate(&input).expect("valid input");
    let mut ctx = CallOptions::new(Uuid::nil());
    ctx.max_cost_usd = Some(0.05);
    live::operation(p, &op, &clean, &ctx, "cache-key", Utc::now())
        .await
        .expect("live function")
}
#[tokio::test]
async fn company_search_normalizes_and_filters_by_size_and_country() {
    let p = providers().with_mock(
        "companyenrich.companies.search",
        response(
            json!({"_treg":{"served_by":"fixture"},"output":{"totalItems":40,"items":[
                {"name":"Acme","website_url":"https://WWW.ACME.EXAMPLE/about","employees":"51-200","industries":["Software"],"description":"Contract software","location":{"city":{"name":"Austin"},"state":{"name":"Texas"},"country":{"name":"United States"}},"linkedin_url":"https://linkedin.com/company/acme"},
                {"name":"Too big","domain":"big.example","employees":"over-10K","country":"United States"},
                {"name":"Elsewhere","domain":"else.example","employees":"51-200","country":"Italy"},
                {"name":"No website"}]}}),
            200,
            0.012,
        ),
    );
    let r = run(
        &p,
        "company.search",
        json!({"keywords":["software"],"countries":["United States"],"employees_min":50,"employees_max":200}),
    )
    .await;
    assert_eq!(r.kind, "hit");
    assert_eq!(r.cost_usd, 0.012);
    assert_eq!(r.treg_call_id.as_deref(), Some("fixture-call"));
    assert_eq!(r.provider.as_deref(), Some("fixture"));
    assert_eq!(
        r.data,
        Some(
            json!([{"company":"Acme","domain":"acme.example","employees":51,"industry":"Software","country":"United States",
            "employee_range":"51-200","description":"Contract software","location":"Austin, Texas, United States","linkedin_url":"https://linkedin.com/company/acme"}])
        )
    );
    assert_eq!(
        live::size_buckets(Some(50.), Some(200.)),
        ["11-50", "51-200"]
    );
    assert_eq!(live::size_buckets(None, None), Vec::<&str>::new());
    assert_eq!(
        live::country_of("Austin, TX, US").as_deref(),
        Some("United States")
    );
    assert_eq!(
        live::country_of("Berlin  Germany").as_deref(),
        Some("Germany")
    );
    assert_eq!(live::iso_of("uk").as_deref(), Some("GB"));
    assert_eq!(
        live::roles_of(&json!("CFO, VP Finance or Controller")),
        Some(vec!["CFO".into(), "VP Finance".into(), "Controller".into()])
    );
    assert_eq!(
        live::company(&json!({"domain":"x.io","employees":"over-10K"}))["employees"],
        10001
    );
}
#[tokio::test]
async fn hiring_companies_one_row_each_newest_first() {
    let p = providers().with_mock(
        "treg.companies.jobs.search",
        response(
            json!({"output":{"jobs":[
                {"company_name":"Rea &amp; Associates","company_link":"https://rea.example","job_title":"Controller","date_posted":"2026-12-01T00:00:00Z","application_link":"https://jobs.example/1"},
                {"company_name":"Rea &amp; Associates","company_link":"https://rea.example","job_title":"Senior Controller","date_posted":"2026-12-10"},
                {"company_name":"Via Indeed","company_link":"https://indeed.com/x","date_posted":"2026-12-05"},
                {"company_name":""}]}}),
            200,
            0.03,
        ),
    );
    let r = run(
        &p,
        "companies.hiring",
        json!({"role":"Controller","country":"United States"}),
    )
    .await;
    assert_eq!(r.kind, "hit");
    assert_eq!(
        r.data,
        Some(json!([
            {"company":"Rea & Associates","domain":"rea.example","hiring_for":"Senior Controller","posted":"2026-12-10","job_url":null,"job_location":null},
            {"company":"Via Indeed","domain":"","hiring_for":"Controller","posted":"2026-12-05","job_url":null,"job_location":null}
        ]))
    );
}
#[tokio::test]
async fn decision_maker_at_this_company_in_the_country() {
    let p = providers().with_mock(
        "treg.people.search",
        response(
            json!({"people":[
                {"name":"Gio Rossi","title":"VP Sales","location":"Milan, Italy","company_domain":"acme.example"},
                {"name":"Other Co","title":"VP Sales","location":"Austin, United States","company_domain":"other.example"},
                {"first_name":"Jane","last_name":"Doe","title":"VP Sales","location":"Austin, United States","company_domain":"acme.example","linkedin_url":"https://linkedin.com/in/jane"}]}),
            200,
            0.0185,
        ),
    );
    let r = run(
        &p,
        "decision_maker",
        json!({"domain":"acme.example","titles":"VP Sales, CRO","country":"United States"}),
    )
    .await;
    assert_eq!(r.kind, "hit");
    assert_eq!(r.cost_usd, 0.0185);
    assert_eq!(
        r.data,
        Some(
            json!({"name":"Jane Doe","first_name":"Jane","title":"VP Sales","linkedin":"https://linkedin.com/in/jane","location":"Austin, United States"})
        )
    );
}
#[tokio::test]
async fn email_find_and_verify() {
    let p = providers()
        .with_mock(
            "treg.people.email.find",
            response(json!({"email":"jane@acme.example"}), 200, 0.02),
        )
        .with_mock(
            "millionverifier.people.email.verify",
            response(
                json!({"email":"jane@acme.example","result":"ok","role":false,"free":true}),
                200,
                0.005,
            ),
        )
        .with_mock(
            "treg.people.email.verify",
            response(json!({"status":"risky-catch-all","score":74}), 200, 0.001),
        );
    let r=run(&p,"email.find",json!({"full_name":"Jane Doe","domain":"acme.example","linkedin_url":"https://wrong.example/in/jane"})).await;
    assert_eq!(r.data, Some(json!({"email":"jane@acme.example"})));
    let r = run(&p, "email.verify", json!({"email":"jane@acme.example"})).await;
    assert_eq!(
        r.data,
        Some(json!({"email":"jane@acme.example","status":"valid","role":false,"free":true}))
    );
    let r = run(
        &p,
        "email.verify.via",
        json!({"email":"jane@acme.example","provider":"filtrat"}),
    )
    .await;
    assert_eq!(r.provider.as_deref(), Some("filtrat"));
    assert_eq!(r.data.expect("data")["status"], "catch_all");
}
#[tokio::test]
async fn live_waterfall_recovers_after_first_provider_fails() {
    // The first provider has its own endpoint. The second uses a routed identity lookup.
    let p=providers().with_mock("icypeas.people.profile.url",response(json!({"error":"temporarily unavailable"}),503,0.002)).with_mock("treg.people.identity.resolve",response(json!({"linkedin_url":"https://www.linkedin.com/in/jane-doe/","full_name":"Jane Doe"}),200,0.0198));
    let mut cost = 0.;
    let mut tried = vec![];
    let mut found = None;
    for provider in ["icypeas-url", "findymail"] {
        let r=run(&p,"wf.find",json!({"type":"linkedin","provider":provider,"full_name":"Jane Doe","domain":"acme.example","email":"jane@acme.example"})).await;
        cost += r.cost_usd;
        tried.push((r.kind.clone(), r.retryable));
        if r.kind == "hit" {
            found = r.data;
            break;
        }
    }
    assert_eq!(
        tried,
        vec![("error".into(), Some(true)), ("hit".into(), None)]
    );
    assert!((cost - 0.0218).abs() < 1e-10);
    assert_eq!(
        found.expect("fallback hit")["linkedin_url"],
        "https://www.linkedin.com/in/jane-doe/"
    );
}
#[tokio::test]
async fn error_and_miss_semantics() {
    for (status, pending, refused, kind, retry) in [
        (402, false, false, "error", Some(false)),
        (429, false, false, "error", Some(true)),
        (202, true, false, "error", Some(true)),
        (200, false, true, "error", Some(false)),
        (200, false, false, "miss", None),
    ] {
        let mut fixture = response(json!({}), status, 0.003);
        fixture.pending = pending;
        fixture.treg_error = refused;
        let p = providers().with_mock("treg.people.email.find", fixture);
        let r = run(
            &p,
            "email.find",
            json!({"full_name":"Jane Doe","domain":"acme.example"}),
        )
        .await;
        assert_eq!(r.kind, kind);
        assert_eq!(r.retryable, retry);
        assert_eq!(r.cost_usd, 0.003);
    }
}
#[tokio::test]
async fn no_configured_response_never_falls_back_to_mock_data() {
    let r = run(
        &providers(),
        "email.find",
        json!({"full_name":"Jane Doe","domain":"acme.example"}),
    )
    .await;
    assert_eq!(r.kind, "error");
    assert!(r.data.is_none());
}

#[tokio::test]
async fn judge_and_research_report_on_live_data() {
    let p = providers()
        .with_mock(
            "openrouter.ai-judge.decide",
            response(json!({ "model": "typesafe/jev-1.13", "answers": { "fit": { "noul": 0.82, "reason": "Matches the brief" } } }), 200, 0.002),
        )
        .with_mock(
            "exa.web.answer",
            response(json!({ "answer": "Here: {\"summary\":\" Acme sells billing. \",\"business\":{\"text\":\"Billing software\",\"source\":\"https://acme.com\"},\"motion\":\"\",\"signals\":[{\"text\":\"Hiring a contracts manager\",\"source\":\"https://acme.com/jobs\",\"hiring\":true},{\"text\":\"Raised a Series A\"}],\"gaps\":{\"text\":\"No contract owner\"},\"checks\":[{\"q\":\"Uses Salesforce?\",\"answer\":\"Yes\",\"source\":\"https://acme.com\"}]}", "citations": [{ "url": "https://acme.com" }] }), 200, 0.01),
        );
    let ctx = vec![
        ("company".to_owned(), json!("Acme")),
        ("employees".to_owned(), json!(120)),
    ];
    let j = gtm_engine::managed::judge(Some(&p), "Is Acme a fit?", &ctx, 0.6, 0.3, "ws")
        .await
        .expect("judge");
    assert_eq!(
        (j.probability, j.verdict.as_str(), j.cost_usd),
        (0.82, "keep", 0.002)
    );
    let (r, usd) = gtm_engine::managed::research_report(
        Some(&p),
        "Acme",
        "acme.com",
        &json!({ "length": "full", "checks": ["Uses Salesforce?"] }),
        "ws",
        Utc::now(),
    )
    .await
    .expect("report");
    assert_eq!(usd, 0.01);
    assert_eq!(r["summary"], "Acme sells billing.");
    assert_eq!(r["motion"], json!({ "text": "Not found" }));
    assert_eq!(
        r["signals"][0],
        json!({ "text": "Hiring a contracts manager", "source": "https://acme.com/jobs", "hiring": true })
    );
    assert_eq!(r["signals"][1], json!({ "text": "Raised a Series A" }));
    assert_eq!(
        r["checks"],
        json!([{ "q": "Uses Salesforce?", "answer": "yes", "source": "https://acme.com" }])
    );
    assert_eq!(
        r["citations"],
        json!([{ "title": "https://acme.com", "url": "https://acme.com" }])
    );
    // A refused call is an error, never the stand-in.
    let bad = providers().with_mock(
        "exa.web.answer",
        response(json!({ "error": "busy" }), 503, 0.0),
    );
    let e = gtm_engine::managed::research_report(
        Some(&bad),
        "Acme",
        "acme.com",
        &json!({}),
        "ws",
        Utc::now(),
    )
    .await
    .expect_err("refused");
    assert_eq!(e.message, "Research failed (503)");
    // No gateway (mock data): the deterministic stand-in.
    let (m, _) = gtm_engine::managed::research_report(
        None,
        "Acme",
        "acme.com",
        &json!({}),
        "ws",
        Utc::now(),
    )
    .await
    .expect("mock");
    assert!(
        m["business"]["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("Acme sells"))
    );
}

#[tokio::test]
async fn every_country_is_searched_and_an_unknown_place_asks_first() {
    let p = providers()
        .with_mock(
            "companyenrich.companies.search",
            response(
                json!({"output":{"items":[
                    {"name":"Lagos Soft","domain":"lagos.example","employees":"51-200","country":"Nigeria"},
                    {"name":"Elsewhere","domain":"else.example","employees":"51-200","country":"Italy"}]}}),
                200,
                0.012,
            ),
        )
        .with_mock(
            "treg.people.search",
            response(
                json!({"people":[
                    {"name":"Gio Rossi","title":"VP Sales","location":"Milan, Italy","company_domain":"acme.example"},
                    {"name":"Anna Weber","title":"VP Sales","location":"Berlin, Germany","company_domain":"acme.example"}]}),
                200,
                0.0185,
            ),
        )
        .with_mock(
            "treg.companies.jobs.search",
            response(json!({"output":{"jobs":[]}}), 200, 0.03),
        );
    let r = run(
        &p,
        "company.search",
        json!({"keywords":["software"],"countries":["Nigeria"]}),
    )
    .await;
    let d = r.data.expect("rows");
    assert_eq!(d.as_array().map(Vec::len), Some(1), "{d}");
    assert_eq!(d[0]["domain"], "lagos.example");
    for c in ["Germany", "DE"] {
        let r = run(
            &p,
            "decision_maker",
            json!({"domain":"acme.example","titles":"VP Sales","country":c}),
        )
        .await;
        assert_eq!(r.data.expect("person")["name"], "Anna Weber", "{c}");
    }
    // A place that isn't a country: asked, nothing searched, nothing paid.
    for (op, input) in [
        (
            "company.search",
            json!({"keywords":["software"],"countries":["Germany","Narnia"]}),
        ),
        (
            "decision_maker",
            json!({"domain":"acme.example","titles":"VP Sales","country":"Narnia"}),
        ),
        (
            "companies.hiring",
            json!({"role":"Controller","country":"Narnia"}),
        ),
    ] {
        let r = run(&p, op, input).await;
        assert_eq!((r.kind.as_str(), r.cost_usd), ("error", 0.), "{op}");
        assert!(
            r.message.as_deref().is_some_and(|m| m.contains("Narnia")),
            "{op}"
        );
    }
    assert_eq!(live::place_iso("Worldwide"), Ok(None));
    // A region: every country in it for a company search, a question where only one country can be searched.
    assert_eq!(live::place_isos("European Union").map(|c| c.len()), Ok(27));
    assert!(live::place_iso("EU").is_err_and(|m| m.contains("Which country?")));
    assert_eq!(live::place_iso("Lagos, Nigeria"), Ok(Some("NG".into())));
}
