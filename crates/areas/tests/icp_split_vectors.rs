//! The app's "Who do you sell to?" splitter and onboarding ICP seeds (vectors/gen-icp-split.mts, run on .pa-ref).
use gtm_areas::outbound::{icp_split, icps};
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/icp-split.json")).expect("json")
}

#[test]
fn splits_like_the_app() {
    for c in v()["split"].as_array().expect("split") {
        let got = icp_split::split_icps(
            c["text"].as_str().expect("t"),
            c["country"].as_str().expect("c"),
        );
        assert_eq!(
            Value::Array(got),
            c["out"],
            "{} / {}",
            c["text"],
            c["country"]
        );
    }
}

#[test]
fn onboarding_seeds_like_the_app() {
    for c in v()["onboarding"].as_array().expect("onboarding") {
        let got: Vec<Value> = icps::icps_from_onboarding(&c["in"])
            .into_iter()
            .map(|(name, fields)| json!({ "name": name, "fields": fields }))
            .collect();
        assert_eq!(Value::Array(got), c["out"], "{}", c["in"]);
    }
}
