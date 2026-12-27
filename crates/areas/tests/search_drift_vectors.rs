//! Search changes the owner's app made since the open-source copy, checked against the app's own answers
//! (vectors/gen-search-drift.mts, run from the app's folder): hub pages, linking-site summaries, "Which GTM do you
//! mean?", Google's shared top 10 in keyword grouping, the published pages check, accent-folded brand matching, the
//! searches an AI ran, repeated text, the outreach prompt's page.
use gtm_areas::search::keywords::{self as K, Kw};
use gtm_areas::search::serp::{self, Organic};
use gtm_areas::search::{meaning as M, page_check as PC, tracking as T, write as W};
use serde_json::{Value, json};
use std::sync::LazyLock;

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../vectors/search-drift.json")).expect("vectors")
});
fn each(k: &str) -> &'static Vec<Value> {
    V[k].as_array().expect("cases")
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| s(x).to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn hub_pages() {
    for c in each("hubs") {
        assert_eq!(
            json!(serp::is_hub_page(s(&c["in"]))),
            c["out"],
            "{}",
            c["in"]
        );
    }
}

#[test]
fn linking_sites() {
    for c in each("links") {
        let n = |x: Option<f64>| x.map(|v| v as i64);
        let got = serp::parse_links(&c["in"])
            .map(|(a, r)| json!({ "authority": n(a), "refDomains": n(r) }));
        assert_eq!(got.unwrap_or(Value::Null), c["out"], "{}", c["in"]);
    }
}

#[test]
fn meanings() {
    for c in each("shortForms") {
        assert_eq!(json!(M::short_forms(s(&c["in"]))), c["out"], "{}", c["in"]);
    }
    for c in each("expansions") {
        let got: Vec<Value> = M::expansions(s(&c["term"]), s(&c["text"]))
            .into_iter()
            .map(|f| json!({ "key": f.key, "label": f.label }))
            .collect();
        assert_eq!(json!(got), c["out"], "{}", c["text"]);
    }
    for c in each("meanings") {
        let hits: Vec<Organic> = c["hits"]
            .as_array()
            .expect("hits")
            .iter()
            .enumerate()
            .map(|(i, h)| Organic {
                pos: (i + 1) as f64,
                url: String::new(),
                title: s(&h["title"]).into(),
                snippet: s(&h["snippet"]).into(),
            })
            .collect();
        let got = M::detect_meaning(s(&c["keyword"]), &hits, s(&c["about"]));
        assert_eq!(
            got.unwrap_or(Value::Null),
            c["out"],
            "{} / {}",
            c["keyword"],
            c["about"]
        );
    }
}

#[test]
fn keyword_grouping_follows_google() {
    for c in each("shared") {
        let got = K::serp_shared(&strs(&c["a"]), &strs(&c["b"]));
        assert_eq!(json!(got), c["out"]);
    }
    for c in each("shapes") {
        let sh = K::shape_of(s(&c["in"]), &vec![]);
        assert_eq!(
            json!({ "facet": sh.facet, "def": sh.def, "tok": sh.tok }),
            c["out"],
            "{}",
            c["in"]
        );
    }
    let list: Vec<Kw> = V["clusters"]["in"]
        .as_array()
        .expect("in")
        .iter()
        .map(|k| {
            let mut kw = Kw::new(s(&k["keyword"]));
            kw.volume = k["volume"].as_f64();
            kw.serp = strs(&k["serp"]);
            kw
        })
        .collect();
    let got: Vec<Value> = K::cluster_keywords(&list, 10)
        .into_iter()
        .map(|c| {
            json!({ "main": c.main.keyword, "related": c.related.iter().map(|r| r.keyword.clone()).collect::<Vec<_>>() })
        })
        .collect();
    assert_eq!(json!(got), V["clusters"]["out"]);
}

#[test]
fn published_pages_check() {
    let looks: Vec<PC::Look> = V["looks"]
        .as_array()
        .expect("looks")
        .iter()
        .map(|l| serde_json::from_value(l.clone()).expect("look"))
        .collect();
    // lookOf is checked through the same inputs the generator used.
    let url = "https://www.acme.io/guide/";
    for c in each("compare") {
        let base = c["base"].as_u64().map(|i| &looks[i as usize]);
        let now = &looks[c["now"].as_u64().expect("now") as usize];
        assert_eq!(
            json!(PC::compare(base, now, url)),
            c["out"],
            "{} → {}",
            c["base"],
            c["now"]
        );
    }
}

#[test]
fn looks_of_pages() {
    let html = |title: &str,
                desc: &str,
                canon: &str,
                robots: &str,
                h1: &[&str],
                ld: &[&str],
                words: usize| {
        format!(
            "<html><head>{}{}{}{}{}</head><body>{}<p>{}</p></body></html>",
            if title.is_empty() {
                String::new()
            } else {
                format!("<title>{title}</title>")
            },
            if desc.is_empty() {
                String::new()
            } else {
                format!("<meta name=\"description\" content=\"{desc}\">")
            },
            if canon.is_empty() {
                String::new()
            } else {
                format!("<link rel=\"canonical\" href=\"{canon}\">")
            },
            if robots.is_empty() {
                String::new()
            } else {
                format!("<meta name=\"robots\" content=\"{robots}\">")
            },
            ld.iter()
                .map(|t| format!(
                    "<script type=\"application/ld+json\">{{\"@type\":\"{t}\"}}</script>"
                ))
                .collect::<String>(),
            h1.iter()
                .map(|h| format!("<h1>{h} <b>x</b>&nbsp;</h1>"))
                .collect::<String>(),
            "word ".repeat(words),
        )
    };
    let url = "https://www.acme.io/guide/";
    let at = "2026-12-22T10:00:00.000Z";
    let got = [
        PC::look_of(
            &html(
                "Guide",
                &"A long description ".repeat(8),
                url,
                "",
                &["Guide"],
                &["Article", "BreadcrumbList", "Article"],
                600,
            ),
            200,
            url,
            at,
        ),
        PC::look_of(
            &html(
                "Guide v2",
                "",
                "https://acme.io/other",
                "NOINDEX, follow",
                &["A", "B"],
                &["BreadcrumbList"],
                100,
            ),
            200,
            "https://acme.io/guide",
            at,
        ),
        PC::look_of("", 0, url, at),
        PC::look_of(&html("Guide", "", "", "", &[], &[], 10), 404, url, at),
        PC::look_of(
            &html("Guide", "", url, "", &["Guide"], &[], 50),
            200,
            "https://acme.io/moved",
            at,
        ),
    ];
    assert_eq!(json!(got), V["looks"]);
}

#[test]
fn brands_and_searches() {
    for c in each("matchable") {
        assert_eq!(T::matchable(s(&c["in"])), s(&c["out"]), "{}", c["in"]);
    }
    let map: Vec<(String, String)> = V["brands"]["map"]
        .as_object()
        .expect("map")
        .iter()
        .map(|(d, n)| (d.clone(), s(n).to_owned()))
        .collect();
    for c in V["brands"]["cases"].as_array().expect("cases") {
        let got: Vec<Value> = T::brands_in_order(s(&c["in"]), &map)
            .into_iter()
            .map(|f| json!({ "name": f.name, "domain": f.domain, "at": f.at }))
            .collect();
        assert_eq!(json!(got), c["out"], "{}", c["in"]);
    }
    for c in each("searches") {
        assert_eq!(json!(T::searches_of(&c["in"])), c["out"], "{}", c["in"]);
    }
}

#[test]
fn repeated_text_and_outreach() {
    let r = &V["repeated"];
    let got: Vec<Value> = W::repeated_text(r["blocks"].as_array().expect("blocks"))
        .into_iter()
        .map(|(b, x)| json!({ "blockId": b, "sentence": x }))
        .collect();
    assert_eq!(json!(got), r["out"]);
    for c in each("outreach") {
        let i = &c["in"];
        assert_eq!(
            W::outreach_prompt(
                s(&i["domain"]),
                s(&i["brand"]),
                s(&i["page"]),
                s(&i["company"]),
                s(&i["site"])
            ),
            s(&c["out"])
        );
    }
}
