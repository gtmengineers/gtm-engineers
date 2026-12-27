//! The website tag's helpers give Node's answers (vectors/abm-tag.json from vectors/gen-abm-tag.mts): the loader and
//! editor scripts byte for byte, IP hashes, link-token and edit-token signatures, beacon parsing, bot and region
//! checks, origins, domains, the page checks and the proof pick.
use gtm_areas::abm::{pages as P, tag as T, tag_loader as L, tag_marks as M};
use serde_json::{Map, Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/abm-tag.json")).expect("vectors")
}

#[test]
fn secrets_hashes_tokens() {
    let v = v();
    for c in v["secrets"].as_array().expect("s") {
        assert_eq!(
            T::secret_from(c["env"].as_str(), c["db"].as_str()),
            c["out"].as_str().expect("o"),
            "{c}"
        );
    }
    let s = v["secret"].as_str().expect("secret");
    for c in v["ips"].as_array().expect("ips") {
        let f = |k: &str| c[k].as_str().expect("f");
        assert_eq!(
            T::ip_hash(s, f("ip"), f("company"), f("day")),
            f("out"),
            "{c}"
        );
    }
    for c in v["tokens"].as_array().expect("tokens") {
        let (id, co, tok) = (
            c["id"].as_str().expect("i"),
            c["company"].as_str().expect("c"),
            c["token"].as_str().expect("t"),
        );
        assert_eq!(format!("{id}.{}", T::sign(s, id, co)), tok);
        assert_eq!(T::signed_token_id(s, co, tok).as_deref(), Some(id));
        assert_eq!(
            T::signed_token_id(s, "other", tok)
                .map(Value::from)
                .unwrap_or(Value::Null),
            c["otherCompany"]
        );
    }
    let e = &v["edit"];
    let now = e["now"].as_i64().expect("now");
    assert_eq!(
        L::edit_token(s, v["company"].as_str().expect("c"), "lp_page1", now),
        e["token"].as_str().expect("t")
    );
    for c in e["reads"].as_array().expect("reads") {
        let got = L::read_edit_token(
            s,
            c["t"].as_str().expect("t"),
            c["now"].as_i64().expect("n"),
        )
        .map_or(
            Value::Null,
            |(co, p)| json!({ "companyId": co, "pageId": p }),
        );
        assert_eq!(got, c["out"], "{}", c["t"]);
    }
}

#[test]
fn scripts_byte_for_byte() {
    let v = v();
    for c in v["loaders"].as_array().expect("l") {
        assert_eq!(
            L::loader_for(&c["cfg"]),
            c["out"].as_str().expect("o"),
            "{}",
            c["cfg"]
        );
    }
    assert_eq!(L::LOADER_NOOP, v["noop"].as_str().expect("noop"));
    for c in v["editors"].as_array().expect("e") {
        assert_eq!(
            L::editor_for(&c["cfg"]),
            c["out"].as_str().expect("o"),
            "{}",
            c["cfg"]
        );
    }
}

#[test]
fn beacon_checks() {
    let v = v();
    for c in v["beacons"].as_array().expect("b") {
        let got =
            T::parse_beacon(c["raw"].as_str().expect("raw")).map_or(Value::Null, Value::Object);
        assert_eq!(got, c["out"], "{}", c["raw"]);
    }
    for c in v["ua"].as_array().expect("ua") {
        assert_eq!(
            Value::from(T::is_bot_ua(c["ua"].as_str())),
            c["out"],
            "{}",
            c["ua"]
        );
    }
    for c in v["regions"].as_array().expect("r") {
        let h = c["h"].as_object().expect("h").clone();
        assert_eq!(
            T::region_of(|k| h.get(k).and_then(Value::as_str).map(str::to_owned)),
            c["out"].as_str().expect("o"),
            "{}",
            c["h"]
        );
    }
    for c in v["origins"].as_array().expect("o") {
        let ds: Vec<String> = c["domains"]
            .as_array()
            .expect("d")
            .iter()
            .map(|d| d.as_str().expect("d").to_owned())
            .collect();
        assert_eq!(
            Value::from(T::origin_allowed(&ds, c["origin"].as_str())),
            c["out"],
            "{c}"
        );
    }
    for c in v["domains"].as_array().expect("d") {
        assert_eq!(
            T::norm_domain(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("o"),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn page_checks_and_proof() {
    let v = v();
    let b = &v["brain"];
    let brain = P::brain_from_doc(&json!({
        "context": { "company": b["company"], "site": b["site"], "productFacts": b["facts"] },
        "proofSources": b["proof"].as_array().expect("p").iter().enumerate().map(|(i, p)| json!({ "id": format!("s{i}"), "label": p["source"] })).collect::<Vec<_>>(),
        "proof": b["proof"].as_array().expect("p").iter().enumerate().map(|(i, p)| json!({ "id": p["id"], "fact": p["fact"], "type": p["type"], "topics": p["topics"], "sourceId": format!("s{i}") })).collect::<Vec<_>>(),
        "competitors": b["competitors"].as_array().expect("c").iter().map(|d| json!({ "domain": d })).collect::<Vec<_>>(),
    }));
    for c in v["checks"].as_array().expect("c") {
        let x = &c["v"];
        let got = P::check_version(
            &x["swaps"],
            x["proofId"].as_str(),
            x["competitorOk"].as_bool().expect("ok"),
            &brain,
        );
        assert_eq!(Value::Array(got), c["out"], "{x}");
    }
    for c in v["picks"].as_array().expect("p") {
        let got = P::pick_proof(&brain.proof, c["industry"].as_str().expect("i")).map_or(Value::Null, |p| json!({ "id": p.id, "fact": p.fact, "type": p.kind, "topics": p.topics, "source": p.source }));
        assert_eq!(got, c["out"], "{}", c["industry"]);
    }
    for c in v["braces"].as_array().expect("b") {
        assert_eq!(
            M::no_braces(c["in"].as_str().expect("in"), &Map::new()),
            c["out"].as_str().expect("o"),
            "{}",
            c["in"]
        );
    }
}
