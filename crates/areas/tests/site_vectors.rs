//! The site helpers give Node's answers (vectors/site.json from vectors/gen-site.mts).
use gtm_areas::site::read as S;
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/site.json")).expect("vectors")
}

#[test]
fn urls() {
    for c in v()["urls"].as_array().expect("urls") {
        let got = match S::normalize_site_url(c["in"].as_str().expect("in")) {
            Ok(s) => json!({ "ok": true, "origin": s.origin, "domain": s.domain }),
            Err(e) => json!({ "ok": false, "error": e }),
        };
        assert_eq!(got, c["out"], "{}", c["in"]);
    }
    for c in v()["safe"].as_array().expect("safe") {
        assert_eq!(
            S::safe_http_url(&c["in"]).map_or(Value::Null, Value::from),
            c["out"],
            "{}",
            c["in"]
        );
    }
}

#[test]
fn cleaning() {
    for c in v()["clean"].as_array().expect("clean") {
        assert_eq!(
            S::clean_text(&c["in"], c["max"].as_u64().expect("max") as usize),
            c["out"].as_str().expect("out"),
            "{:?}",
            c["in"]
        );
    }
    for c in v()["line"].as_array().expect("line") {
        assert_eq!(
            S::clean_line(&c["in"], 12),
            c["out"].as_str().expect("out"),
            "{:?}",
            c["in"]
        );
    }
}

#[test]
fn markets_offers_diffs() {
    for c in v()["markets"].as_array().expect("markets") {
        let pages: Vec<(Option<String>, Option<String>)> = c["pages"]
            .as_array()
            .expect("p")
            .iter()
            .map(|p| {
                (
                    p["text"].as_str().map(str::to_owned),
                    p["lang"].as_str().map(str::to_owned),
                )
            })
            .collect();
        let got = serde_json::to_value(S::detect_market(c["domain"].as_str().expect("d"), &pages))
            .expect("json");
        // Ours says when it's only a guess; the recorded answers are from before that.
        let mut want = c["out"].clone();
        if want["confidence"] == "low" {
            want["guessed"] = Value::Bool(true);
        }
        assert_eq!(got, want, "{}", c["domain"]);
    }
    let o = &v()["offers"];
    assert_eq!(
        Value::from(S::match_offers(
            o["offers"].as_array().expect("o"),
            o["pages"].as_array().expect("p")
        )),
        o["out"]
    );
    let d = &v()["diff"];
    let cur: Vec<(String, String)> = d["cur"]
        .as_array()
        .expect("c")
        .iter()
        .map(|p| {
            (
                p["url"].as_str().expect("u").into(),
                p["hash"].as_str().expect("h").into(),
            )
        })
        .collect();
    assert_eq!(
        S::diff_pages(d["prev"].as_object().expect("p"), &cur),
        d["out"]
    );
}
