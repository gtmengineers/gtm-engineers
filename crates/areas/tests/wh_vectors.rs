//! The warehouse's pure helpers give Node's answers (vectors/wh.json from vectors/gen-wh.mts): dimension keys, raw
//! fingerprints, plain error words, the history start, metric windows, website → domain, and every contract's ODCS YAML.
use chrono::{DateTime, NaiveDate, Utc};
use gtm_areas::wh::{connectors, contracts, metrics, store, sync};
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/wh.json")).expect("vectors")
}

#[test]
fn keys_and_hashes() {
    for c in v()["dims"].as_array().expect("dims") {
        let m = c["in"].as_object().expect("object").clone();
        assert_eq!(
            store::dims_key(&m),
            c["key"].as_str().expect("key"),
            "{}",
            c["in"]
        );
    }
    for c in v()["hash"].as_array().expect("hash") {
        assert_eq!(
            store::hash_of(&c["in"]),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn plain_words() {
    for c in v()["plain"].as_array().expect("plain") {
        assert_eq!(
            sync::plain(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn dates() {
    for c in v()["hist"].as_array().expect("hist") {
        let at: DateTime<Utc> = c["at"].as_str().expect("at").parse().expect("time");
        let got = sync::history_from(at, c["months"].as_u64().expect("m") as u32);
        assert_eq!(
            got.format("%Y-%m-%d").to_string(),
            c["out"].as_str().expect("out"),
            "{c}"
        );
    }
    for c in v()["windows"].as_array().expect("windows") {
        let today =
            NaiveDate::parse_from_str(c["today"].as_str().expect("t"), "%Y-%m-%d").expect("d");
        let (cur, prev) = metrics::windows(c["days"].as_i64().expect("days"), today);
        let f = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
        assert_eq!(
            json!({ "cur": [f(cur.0), f(cur.1)], "prev": [f(prev.0), f(prev.1)] }),
            c["out"],
            "{c}"
        );
    }
}

#[test]
fn domains() {
    for c in v()["domains"].as_array().expect("domains") {
        assert_eq!(
            connectors::domain_of(&c["in"]),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn contracts_as_odcs() {
    let want = v()["odcs"].as_array().expect("odcs").clone();
    assert_eq!(contracts::CONTRACTS.len(), want.len());
    for (t, w) in contracts::CONTRACTS.iter().zip(want) {
        let want = w.as_str().expect("yaml");
        assert_eq!(contracts::odcs(t), want, "{}", t.table);
    }
}
