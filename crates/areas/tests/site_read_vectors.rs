//! The website read's pure helpers give Node's answers (vectors/site-read.json from vectors/gen-site-read.mts).
use gtm_areas::site::reader as R;
use serde_json::Value;

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/site-read.json")).expect("vectors")
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|x| x.as_str().expect("str").to_owned())
        .collect()
}

#[test]
fn pick_pages() {
    for c in v()["pick"].as_array().expect("pick") {
        assert_eq!(
            R::pick_pages("https://fernway.com", "fernway.com", &strs(&c["urls"])),
            strs(&c["out"]),
            "{}",
            c["urls"]
        );
    }
}

#[test]
fn parse_brand() {
    for c in v()["brand"].as_array().expect("brand") {
        assert_eq!(R::parse_brand(&c["in"]), c["out"], "{}", c["in"]);
    }
}

#[test]
fn list_competitors() {
    for c in v()["comp"].as_array().expect("comp") {
        let got = R::list_competitors(&c["in"], "fernway.com");
        let want: Vec<(String, f64)> = c["out"]
            .as_array()
            .expect("out")
            .iter()
            .map(|x| {
                (
                    x["domain"].as_str().expect("d").to_owned(),
                    x["common"].as_f64().expect("n"),
                )
            })
            .collect();
        assert_eq!(got, want, "{}", c["in"]);
    }
}

#[test]
fn sell() {
    for c in v()["sell"].as_array().expect("sell") {
        let mut r = c["r"].as_object().expect("r").clone();
        R::apply_sell(&mut r, &c["raw"], "https://fernway.com/");
        assert_eq!(Value::Object(r), c["out"], "{}", c["raw"]);
    }
    for c in v()["fallback"].as_array().expect("fallback") {
        let mut r = c["r"].as_object().expect("r").clone();
        let pages: Vec<(String, String)> = c["pages"]
            .as_array()
            .expect("pages")
            .iter()
            .map(|p| {
                (
                    p["url"].as_str().expect("u").to_owned(),
                    p["title"].as_str().expect("t").to_owned(),
                )
            })
            .collect();
        R::fallback_sell(&mut r, &pages, c["domain"].as_str().expect("domain"));
        assert_eq!(Value::Object(r), c["out"], "{}", c["pages"]);
    }
}

#[test]
fn pages() {
    for c in v()["title"].as_array().expect("title") {
        assert_eq!(
            R::title_from(
                c["text"].as_str().expect("t"),
                c["url"].as_str().expect("u")
            ),
            c["out"].as_str().expect("out"),
            "{}",
            c["text"]
        );
    }
    for c in v()["first"].as_array().expect("first") {
        // Node leaves out keys it has no value for (undefined); here they are null.
        let got = R::first_page(&c["in"]).map(|mut p| {
            p.as_object_mut().expect("obj").retain(|_, v| !v.is_null());
            p
        });
        assert_eq!(got.unwrap_or(Value::Null), c["out"], "{}", c["in"]);
    }
    for c in v()["list"].as_array().expect("list") {
        assert_eq!(R::list_urls(&c["in"]), strs(&c["out"]), "{}", c["in"]);
    }
}
