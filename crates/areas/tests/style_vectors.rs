//! The site style reader gives Node's answers (vectors/style.json from vectors/gen-style.mts).
use gtm_areas::site::style as S;
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/style.json")).expect("vectors")
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|x| x.as_str().expect("str").to_owned())
        .collect()
}

#[test]
fn family_names() {
    for c in v()["families"].as_array().expect("f") {
        assert_eq!(
            S::clean_family(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
    for c in v()["google"].as_array().expect("g") {
        let i = &c["in"];
        let (family, from) = S::to_google(
            i[0].as_str().expect("f"),
            i[1].as_str(),
            i[2].as_str().expect("b"),
        );
        let mut want = json!({ "family": family });
        if let Some(f) = from {
            want["from"] = json!(f);
        }
        assert_eq!(want, c["out"], "{i}");
    }
    for c in v()["files"].as_array().expect("files") {
        assert_eq!(
            S::font_file_family(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
    for c in v()["googleFams"].as_array().expect("gf") {
        assert_eq!(
            S::google_families(c["in"].as_str().expect("in")),
            strs(&c["out"]),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn fonts() {
    for c in v()["fonts"].as_array().expect("fonts") {
        let got = S::fonts_from_html(
            c["html"].as_str().expect("html"),
            &strs(&c["css"]),
            c["brand"].as_str().expect("b"),
        );
        assert_eq!(
            serde_json::to_value(got).expect("json"),
            c["out"],
            "{}",
            c["html"]
        );
    }
}

#[test]
fn logos_and_sheets() {
    for c in v()["logos"].as_array().expect("logos") {
        let got = S::logos_from_html(c["in"].as_str().expect("in"), "https://acme.com/");
        assert_eq!(
            serde_json::to_value(got).expect("json"),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in v()["hrefs"].as_array().expect("hrefs") {
        assert_eq!(
            S::stylesheet_hrefs(c["in"].as_str().expect("in"), "https://acme.com/"),
            strs(&c["out"])
        );
    }
}
