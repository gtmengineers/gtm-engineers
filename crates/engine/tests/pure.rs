use gtm_engine::{RowValues, registry as r, template as t};
use serde_json::{Value, json};
fn values() -> RowValues {
    json!({"name":"  Jane Doe ","size":42,"fit":{"verdict":"keep","probability":0.8},"items":["a","b"],"empty":null}).as_object().expect("map").clone()
}
#[test]
fn reference_types_and_dependencies() {
    let v = values();
    assert_eq!(t::render(&json!("{{size}}"), &v), 42);
    assert_eq!(t::render(&json!("{{items}}"), &v), json!(["a", "b"]));
    assert_eq!(
        t::render(&json!("Hello {{fit.verdict}} {{missing}}"), &v),
        "Hello keep "
    );
    assert_eq!(
        t::render(&json!({"a":["{{fit.probability}}"]}), &v),
        json!({"a":[0.8]})
    );
    assert_eq!(
        t::step_refs(
            "code",
            &json!({"code":"return row.name + row['size'];","secret":"{{secret.KEY}}","mapping":"{{_source.id}}"}),
            Some("!!{{fit.verdict}}")
        ),
        vec!["fit", "name", "size"]
    );
    assert_eq!(
        t::readable(Some("{{fit.verdict}} === 'keep' && !!{{hiring.title}}")),
        "fit is keep and has hiring title"
    );
}
#[test]
fn formula_conditions_helpers_and_bounds() {
    let v = values();
    for (expr, expected) in [
        ("firstName({{name}})", json!("Jane")),
        ("lower(trim({{name}}))", json!("jane doe")),
        ("between({{size}}, 10, 50)", json!(true)),
        ("{{fit.verdict}} === 'keep' && !!{{size}}", json!(true)),
        ("coalesce({{empty}}, 'fallback')", json!("fallback")),
        ("2 + 3 * 4", json!(14.)),
    ] {
        assert_eq!(t::eval_formula(expr, &v).expect(expr), expected, "{expr}");
    }
    assert!(!t::truthy(Some("bad syntax"), &v));
    assert!(t::truthy(None, &v));
    assert!(t::eval_formula(&"(".repeat(70000), &v).is_err());
}
#[test]
fn cache_normalisation_and_accounting() {
    assert_eq!(
        gtm_engine::cache::cache_key("op", &json!({"b":" JANE ","a":["VALUE",2]})),
        gtm_engine::cache::cache_key("op", &json!({"a":["value",2],"b":"jane"}))
    );
    assert_ne!(
        gtm_engine::cache::cache_key("op", &json!({})),
        gtm_engine::cache::cache_key("other", &json!({}))
    );
    // A page, a narrower search, another number or another country is a question of its own: never the kept answer of
    // the first.
    let ask = json!({"keywords":["clm"],"countries":["US"],"employees_min":50,"employees_max":200,"limit":100});
    let with = |k: &str, v: serde_json::Value| {
        let mut a = ask.clone();
        a[k] = v;
        gtm_engine::cache::cache_key("company.search", &a)
    };
    let keys = std::collections::HashSet::from([
        with("limit", json!(100)),
        with("offset", json!(100)),
        with("offset", json!(200)),
        with("limit", json!(50)),
        with("employees_max", json!(100)),
        with("countries", json!(["DE"])),
        with("keywords", json!(["clm", "legal"])),
    ]);
    assert_eq!(keys.len(), 7);
    let find = |i: serde_json::Value| gtm_engine::cache::cache_key("companies.find", &i);
    assert_ne!(
        find(json!({"q":"dentists in Texas","limit":100})),
        find(json!({"q":"dentists in Texas, 11 to 50 people","limit":100}))
    );
    assert_ne!(
        find(json!({"q":"dentists in Texas","limit":100})),
        find(json!({"q":"dentists in Texas","limit":100,"offset":100}))
    );
    let c = gtm_engine::ledger::Credits::default();
    assert_eq!(c.credits_for_usd(0.000495), 0.0495);
    assert_eq!(c.to_usd(100.), 1.);
    assert_eq!(c.to_credits(0.01234), 1.23);
    assert!(gtm_engine::ledger::Credits::new(0.).is_err());
}
#[test]
fn node_mock_golden_answers() {
    let vectors: Vec<Value> =
        serde_json::from_str(include_str!("mock-goldens.json")).expect("goldens");
    let now = "2026-12-18T00:00:00Z".parse().expect("date");
    for v in vectors {
        let op = r::get_operation(v["op"].as_str().expect("op")).expect("operation");
        let actual = serde_json::to_value(r::mock_operation(&op, &v["input"], now).expect("mock"))
            .expect("json");
        assert_eq!(
            numbers(actual),
            numbers(v["expected"].clone()),
            "{} input={}",
            op.id,
            v["input"]
        );
    }
}
#[test]
fn api_mock_guards_and_projection() {
    assert_eq!(
        gtm_engine::api_step::call_api(&json!({"url":"http://example.com"}), &values(), None)
            .expect("guard")["error"],
        "The URL must be a valid https:// address"
    );
    assert_eq!(
        gtm_engine::api_step::call_api(&json!({"url":"https://127.0.0.1"}), &values(), None)
            .expect("guard")["error"],
        "Private and local addresses aren't allowed"
    );
    assert_eq!(
        gtm_engine::api_step::call_api(
            &json!({"url":"https://example.com","pick":{"count":"result.n"}}),
            &values(),
            Some(&json!({"result":{"n":3}}))
        )
        .expect("mock"),
        json!({"data":{"count":3},"display":"3"})
    );
}
#[test]
fn exact_validation_errors_and_job_contract() {
    assert_eq!(
        r::get_operation("missing")
            .expect_err("unknown")
            .to_string(),
        "Unknown operation: missing"
    );
    assert_eq!(
        r::get_operation("hiring.signals")
            .expect("op")
            .validate(&json!({}))
            .expect_err("missing"),
        "Missing or bad input: domain"
    );
    assert_eq!(
        gtm_engine::tables::validate_column_config(
            "judge",
            &json!({"question":"q","accept_above":0.3,"reject_below":0.4})
        )
        .expect_err("thresholds")
        .to_string(),
        "judge needs accept_above > reject_below"
    );
    let id = uuid::Uuid::nil();
    let j = gtm_engine::CellJob {
        run_id: id,
        row_id: id,
        column_id: id,
    }
    .job();
    assert_eq!(j.task, "run_cell");
    assert_eq!(j.max_attempts, Some(5));
    assert_eq!(j.key, Some(format!("cell:{id}:{id}:{id}")));
    assert_eq!(j.payload, json!({"runId":id,"rowId":id,"columnId":id}));
}

fn numbers(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().expect("number")),
        Value::Array(a) => Value::Array(a.into_iter().map(numbers).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, numbers(v))).collect()),
        v => v,
    }
}

/// A whole `{{ref}}` to something the row doesn't have is JavaScript's undefined: left out of an object (so an optional
/// input stays optional, as Node's input check sees it), null in a list; a real null is kept.
#[test]
fn missing_references_leave_the_key_out() {
    let v = values();
    let input = t::render(
        &json!({"full_name":"{{name}}","linkedin_url":"{{contact.linkedin}}","e":"{{empty}}","l":["{{nope}}"]}),
        &v,
    );
    assert_eq!(
        input,
        json!({"full_name":"  Jane Doe ","e":null,"l":[null]})
    );
    let find = r::get_operation("email.find").expect("email.find");
    let mut with_domain = input.clone();
    with_domain["domain"] = json!("acme.com");
    assert!(
        find.validate(&with_domain).is_ok(),
        "no LinkedIn link is fine with a domain"
    );
    assert_eq!(t::render(&json!("{{nope}}"), &v), Value::Null);
}

#[test]
fn a_cached_search_is_for_the_same_countries() {
    use gtm_engine::cache::cache_key;
    use sha2::{Digest, Sha256};
    let k = |c: serde_json::Value| {
        cache_key(
            "company.search",
            &json!({ "keywords": ["x"], "countries": c }),
        )
    };
    assert_ne!(k(json!(["Nigeria"])), k(json!(["Germany"])));
    assert_ne!(k(json!(["Narnia"])), k(json!(["Worldwide"])));
    // An answer kept by the older key, from when an unread country was left out, isn't found any more.
    let old = hex::encode(Sha256::digest(
        r#"companies.hiring|{"country":"nigeria","role":"controller"}"#.as_bytes(),
    ));
    assert_ne!(
        cache_key(
            "companies.hiring",
            &json!({ "role": "Controller", "country": "Nigeria" })
        ),
        old
    );
}
#[test]
fn people_are_priced_by_the_number_asked_for() {
    let op = gtm_engine::registry::get_operation("people.at_company").expect("op");
    assert!(
        op.validate(&json!({ "domain": "a.com", "limit": 40 }))
            .is_ok()
    );
    assert!((op.usd_for(&json!({ "limit": 40, "titles": ["CFO"] })) - 0.2).abs() < 1e-9);
    assert!((op.usd_for(&json!({ "titles": ["a", "b", "c", "d"] })) - 0.02).abs() < 1e-9);
    let per_row = gtm_engine::credits::step_usd_per_row(
        "enrichment",
        &json!({ "op": "people.at_company", "input": { "limit": 40 } }),
    );
    assert!((per_row.expect("price") - 0.2).abs() < 1e-9);
}
