//! Golden vectors from the owner's app (gen-live-score.mts): the live Content Score (lib/score.ts liveScore).
use gtm_areas::search::score::live_score;
use serde_json::Value;

#[test]
fn live_score_matches_the_app() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../vectors/live-score.json")).expect("vectors");
    for (i, c) in cases.iter().enumerate() {
        let blocks = c["blocks"].as_array().cloned().unwrap_or_default();
        let facts = c["facts"].as_array().cloned().unwrap_or_default();
        let got = live_score(
            &c["page"],
            &blocks,
            &facts,
            c["top"].as_u64().unwrap_or(5) as usize,
            c["known"].as_f64(),
        );
        assert_eq!(got.unwrap_or(Value::Null), c["out"], "case {i}");
    }
}
