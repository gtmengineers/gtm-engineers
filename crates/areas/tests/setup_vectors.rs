//! setupReport and envExample against the app (vectors from `.pa-ref` by vectors/gen-setup.mts).
use serde_json::Value;

#[test]
fn setup_report_as_the_app() {
    let d: Value = serde_json::from_str(include_str!("../vectors/setup.json")).expect("vectors");
    let names: Vec<&str> = gtm_areas::b::setup::SETTINGS
        .iter()
        .map(|s| s.key)
        .collect();
    let want: Vec<&str> = d["settings"]
        .as_array()
        .expect("s")
        .iter()
        .map(|s| s["key"].as_str().expect("k"))
        .collect();
    assert_eq!(names, want);
    for c in d["cases"].as_array().expect("cases") {
        let env = c["env"].clone();
        let got = gtm_areas::b::setup::setup_report(&|k: &str| env[k].as_str().map(str::to_owned));
        assert_eq!(got, c["report"], "env {env}");
    }
    assert_eq!(
        gtm_areas::b::setup::env_example(),
        d["envExample"].as_str().expect("example")
    );
}
