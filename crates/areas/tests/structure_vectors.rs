//! The structure helpers give Node's answers (vectors/structure.json from vectors/gen-structure.mts).
use gtm_areas::competitors::structure as S;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../vectors/structure.json")).expect("vectors")
});

fn research(v: &Value) -> Option<S::Research> {
    if v.is_null() {
        return None;
    }
    Some(S::Research {
        keywords: v["keywords"]
            .as_array()
            .expect("kw")
            .iter()
            .map(S::row_of)
            .collect(),
        traffic: v["traffic"].as_f64(),
    })
}

#[test]
fn count_files() {
    for c in V["files"].as_array().expect("files") {
        let keep = c["keepSlugs"].as_bool().expect("keep");
        let mut counts = S::Counts::default();
        if keep {
            counts.slugs = Some(vec![]);
        }
        let kids = S::count_file(
            &mut counts,
            c["text"].as_str().expect("text"),
            "acme.com",
            keep,
        );
        assert_eq!(json!(kids), c["kids"], "{}", c["text"]);
        assert_eq!(counts.to_value(), c["counts"], "{}", c["text"]);
    }
}

#[test]
fn count_one_and_patterns() {
    let mut big = S::Counts {
        slugs: Some(vec![]),
        ..Default::default()
    };
    for u in V["big"]["urls"].as_array().expect("urls") {
        S::count_one(&mut big, u[0].as_str().expect("u"), u[1].as_str(), true);
    }
    big.files = S::Files {
        read: 3,
        total: 5,
        capped: true,
        failed: 1,
    };
    assert_eq!(big.to_value(), V["big"]["counts"]);
    let p: Vec<Value> = S::detect_patterns(&big)
        .iter()
        .map(S::Found::to_value)
        .collect();
    assert_eq!(json!(p), V["patterns"]);
    // Stored and read back gives the same counts.
    assert_eq!(
        S::Counts::from_value(&V["big"]["counts"]).to_value(),
        V["big"]["counts"]
    );
}

#[test]
fn places_kinds_shares() {
    for c in V["places"].as_array().expect("places") {
        let got = S::place_of(c["in"].as_str().expect("in")).map_or(Value::Null, |p| p.to_value());
        assert_eq!(got, c["out"], "{}", c["in"]);
    }
    for c in V["kinds"].as_array().expect("kinds") {
        assert_eq!(
            S::kind_of(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
    for c in V["isLang"].as_array().expect("isLang") {
        assert_eq!(
            S::is_lang(c["in"].as_str().expect("in")),
            c["out"].as_bool().expect("out"),
            "{}",
            c["in"]
        );
    }
    for c in V["shares"].as_array().expect("shares") {
        let got = S::share_of(c["t"].as_f64(), c["total"].as_f64());
        assert_eq!(got.map_or(Value::Null, S::jn), c["out"], "{c}");
    }
}

#[test]
fn build_structures() {
    for b in V["builds"].as_array().expect("builds") {
        let i = &b["in"];
        let counts = S::Counts::from_value(&i["counts"]);
        let r = research(&i["research"]);
        let own: Option<HashSet<String>> = i["ownKeywords"].as_array().map(|a| {
            a.iter()
                .map(|x| x.as_str().expect("k").to_owned())
                .collect()
        });
        let got = S::build_structure(S::BuildIn {
            domain: i["domain"].as_str().expect("d"),
            mine: i["mine"].as_bool().expect("mine"),
            period: i["period"].as_str().expect("p"),
            at: i["at"].as_str().expect("at"),
            counts: Some(&counts),
            research: r.as_ref(),
            outlines: i["outlines"].as_object(),
            own_keywords: own.as_ref(),
            takeaways: i.get("takeaways").cloned().filter(|t| !t.is_null()),
            take_status: i["takeStatus"].as_str().map(str::to_owned),
        });
        assert_eq!(got, b["out"], "build {}", b["name"]);
    }
}

#[test]
fn outlines() {
    for c in V["htmls"].as_array().expect("htmls") {
        let (h, u) = (
            c["html"].as_str().expect("h"),
            c["url"].as_str().expect("u"),
        );
        assert_eq!(json!(S::schema_types(h)), c["schema"], "schema {u}");
        assert_eq!(
            S::parse_outline_html(h, u, "acme.com"),
            c["out"],
            "html {u}"
        );
    }
    for c in V["mds"].as_array().expect("mds") {
        let (m, u) = (c["md"].as_str().expect("m"), c["url"].as_str().expect("u"));
        assert_eq!(S::parse_outline_text(m, u, "acme.com"), c["out"], "md {u}");
    }
}

#[test]
fn samples_you_prompt_takeaways() {
    let big = S::Counts::from_value(&V["big"]["counts"]);
    let theirs = &V["theirs"];
    let mine = &V["mine"];
    let got: Vec<Value> = S::samples_to_read(theirs, &big)
        .into_iter()
        .map(|(s, p)| json!({ "section": s, "path": p }))
        .collect();
    assert_eq!(json!(got), V["samples"]);
    assert_eq!(S::with_you(theirs, Some(mine)), V["withYou"][0]);
    assert_eq!(S::with_you(theirs, None), V["withYou"][1]);
    assert_eq!(S::with_you(mine, Some(mine)), V["withYou"][2]);
    assert_eq!(
        S::takeaway_prompt(&S::with_you(theirs, Some(mine)), Some(mine), "Fernway"),
        V["prompts"][0].as_str().expect("p0")
    );
    assert_eq!(
        S::takeaway_prompt(theirs, None, ""),
        V["prompts"][1].as_str().expect("p1")
    );
    for c in V["shaped"].as_array().expect("shaped") {
        let raw: Vec<S::RawTake> = c["raw"]
            .as_array()
            .expect("raw")
            .iter()
            .map(|t| S::RawTake {
                text: t["text"].as_str().expect("t").into(),
                section: t["section"].as_str().expect("s").into(),
                action: t["action"].as_str().expect("a").into(),
            })
            .collect();
        assert_eq!(S::shape_takeaways(&raw, theirs), c["out"]);
    }
}

#[test]
fn reply_check() {
    assert!(
        S::parse_reply("```json\n{\"takeaways\":[{\"text\":\"a\"}]}\n```")
            .is_ok_and(|r| r[0].action == "plan" && r[0].section.is_empty())
    );
    assert!(S::parse_reply("{\"takeaways\":[]}").is_err());
    assert!(S::parse_reply("{\"takeaways\":[{\"text\":\"\"}]}").is_err());
    assert!(S::parse_reply("{\"takeaways\":[{\"text\":\"a\",\"section\":null}]}").is_err());
    assert!(S::parse_reply("no json").is_err());
}
