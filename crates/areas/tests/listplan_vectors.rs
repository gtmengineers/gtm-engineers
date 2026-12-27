//! Plan a list (Node `pipeline/outbound/listplan.ts` + `liststeps.ts`): the pure parts and the look-up flows (search
//! results → picked pages, every kind of source read) against vectors made by Node (`vectors/gen-listplan.mts`), with the
//! same canned look-up answers on both sides.
use gtm_areas::outbound::{listplan as LP, liststeps as LS, registries as RG};
use serde_json::{Value, json};
use std::collections::HashSet;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/listplan.json")).expect("vectors")
}
fn cases<'a>(v: &'a Value, k: &str) -> &'a Vec<Value> {
    let c = v[k].as_array().expect(k);
    assert!(!c.is_empty(), "{k}");
    c
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|x| x.as_str().expect("str").to_string())
        .collect()
}

#[test]
fn breakdown_matches_node() {
    let v = vectors();
    for (i, c) in cases(&v, "breakdownMock").iter().enumerate() {
        let offer = c["offer"].as_str().expect("offer");
        let got = LP::normalize_breakdown(&LP::mock_breakdown(offer, &c["icp"]), offer);
        let mut want = c["out"].clone();
        if c["icp"]["countries"].is_null() {
            // Left open now, not the United States.
            want["locations"] = json!([]);
        }
        assert_eq!(got, want, "mock breakdown {i}");
    }
    for (i, c) in cases(&v, "breakdownRaw").iter().enumerate() {
        let offer = c["offer"].as_str().expect("offer");
        assert_eq!(
            LP::normalize_breakdown(&c["raw"], offer),
            c["out"],
            "raw breakdown {i}"
        );
    }
}

#[test]
fn market_and_registries_match_node() {
    let v = vectors();
    for c in cases(&v, "market") {
        assert_eq!(
            LP::market_for(c["about"].as_f64().expect("n")),
            c["out"],
            "{c}"
        );
    }
    for (i, c) in cases(&v, "registries").iter().enumerate() {
        assert_eq!(
            json!(RG::registries_for(&c["b"], "")),
            c["out"],
            "registries {i}"
        );
    }
    for c in cases(&v, "notCompany") {
        assert_eq!(
            RG::not_a_company(c["key"].as_str(), c["name"].as_str().expect("name")),
            c["out"].as_bool().expect("bool"),
            "{c}"
        );
    }
}

#[tokio::test]
async fn find_sources_matches_node() {
    let v = vectors();
    for (i, c) in cases(&v, "findSources").iter().enumerate() {
        let look = LP::Canned::new(&c["canned"]);
        let got = LP::find_sources_raw(&look, true, &c["b"], &c["market"])
            .await
            .expect("sources");
        assert_eq!(json!(got), c["out"], "sources {i}");
        assert_eq!(
            json!(*look.calls.lock().expect("calls")),
            c["calls"],
            "calls {i}"
        );
    }
}

#[tokio::test]
async fn gather_matches_node() {
    let v = vectors();
    for (i, c) in cases(&v, "gathers").iter().enumerate() {
        let look = LP::Canned::new(&c["canned"]);
        let o = &c["o"];
        let g = LP::Gather {
            pages: o["pages"].clone(),
            limit: o["limit"].clone(),
            offset: o["offset"].clone(),
            extra: o.get("extra").cloned(),
        };
        let mut s = c["s"].clone();
        let (rows, usd) = LP::gather_from(&look, &c["b"], &mut s, &g)
            .await
            .expect("gather");
        let out = &c["out"];
        assert_eq!(json!(rows), out["rows"], "rows {i}");
        assert!(
            (usd - out["usd"].as_f64().expect("usd")).abs() < 1e-12,
            "usd {i}"
        );
        assert_eq!(s, out["s"], "source {i}");
        assert_eq!(
            json!(*look.calls.lock().expect("calls")),
            out["calls"],
            "calls {i}"
        );
    }
}

#[test]
fn steps_helpers_match_node() {
    let v = vectors();
    for c in cases(&v, "lines") {
        let max = c["max"].as_u64().expect("max") as usize;
        assert_eq!(json!(LS::lines(&c["xs"], max)), c["out"], "{c}");
    }
    for c in cases(&v, "sizes") {
        assert_eq!(
            json!(LS::sample_size(c["n"].as_i64().expect("n"))),
            c["out"]
        );
    }
    for (i, c) in cases(&v, "criteria").iter().enumerate() {
        assert_eq!(json!(LS::mock_criteria(&c["b"])), c["out"], "criteria {i}");
    }
    for c in cases(&v, "fitQ") {
        let company = strs(&c["cols"]).iter().any(|k| k == "company");
        assert_eq!(
            json!(LS::fit_question(&c["b"], &strs(&c["c"]), company)),
            c["out"]
        );
    }
    for (i, c) in cases(&v, "facts").iter().enumerate() {
        assert_eq!(json!(LS::mock_facts(&c["b"])), c["out"], "facts {i}");
    }
    for c in cases(&v, "specs") {
        let keys: HashSet<String> = strs(&c["keys"]).into_iter().collect();
        assert_eq!(LS::fact_spec(&c["f"], &keys), c["out"], "{c}");
    }
    for c in cases(&v, "paths") {
        let keys: HashSet<String> = strs(&c["keys"]).into_iter().collect();
        assert_eq!(
            json!(LS::path_expr(c["local"].as_bool().expect("b"), &keys)),
            c["out"]
        );
    }
    for c in cases(&v, "siteEmail") {
        let generic = c["generic"].as_bool().expect("b");
        assert_eq!(
            LS::site_email_config(c["site"].as_str().expect("s"), generic),
            c["out"]
        );
        assert!((LS::site_usd(generic) - c["usd"].as_f64().expect("usd")).abs() < 1e-12);
    }
    for c in cases(&v, "slugs") {
        assert_eq!(
            json!(LS::slug(c["s"].as_str().expect("s"))),
            c["out"],
            "{c}"
        );
    }
}

/// Past 100 a pull goes on through narrower searches, never reading more than the number priced.
#[tokio::test]
async fn a_pull_past_a_hundred_gets_the_number_asked_for() {
    let page = |from: usize, n: usize| {
        let rows: Vec<Value> = (from..from + n)
            .map(|i| json!({ "company": format!("Co {i}"), "domain": format!("co{i}.example") }))
            .collect();
        json!({ "kind": "hit", "costUsd": 0.01, "data": { "rows": rows, "count": 900 } })
    };
    let look = LP::Canned::new(
        &json!({ "companies.find": [page(0, 100), page(100, 100), page(200, 50), page(250, 100)] }),
    );
    let v = vectors();
    let c = &cases(&v, "gathers")[7];
    let g = LP::Gather {
        pages: Value::Null,
        limit: json!(250),
        offset: Value::Null,
        extra: None,
    };
    let mut s = c["s"].clone();
    let (rows, _) = LP::gather_from(&look, &c["b"], &mut s, &g)
        .await
        .expect("gather");
    assert_eq!(rows.len(), 250);
    let asked: Vec<Value> = look
        .calls
        .lock()
        .expect("calls")
        .iter()
        .map(|c| c["input"].clone())
        .collect();
    let limits: Vec<&Value> = asked.iter().map(|i| &i["limit"]).collect();
    assert_eq!(limits, [100, 100, 50], "never more than was priced");
    assert_ne!(asked[0]["q"], asked[2]["q"], "then a narrower search");
}
