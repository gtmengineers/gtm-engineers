//! Node's competitor helpers (diff.ts, the pure parts of ads.ts and people.ts) on fixed inputs, against the Rust port.
//! Vectors: `vectors/competitors.json`, made by `vectors/gen-competitors.mts`.

use gtm_areas::competitors::{ads, diff, people};
use serde_json::{Value, json};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/competitors.json")).expect("vectors")
}
fn s(v: &Value) -> &str {
    v.as_str().expect("string")
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("list")
        .iter()
        .map(|x| s(x).to_owned())
        .collect()
}
fn home(v: &Value) -> Option<diff::Home> {
    (!v.is_null()).then(|| serde_json::from_value(v.clone()).expect("home"))
}
fn pricing(v: &Value) -> Option<diff::Pricing> {
    (!v.is_null()).then(|| serde_json::from_value(v.clone()).expect("pricing"))
}
fn found(f: &[diff::Found]) -> Value {
    serde_json::to_value(f).expect("found")
}

#[test]
fn diff_matches_node() {
    let v = vectors();
    for c in v["homes"].as_array().expect("homes") {
        assert_eq!(
            serde_json::to_value(diff::parse_home(s(&c["in"]))).expect("j"),
            c["out"],
            "parse_home {}",
            c["in"]
        );
    }
    for c in v["diffHome"].as_array().expect("dh") {
        let b = home(&c["b"]).expect("b");
        assert_eq!(
            found(&diff::diff_home(home(&c["a"]).as_ref(), &b)),
            c["out"],
            "diff_home {c}"
        );
    }
    for c in v["pricings"].as_array().expect("p") {
        assert_eq!(
            serde_json::to_value(diff::parse_pricing(s(&c["in"]))).expect("j"),
            c["out"],
            "parse_pricing {}",
            c["in"]
        );
    }
    for c in v["diffPricing"].as_array().expect("dp") {
        let b = pricing(&c["b"]).expect("b");
        assert_eq!(
            found(&diff::diff_pricing(pricing(&c["a"]).as_ref(), &b)),
            c["out"],
            "diff_pricing {c}"
        );
    }
    for c in v["similar"].as_array().expect("sim") {
        let got = diff::similar(s(&c["a"]), s(&c["b"]));
        assert!(
            (got - c["out"].as_f64().expect("n")).abs() < 1e-12,
            "similar {c} → {got}"
        );
    }
    for c in v["plain"].as_array().expect("plain") {
        assert_eq!(
            diff::plain(s(&c["in"])),
            s(&c["plain"]),
            "plain {}",
            c["in"]
        );
        assert_eq!(diff::norm(s(&c["in"])), s(&c["norm"]), "norm {}", c["in"]);
    }
    for c in v["normUrl"].as_array().expect("nu") {
        assert_eq!(
            json!(diff::norm_url(s(&c["in"]))),
            c["out"],
            "norm_url {}",
            c["in"]
        );
    }
    for c in v["sitemaps"].as_array().expect("sm") {
        let (urls, children) = diff::parse_sitemap(s(&c["in"]));
        assert_eq!(
            json!({ "urls": urls, "children": children }),
            c["out"],
            "parse_sitemap {}",
            c["in"]
        );
    }
    for c in v["diffPages"].as_array().expect("dpg") {
        let a = (!c["a"].is_null()).then(|| strs(&c["a"]));
        assert_eq!(
            found(&diff::diff_pages(a.as_deref(), &strs(&c["b"]))),
            c["out"],
            "diff_pages {c}"
        );
    }
    for c in v["pricingFrom"].as_array().expect("pf") {
        assert_eq!(
            json!(diff::pricing_from(&strs(&c["in"]))),
            c["out"],
            "pricing_from {}",
            c["in"]
        );
    }
    for c in v["pricingLink"].as_array().expect("pl") {
        assert_eq!(
            json!(diff::pricing_link(s(&c["md"]), s(&c["origin"]))),
            c["out"],
            "pricing_link {c}"
        );
    }
    for c in v["ideaOf"].as_array().expect("idea") {
        assert_eq!(
            json!(diff::idea_of(s(&c["in"]))),
            c["out"],
            "idea_of {}",
            c["in"]
        );
    }
}

#[test]
fn ads_match_node() {
    let v = vectors();
    for c in v["sourceFromLink"].as_array().expect("sfl") {
        let got = ads::source_from_link(s(&c["p"]), s(&c["link"])).unwrap_or(Value::Null);
        assert_eq!(got, c["out"], "source_from_link {c}");
    }
    for c in v["libraryLink"].as_array().expect("ll") {
        assert_eq!(
            ads::library_link(s(&c["p"]), &c["w"], s(&c["domain"])),
            s(&c["out"]),
            "library_link {c}"
        );
    }
    for c in v["parse"].as_array().expect("parse") {
        let (list, total, advertiser, who) = ads::parse(s(&c["p"]), &c["body"]);
        let want = &c["out"];
        assert_eq!(
            total.map_or(Value::Null, ads::num),
            want["total"],
            "total {c}"
        );
        assert_eq!(json!(advertiser), want["advertiser"], "advertiser {c}");
        assert_eq!(who, want["who"], "who {c}");
        let wl = want["ads"].as_array().expect("ads");
        assert_eq!(list.len(), wl.len(), "count {c}");
        for (a, w) in list.iter().zip(wl) {
            let got = json!({ "id": a.id, "advertiser": a.advertiser, "headline": a.headline, "body": a.body, "picture": a.picture, "url": a.url, "format": a.format, "started": a.started, "landing": a.landing, "cta": a.cta });
            for k in [
                "id",
                "advertiser",
                "headline",
                "body",
                "picture",
                "url",
                "format",
                "started",
                "landing",
                "cta",
            ] {
                assert_eq!(got[k], w[k], "{k} of {w}");
            }
        }
    }
    for c in v["linksIn"].as_array().expect("li") {
        let (li, fb, name) = ads::links_in(s(&c["in"]));
        assert_eq!(
            json!({ "linkedin": li, "facebook": fb, "name": name }),
            c["out"],
            "links_in {}",
            c["in"]
        );
    }
}

#[test]
fn people_match_node() {
    let v = vectors();
    for c in v["profilesIn"].as_array().expect("pi") {
        let got: Vec<Value> = people::profiles_in(s(&c["in"]))
            .into_iter()
            .map(|(url, name)| json!({ "url": url, "name": name }))
            .collect();
        assert_eq!(json!(got), c["out"], "profiles_in {}", c["in"]);
    }
    for c in v["nameFromSlug"].as_array().expect("nfs") {
        assert_eq!(
            people::name_from_slug(s(&c["in"])),
            s(&c["out"]),
            "name_from_slug {}",
            c["in"]
        );
    }
    for c in v["profileUrl"].as_array().expect("pu") {
        assert_eq!(
            json!(people::profile_url(s(&c["in"]))),
            c["out"],
            "profile_url {}",
            c["in"]
        );
    }
}
