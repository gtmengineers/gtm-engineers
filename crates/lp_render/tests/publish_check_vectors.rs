//! lib/lp-publish-check.ts on every design's page, cleaned pages and hand-made ones (vectors/gen-publish-check.mts).
use gtm_lp_render::publish_check::{problem_line, publish_check};
use serde_json::{Value, json};

#[test]
fn publish_check_vectors() {
    let d: Value =
        serde_json::from_str(include_str!("../vectors/publish_check.json")).expect("vectors");
    let mut bad = vec![];
    for (i, c) in d["cases"].as_array().expect("cases").iter().enumerate() {
        let got = publish_check(&c["page"]);
        let line = if got.is_empty() {
            String::new()
        } else {
            problem_line(&got)
        };
        if json!(got) != c["out"] || json!(line) != c["line"] {
            bad.push(format!(
                "#{i}\n  want {} {}\n  got  {} {line}",
                c["out"],
                c["line"],
                json!(got)
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} differ:\n{}",
        bad.len(),
        bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
    );
}
