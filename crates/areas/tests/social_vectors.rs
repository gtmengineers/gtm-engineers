//! Social, Write, Swipe and Infographics helpers give Node's answers (vectors/social.json from vectors/gen-social.mts).
use gtm_areas::write::format::{self as F, Source, WriteIn};
use serde_json::{Value, json};
use std::sync::LazyLock;

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../vectors/social.json")).expect("vectors")
});
fn all(k: &str) -> &'static [Value] {
    V[k].as_array().expect(k)
}
fn src(v: &Value) -> Option<Source> {
    (!v.is_null()).then(|| Source::from_json(v))
}

#[test]
fn skills_and_prompts() {
    let ids = gtm_areas::write::skills::ids();
    assert_eq!(ids.len(), 17);
    for (id, text) in V["skillText"].as_object().expect("skills") {
        assert_eq!(
            gtm_areas::write::skills::skill_text(id),
            text.as_str().expect("t"),
            "{id}"
        );
    }
    for c in all("prompts") {
        let i = &c["i"];
        let w = WriteIn {
            company: "c".into(),
            user: None,
            format: i["format"].as_str().expect("f").into(),
            source: Source::from_json(&i["source"]),
            account: i["account"].as_str().map(str::to_owned),
            extra: i["extra"].as_str().map(str::to_owned),
            edit: false,
        };
        assert_eq!(
            F::prompt_for(&w, c["voice"].as_str().expect("v")),
            c["out"].as_str().expect("out"),
            "{i}"
        );
    }
}

#[test]
fn checks() {
    for c in all("checks") {
        let s = src(&c["src"]);
        let got = F::check_format(c["f"].as_str().expect("f"), &c["o"], s.as_ref());
        assert_eq!(json!(got), c["out"], "{} {}", c["f"], c["o"]);
    }
    for c in all("tells") {
        assert_eq!(
            json!(F::tells(c["in"].as_str().expect("in"))),
            c["out"],
            "{}",
            c["in"]
        );
    }
    for c in all("shared") {
        let got = F::shared_run(c["a"].as_str().expect("a"), c["b"].as_str().expect("b"), 6);
        assert_eq!(json!(got), c["out"], "{}", c["a"]);
    }
}

#[test]
fn comments_and_trending() {
    use gtm_areas::social::{comments as C, trending as T};
    let now = V["now"].as_f64().expect("now");
    let got: Vec<Value> = C::choose(V["choose"]["rows"].as_array().expect("rows"), 40, now)
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(json!(got), V["choose"]["out"]);
    let posts = all("posts");
    for c in all("keep") {
        assert_eq!(
            json!(C::keep_picks(&c["raw"], posts)),
            c["out"],
            "{}",
            c["raw"]
        );
    }
    let x_in = json!({ "output": { "posts": [{ "id": 1, "text": "hi", "authorName": "Ana", "authorUsername": "ana", "authorFollowers": "900", "likeCount": 3, "replyCount": 1, "retweetCount": 2, "quoteCount": 1, "bookmarkCount": 4, "createdUtc": 1765000000, "media": [{ "type": "video", "url": "https://v" }] }, { "id": 2, "isReply": true }, { "text": "no id" }, { "id": "3", "text": null, "media": [{ "type": "photo", "mediaUrl": "https://p" }] }, { "id": "4", "authorFollowers": null, "likeCount": "x", "media": [] }] } });
    assert_eq!(json!(T::from_x(&x_in, "GTM")), V["fromX"]);
    assert_eq!(
        json!(T::from_x(&json!({ "posts": [{ "id": "9" }] }), "t")),
        V["fromXflat"]
    );
    let li = json!({ "elements": [{ "id": "1", "content": "post", "author": { "name": "Raj", "publicIdentifier": "raj", "info": "i".repeat(130) }, "linkedinUrl": "https://li/1", "postImages": [{ "url": "https://a" }, { "url": "https://b" }], "postedAt": { "date": "2026-12-17T10:00:00Z" }, "engagement": { "likes": 4, "comments": "2", "shares": 1 } }, { "id": "2" }, { "id": "3", "content": "x", "postImages": [{}] }, { "id": "4", "content": "y", "postImages": [{ "url": "" }] }] });
    assert_eq!(json!(T::from_linkedin(&li, "GTM")), V["fromLinkedIn"]);
    assert_eq!(
        json!(T::from_linkedin(
            &json!({ "output": { "elements": [{ "id": "5", "content": "z" }] } }),
            "t"
        )),
        V["fromLinkedInOut"]
    );
}

#[test]
fn publish_helpers() {
    use gtm_areas::social::publish as P;
    for c in all("escape") {
        assert_eq!(
            P::escape_little_text(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out")
        );
    }
    for c in all("plain") {
        assert_eq!(
            P::plain(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
    for c in all("authors") {
        let conns: Vec<P::LiConn> = c["a"]["conns"]
            .as_array()
            .expect("conns")
            .iter()
            .map(|x| P::LiConn {
                person: x["person"].as_str().unwrap_or("").into(),
                user: x["user"].as_str().unwrap_or("").into(),
                name: x["name"].as_str().unwrap_or("").into(),
                status: x["status"].as_str().unwrap_or("").into(),
                account_id: x["account_id"].as_str().map(str::to_owned),
                account_info: x["account_info"].clone(),
                prefs: x["prefs"].clone(),
            })
            .collect();
        let name_of = |p: &str| (p == "known").then(|| "Kim".to_owned());
        let got = match P::author_for(
            c["p"]["account"].as_str().expect("a"),
            &conns,
            c["a"]["postAs"].as_str(),
            &name_of,
        ) {
            Ok((urn, name, i)) => json!({ "urn": urn, "name": name, "person": conns[i].person }),
            Err(e) => json!({ "error": e }),
        };
        assert_eq!(got, c["out"], "{}", c["p"]);
    }
    let now: chrono::DateTime<chrono::Utc> =
        V["outNow"].as_str().expect("now").parse().expect("date");
    for c in all("outcomes") {
        let o = &c["o"];
        let s = |k: &str| o[k].as_str().map(str::to_owned);
        let out = P::Outcome {
            post_id: s("postId").expect("id"),
            ok: o["ok"] == true,
            urn: s("urn"),
            url: s("url"),
            as_name: s("as").unwrap_or_default(),
            as_urn: None,
            note: s("note"),
            reason: s("reason").unwrap_or_default(),
            raw: None,
            refused: None,
        };
        let mut doc = c["doc"].clone();
        assert_eq!(
            P::apply_outcome(&mut doc, &out, now),
            c["changed"] == true,
            "{o}"
        );
        assert_eq!(doc, c["after"], "{o}");
    }
}

#[test]
fn swipe_helpers() {
    use gtm_areas::swipe as S;
    for c in all("ruleTags") {
        let i = &c["in"];
        let s = |k: &str| i[k].as_str().map(str::to_owned);
        let t = S::rule_tags(&S::TagInput {
            url: s("url").unwrap_or_default(),
            title: s("title").unwrap_or_default(),
            text: s("text"),
            desc: s("desc"),
            hint: s("hint"),
        });
        assert_eq!(
            json!({ "type": t.kind, "tags": t.tags, "why": t.why, "platform": t.platform }),
            c["out"],
            "{i}"
        );
    }
    for c in all("clean") {
        let got = match S::clean_input(&c["in"]) {
            Ok(v) => json!({ "ok": true, "v": v }),
            Err(why) => json!({ "ok": false, "why": why }),
        };
        assert_eq!(got, c["out"], "{}", c["in"]);
    }
    for c in all("guess") {
        assert_eq!(
            S::guess_type(
                c["u"].as_str().expect("u"),
                c["im"].as_str(),
                c["t"].as_str()
            ),
            c["out"].as_str().expect("o"),
            "{c}"
        );
    }
    for c in all("platform") {
        assert_eq!(
            S::platform_of(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("o")
        );
    }
    for c in all("why") {
        let tags: Vec<String> = serde_json::from_value(c["in"].clone()).expect("tags");
        assert_eq!(S::why_from_tags(&tags), c["out"].as_str().expect("o"));
    }
}

#[test]
fn infographic_prompts_and_pdf() {
    use base64::Engine;
    use gtm_areas::infographics::{
        Brand, engine as E,
        illustrate::{self as I, Style},
        pdf_from_jpegs,
    };
    let who = |w: &Value| E::Who {
        name: w["name"].as_str().unwrap_or("").into(),
        site: w["site"].as_str().map(str::to_owned),
    };
    for c in all("wordsOn") {
        assert_eq!(
            json!(E::words_on(
                &c["p"],
                c["n"].as_u64().expect("n") as usize,
                &who(&c["w"])
            )),
            c["out"],
            "{c}"
        );
    }
    for c in all("makePrompt") {
        let i = &c["in"];
        let look = E::LookIn::from_json(&i["look"]);
        let brand = Brand::from_json(&i["brand"]);
        let w = who(&i["w"]);
        let p = E::PicIn {
            look: &look,
            brand: &brand,
            w: &w,
            plan: &i["plan"],
            n: i["n"].as_u64().expect("n") as usize,
            has_example: i["hasExample"] == true,
            anchor: i["anchor"] == true,
        };
        assert_eq!(E::make_prompt(&p), c["out"].as_str().expect("out"), "{i}");
    }
    for c in all("buildPrompt") {
        let i = &c["in"];
        let words: Vec<String> = serde_json::from_value(i["words"].clone()).expect("w");
        let palette: Vec<String> = serde_json::from_value(i["palette"].clone()).expect("p");
        let st = &i["style"];
        let style = Style {
            name: st["name"].as_str().unwrap_or("").into(),
            hint: st["hint"].as_str().unwrap_or("").into(),
            font: st["font"].as_str().unwrap_or("").into(),
            hand: st["hand"].as_str().unwrap_or("").into(),
        };
        let brand = Brand::from_json(&i["brand"]);
        let template = (
            i["template"]["name"].as_str().unwrap_or("").to_owned(),
            i["template"]["hint"].as_str().unwrap_or("").to_owned(),
        );
        let sl = &i["slide"];
        let p = I::PromptIn {
            words: &words,
            palette: &palette,
            style: &style,
            brand: &brand,
            template: &template,
            mode: i["mode"].as_str().expect("mode"),
            ref_count: i["refCount"].as_u64().unwrap_or(0) as usize,
            slide: (!sl.is_null()).then(|| {
                (
                    sl["n"].as_u64().unwrap_or(0) as usize,
                    sl["of"].as_u64().unwrap_or(0) as usize,
                    sl["role"].as_str().unwrap_or(""),
                    sl["anchor"] == true,
                )
            }),
            fix: i["fix"].as_str(),
        };
        assert_eq!(I::build_prompt(&p), c["out"].as_str().expect("out"), "{i}");
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    let pdf = &V["pdf"];
    let jpgs: Vec<Vec<u8>> = pdf["jpgs"]
        .as_array()
        .expect("j")
        .iter()
        .map(|j| b64.decode(j.as_str().expect("s")).expect("b64"))
        .collect();
    assert_eq!(
        b64.encode(pdf_from_jpegs(&jpgs, 1080, 1080)),
        pdf["out"].as_str().expect("out")
    );
}
