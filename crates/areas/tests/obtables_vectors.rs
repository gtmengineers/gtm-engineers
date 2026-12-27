//! Outbound tables, columns and finding against Node's own output (`vectors/gen-obtables.mts` → `obtables.json`).

use gtm_areas::outbound::{columns, finding, search, tableio, tabletools, tsched, wf};
use serde_json::{Value, json};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/obtables.json")).expect("vectors")
}
fn each(key: &str) -> Vec<Value> {
    vectors()[key].as_array().cloned().unwrap_or_default()
}
fn check(key: &str, f: impl Fn(&Value) -> (Value, Value)) {
    let mut bad = vec![];
    let all = each(key);
    assert!(!all.is_empty(), "{key}: no vectors");
    for (i, v) in all.iter().enumerate() {
        let (got, want) = f(v);
        if got != want {
            bad.push(format!(
                "{key}[{i}] in {}\n  got  {got}\n  want {want}",
                serde_json::to_string(v)
                    .unwrap_or_default()
                    .chars()
                    .take(300)
                    .collect::<String>()
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ:\n{}",
        bad.len(),
        all.len(),
        bad.join("\n")
    );
}
fn opt(v: &Value) -> Value {
    v.clone()
}

#[test]
fn guess_mapping() {
    check("guess", |v| {
        let item = columns::item(v["item"].as_str().unwrap_or("")).expect("item");
        (
            columns::guess_mapping(item, v["options"].as_array().map_or(&[][..], |a| a)),
            opt(&v["out"]),
        )
    });
}

#[test]
fn build_spec() {
    let existing: Vec<String> = [
        "company",
        "domain",
        "full_name",
        "work_email",
        "linkedin",
        "email",
        "title",
        "fit",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let titles = vec!["CFO".to_string(), "VP Finance".to_string()];
    check("build", |v| {
        let agent = if v["agent"] == "abm" {
            "abm"
        } else {
            "outbound"
        };
        let got = match columns::build_spec(&v["b"], &existing, &titles, agent) {
            Ok(x) => json!({ "ok": x }),
            Err(e) => json!({ "error": e }),
        };
        (got, opt(&v["out"]))
    });
}

#[test]
fn waterfall_prefs() {
    check("np", |v| (wf::normalise(&v["in"]), opt(&v["out"])));
    check("ep", |v| (wf::explicit(&v["in"], None), opt(&v["out"])));
    let base = wf::normalise(&json!({ "mode": "custom", "verifier": "enrow" }));
    check("ep", |v| {
        (wf::explicit(&v["in"], Some(&base)), opt(&v["with_base"]))
    });
    check("nw", |v| {
        (
            wf::normalise_w(v["t"].as_str().unwrap_or(""), &v["in"], v["exact"] == true),
            opt(&v["out"]),
        )
    });
}

#[test]
fn search_words() {
    check("describe", |v| {
        (json!(search::describe(&v["in"])), opt(&v["out"]))
    });
    check("excluded", |v| {
        (json!(search::left_out(&v["f"], &v["r"])), opt(&v["out"]))
    });
    check("per", |v| {
        let page: Vec<Value> = v["page"].as_array().cloned().unwrap_or_else(|| {
            serde_json::from_value(json!([
                { "domain": "a.com", "company": "A" }, { "domain": "https://a.com", "company": "A" }, { "domain": "a.com" },
                { "company": "B" }, { "company": " b " }, {}, { "domain": "c.com" }
            ]))
            .expect("page")
        });
        (
            search::per_company(&v["f"], &page, v["n"].as_u64().unwrap_or(0) as usize),
            opt(&v["out"]),
        )
    });
}

#[test]
fn finding_words() {
    check("parse", |v| {
        (
            json!(finding::parse_targets(v["in"].as_str().unwrap_or(""))),
            opt(&v["out"]),
        )
    });
    check("icp", |v| {
        let got = json!({ "line": finding::icp_line(&v["in"]), "starters": finding::starter_asks(&v["in"]), "ask": finding::icp_ask(&v["in"]), "criteria": finding::default_criteria(&v["in"]) });
        let want = json!({ "line": v["line"], "starters": v["starters"], "ask": v["ask"], "criteria": v["criteria"] });
        (got, want)
    });
    check("recordFields", |v| {
        (
            Value::Object(finding::record_fields(
                v["kind"].as_str().unwrap_or(""),
                &v["r"],
            )),
            opt(&v["out"]),
        )
    });
}

#[test]
fn schedules() {
    check("clean", |v| {
        (tsched::clean(&v["s"], &v["base"]), opt(&v["out"]))
    });
    check("nextAt", |v| {
        let now = chrono::DateTime::parse_from_rfc3339(v["now"].as_str().unwrap_or(""))
            .expect("now")
            .timestamp_millis();
        (json!(tsched::next_at(&v["s"], now)), opt(&v["out"]))
    });
    let cols = json!([{ "key": "a" }, { "key": "b", "depends_on": ["a.name"] }, { "key": "c", "depends_on": ["b"] }, { "key": "d", "depends_on": ["x"] }]);
    check("pick", |v| {
        (
            json!(tsched::pick_keys(cols.as_array().expect("cols"), &v["s"])),
            opt(&v["out"]),
        )
    });
}

#[test]
fn table_io_and_tools() {
    check("rowsFrom", |v| {
        (json!(tableio::rows_from(&v["in"])), opt(&v["out"]))
    });
    check("mentions", |v| {
        (
            json!(tabletools::mentions_in(v["in"].as_str().unwrap_or(""))),
            opt(&v["out"]),
        )
    });
    check("lines", |v| (columns::lines(&v["in"]), opt(&v["out"])));
}
