//! The PR helpers give Node's answers (vectors/pr.json from vectors/gen-pr.mts).
use gtm_areas::pr::{
    answers as a, data as d, digests as g, guest_posts as gp, listings as l, pitches as p,
    podcasts as pd,
    settings::{Competitor, Profile, Proof, Spokesperson},
    util::iso_ms,
};
use serde_json::{Value, json};

const NOW: i64 = 1_793_700_000_000; // 2026-11-03T10:00:00.000Z
const RECEIVED: i64 = 1_793_710_800_000; // 2026-11-03T13:00:00.000Z

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/pr.json")).expect("vectors")
}
fn arr<'a>(x: &'a Value, k: &str) -> &'a Vec<Value> {
    x[k].as_array().unwrap_or_else(|| panic!("{k}"))
}
fn s(x: &Value) -> &str {
    x.as_str().unwrap_or("")
}
fn strs(x: &Value) -> Vec<String> {
    x.as_array()
        .map(|a| a.iter().map(|y| s(y).to_owned()).collect())
        .unwrap_or_default()
}
fn profile(x: &Value) -> Profile {
    let sp = &x["spokesperson"];
    Profile {
        company: s(&x["company"]).into(),
        site: s(&x["site"]).into(),
        offerings: strs(&x["offerings"]),
        buyers: s(&x["buyers"]).into(),
        seller_type: s(&x["sellerType"]).into(),
        facts: strs(&x["facts"]),
        proof: x["proof"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| Proof {
                        id: p["id"].clone(),
                        fact: s(&p["fact"]).into(),
                        kind: s(&p["type"]).into(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        topics: strs(&x["topics"]),
        spokesperson: Spokesperson {
            name: s(&sp["name"]).into(),
            title: s(&sp["title"]).into(),
            email: s(&sp["email"]).into(),
            bio: s(&sp["bio"]).into(),
        },
        competitors: x["competitors"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|c| Competitor {
                        domain: s(&c["domain"]).into(),
                        name: s(&c["name"]).into(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

#[test]
fn clock() {
    assert_eq!(iso_ms(NOW), "2026-11-03T10:00:00.000Z");
    assert_eq!(iso_ms(RECEIVED), "2026-11-03T13:00:00.000Z");
}

#[test]
fn digests() {
    let v = v();
    for c in arr(&v, "digests") {
        let got = serde_json::to_value(g::parse_digest(
            c["source"].as_str(),
            s(&c["text"]),
            RECEIVED,
        ))
        .expect("json");
        assert_eq!(got, c["out"], "{:?} {:.80}", c["source"], s(&c["text"]));
    }
    for c in arr(&v, "deadlines") {
        assert_eq!(
            g::parse_deadline(s(&c["in"]), RECEIVED).map_or(Value::Null, Value::from),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "sources") {
        assert_eq!(
            g::source_of(s(&c["in"])).map_or(Value::Null, Value::from),
            c["source"],
            "{}",
            c["in"]
        );
        assert_eq!(g::address_of(s(&c["in"])), s(&c["address"]), "{}", c["in"]);
    }
    for c in arr(&v, "criteria") {
        assert_eq!(
            json!(g::criteria_of(c["req"].as_str(), s(&c["wants"]))),
            c["out"],
            "{c}"
        );
    }
    for c in arr(&v, "formats") {
        assert_eq!(
            g::format_of(c["fmt"].as_str(), s(&c["text"])),
            s(&c["out"]),
            "{c}"
        );
    }
    for c in arr(&v, "html") {
        assert_eq!(g::html_to_text(s(&c["in"])), s(&c["out"]), "{}", c["in"]);
    }
    for c in arr(&v, "links") {
        assert_eq!(json!(g::links_of(s(&c["in"]))), c["out"], "{}", c["in"]);
    }
}

#[test]
fn data_helpers() {
    let v = v();
    for c in arr(&v, "dates") {
        assert_eq!(
            d::date_of(&c["in"], NOW).map_or(Value::Null, Value::from),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "news") {
        let got = d::news_row(&c["in"], NOW)
            .map_or(Value::Null, |r| serde_json::to_value(r).expect("json"));
        assert_eq!(got, c["out"], "{}", c["in"]);
    }
    for c in arr(&v, "bylines") {
        assert_eq!(d::byline_of(s(&c["in"])), s(&c["out"]), "{:?}", c["in"]);
    }
    for c in arr(&v, "names") {
        assert_eq!(
            Value::from(d::plausible_name(s(&c["in"]))),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "reviews") {
        let (count, rating) = d::reviews_of(s(&c["in"]));
        assert_eq!(
            json!({ "count": count, "rating": rating }),
            c["out"],
            "{:?}",
            c["in"]
        );
    }
    for c in arr(&v, "shows") {
        assert_eq!(
            serde_json::to_value(d::shows_of(&c["in"])).expect("json"),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "episodes") {
        assert_eq!(
            serde_json::to_value(d::episodes_of(&c["in"], NOW)).expect("json"),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "siteOf") {
        assert_eq!(pd::site_of(s(&c["in"])), s(&c["out"]), "{}", c["in"]);
    }
}

#[test]
fn guest_posts() {
    let v = v();
    for c in arr(&v, "sites") {
        let got: Vec<Value> = gp::sites_from(arr(c, "in"))
            .into_iter()
            .map(|(domain, url, title)| json!({ "domain": domain, "url": url, "title": title }))
            .collect();
        assert_eq!(json!(got), c["out"]);
    }
    for c in arr(&v, "maxWords") {
        assert_eq!(
            gp::max_words(s(&c["in"])).map_or(Value::Null, Value::from),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in arr(&v, "checkDraft") {
        assert_eq!(
            gp::check_draft(s(&c["text"]), s(&c["site"]), c["max"].as_i64()),
            c["out"],
            "{:.60} {}",
            s(&c["text"]),
            c["site"]
        );
    }
    for c in arr(&v, "guidelines") {
        assert_eq!(
            gp::guidelines_of(s(&c["in"])),
            s(&c["out"]),
            "{:.60}",
            s(&c["in"])
        );
    }
}

/// Node's flags with today's levels: advice is a warning a person can go past; only a missing address, reply address or
/// text stops it. The wording after " · " is ours.
fn levels(flags: &Value) -> Vec<(String, String)> {
    flags
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let text = s(&f["text"]);
            let stops = [
                "Add the spokesperson's email",
                "Find their email",
                "no reply address",
                "Empty answer",
            ]
            .iter()
            .any(|x| text.contains(x));
            let head = text.split(" · ").next().unwrap_or("").to_owned();
            (if stops { "red" } else { "amber" }.to_owned(), head)
        })
        .collect()
}
fn got_levels(flags: &[Value]) -> Vec<(String, String)> {
    flags
        .iter()
        .map(|f| {
            let head = s(&f["text"]).split(" · ").next().unwrap_or("").to_owned();
            (s(&f["level"]).to_owned(), head)
        })
        .collect()
}

#[test]
fn answers_and_pitches() {
    let v = v();
    let profiles: Vec<Profile> = arr(&v, "profiles").iter().map(profile).collect();
    for c in arr(&v, "answers") {
        let pr = &profiles[c["profile"].as_u64().expect("p") as usize];
        let got = a::check_answer(s(&c["answer"]), pr, c["replyTo"].as_str());
        assert_eq!(
            got_levels(&got),
            levels(&c["out"]),
            "{:.60} profile {} reply {}",
            s(&c["answer"]),
            c["profile"],
            c["replyTo"]
        );
    }
    for c in arr(&v, "composeAnswer") {
        let pr = &profiles[c["profile"].as_u64().expect("p") as usize];
        assert_eq!(
            a::compose(s(&c["answer"]), pr, s(&c["name"])),
            s(&c["out"]),
            "{c}"
        );
    }
    let articles = arr(&v, "articles");
    for c in arr(&v, "tied") {
        assert_eq!(
            a::tied_to(articles, s(&c["opening"]))
                .cloned()
                .unwrap_or(Value::Null),
            c["out"],
            "{}",
            c["opening"]
        );
    }
    let (pitches, msgs) = (arr(&v, "pitches"), arr(&v, "msgs"));
    for c in arr(&v, "checks") {
        let pi = &pitches[c["pitch"].as_u64().expect("p") as usize];
        let m = &msgs[c["msg"].as_u64().expect("m") as usize];
        let pr = &profiles[c["profile"].as_u64().expect("p") as usize];
        assert_eq!(p::body_of(pi, pr), s(&c["body"]), "{c}");
        assert_eq!(
            got_levels(&p::checks_for(pi, m, articles, pr)),
            levels(&c["out"]),
            "pitch {} msg {} profile {}",
            c["pitch"],
            c["msg"],
            c["profile"]
        );
    }
    for c in arr(&v, "composePitch") {
        let pr = &profiles[c["profile"].as_u64().expect("p") as usize];
        assert_eq!(
            p::compose(s(&c["opening"]), s(&c["body"]), s(&c["name"]), pr),
            s(&c["out"]),
            "{c}"
        );
    }
    for c in arr(&v, "workingDays") {
        let from = chrono::DateTime::parse_from_rfc3339(s(&c["from"]))
            .expect("from")
            .timestamp_millis();
        assert_eq!(
            iso_ms(p::add_working_days(from, c["n"].as_i64().expect("n"))),
            s(&c["out"]),
            "{c}"
        );
    }
    for c in arr(&v, "keywords") {
        let pi = c["profile"].as_i64().expect("p");
        let pr = if pi < 0 {
            Profile {
                offerings: vec![],
                topics: vec![],
                ..profiles[0].clone()
            }
        } else {
            profiles[pi as usize].clone()
        };
        assert_eq!(l::keyword_for(&pr, s(&c["category"])), s(&c["out"]), "{c}");
    }
    let k = &v["constants"];
    assert_eq!(a::OPT_OUT, s(&k["OPT_OUT"]));
    assert_eq!(
        json!([
            a::ANSWER_MAX_WORDS,
            a::PITCH_MAX_WORDS,
            a::COOL_DOWN_DAYS,
            l::REVIEW_BAR
        ]),
        json!([
            k["ANSWER_MAX_WORDS"],
            k["PITCH_MAX_WORDS"],
            k["COOL_DOWN_DAYS"],
            k["REVIEW_BAR"]
        ])
    );
    let sources: Vec<Value> = g::SOURCES
        .iter()
        .map(|x| json!({ "source": x.0, "domains": x.1, "signup": x.2 }))
        .collect();
    assert_eq!(json!(sources), k["SOURCES"]);
}
