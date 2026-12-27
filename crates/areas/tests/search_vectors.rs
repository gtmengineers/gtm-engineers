//! The Search helpers give Node's answers (vectors/search.json from vectors/gen-search.mts): AI readiness, the rank
//! and AI answer parsers, the weekly plan, sitemaps, buying stages, suggestions and the Search Console window.
use gtm_areas::search::{
    self as S, readiness as R, sitemap, stage, suggest, tracking as T, weekly as W,
};
use serde_json::{Value, json};
use std::sync::LazyLock;

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../vectors/search.json")).expect("vectors")
});
fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| st(x).to_owned()).collect())
        .unwrap_or_default()
}

#[test]
fn robots_rules() {
    let r = &V["readiness"];
    let (bots, paths) = (strs(&r["bots"]), strs(&r["paths"]));
    for c in r["robots"].as_array().expect("robots") {
        let g = R::parse_robots(st(&c["text"]));
        let groups: Vec<Value> = g.iter().map(|g| json!({ "agents": g.agents, "rules": g.rules.iter().map(|x| json!({ "allow": x.allow, "path": x.path })).collect::<Vec<_>>() })).collect();
        assert_eq!(json!(groups), c["groups"], "{:?}", c["text"]);
        assert_eq!(
            json!(R::robots_sitemap_lines(st(&c["text"]))),
            c["sitemaps"]
        );
        for (i, b) in bots.iter().enumerate() {
            for (j, p) in paths.iter().enumerate() {
                assert_eq!(
                    json!(R::allowed(&g, b, p)),
                    c["allowed"][i][j],
                    "{b} {p} in {:?}",
                    c["text"]
                );
            }
        }
    }
}

#[test]
fn html_and_llms() {
    let r = &V["readiness"];
    for c in r["html"].as_array().expect("html") {
        let h = st(&c["html"]);
        let vis = R::visible_text(h);
        let (types, broken, same) = R::json_ld_types(h);
        let got = json!({
            "visible": vis, "words": R::word_count(&vis), "title": R::title_of(h), "description": R::meta(h, "description"), "og": R::meta(h, "og:title"),
            "robots": R::meta(h, "ROBOTS"), "canonical": R::canonical_of(h), "lang": R::lang_of(h), "ld": { "types": types, "broken": broken, "sameAs": same }, "profiles": R::profile_links(h),
        });
        for k in [
            "visible",
            "words",
            "title",
            "description",
            "og",
            "robots",
            "canonical",
            "lang",
            "ld",
            "profiles",
        ] {
            assert_eq!(got[k], c[k], "{k} of {}", &h[..h.len().min(60)]);
        }
    }
    for c in r["llms"].as_array().expect("llms") {
        let g = R::grade_llms(st(&c["text"]), st(&c["host"]));
        let got = json!({ "ok": g.ok, "h1": g.h1, "summary": g.summary, "sections": g.sections, "links": g.links, "offSite": g.off_site, "problems": g.problems });
        assert_eq!(got, c["out"], "{:?}", c["text"]);
    }
    for c in r["secs"].as_array().expect("secs") {
        assert_eq!(
            R::secs(c["ms"].as_f64().expect("ms")),
            st(&c["out"]),
            "{}",
            c["ms"]
        );
    }
    for c in r["clean"].as_array().expect("clean") {
        assert_eq!(R::clean_llms(st(&c["in"])), st(&c["out"]));
    }
    for c in r["keyPages"].as_array().expect("keyPages") {
        assert_eq!(
            json!(R::key_pages(
                st(&c["home"]),
                &strs(&c["urls"]),
                st(&c["html"])
            )),
            c["out"],
            "{}",
            c["html"]
        );
    }
}

fn brand_of(b: &Value) -> R::Brand {
    R::Brand {
        company: st(&b["company"]).into(),
        site: st(&b["site"]).into(),
        pitch: b["pitch"].as_str().map(str::to_owned),
        offerings: strs(&b["offerings"]),
        ..Default::default()
    }
}

#[test]
fn checklist_and_drafts() {
    let r = &V["readiness"];
    let at = st(&r["at"]);
    let brands: Vec<R::Brand> = r["skeleton"]
        .as_array()
        .expect("s")
        .iter()
        .map(|s| brand_of(&s["brand"]))
        .collect();
    for (i, c) in r["grade"].as_array().expect("grade").iter().enumerate() {
        let raw: R::Raw = serde_json::from_value(c["raw"].clone()).expect("raw");
        assert_eq!(R::grade(&raw, at), c["out"], "checklist {i}");
        let d = &r["drafts"][i];
        assert_eq!(
            R::robots_draft(&raw, None),
            st(&d["robots"]),
            "robots draft {i}"
        );
        assert_eq!(
            R::robots_draft(&raw, Some("https://x.io/sm.xml")),
            st(&d["robotsWith"]),
            "robots draft {i} with a sitemap"
        );
        for (j, b) in brands.iter().enumerate() {
            assert_eq!(
                R::json_ld_draft(&raw, b),
                st(&d["jsonld"][j]),
                "JSON-LD {i} {j}"
            );
        }
    }
    let pages: Vec<(String, Option<String>)> = r["skelPages"]
        .as_array()
        .expect("p")
        .iter()
        .map(|p| {
            (
                st(&p["url"]).to_owned(),
                p["title"].as_str().map(str::to_owned),
            )
        })
        .collect();
    for (j, b) in brands.iter().enumerate() {
        assert_eq!(R::llms_skeleton(b, &pages), st(&r["skeleton"][j]["out"]));
        assert_eq!(R::llms_prompt(b, "# skel\n"), st(&r["prompt"][j]));
    }
}

fn market(v: &Value) -> T::TMarket {
    match v {
        Value::String(c) => T::TMarket {
            country: c.clone(),
            ..Default::default()
        },
        o => T::TMarket {
            country: st(&o["country"]).into(),
            language: o["language"].as_str().map(str::to_owned),
            location: o["location"].as_str().map(str::to_owned),
        },
    }
}
fn rows(r: &[T::Row]) -> Value {
    S::norm(json!(
        r.iter()
            .map(|x| json!({ "pos": x.pos, "url": x.url }))
            .collect::<Vec<_>>()
    ))
}
fn sources(s: &[T::Source]) -> Value {
    json!(
        s.iter()
            .map(|x| json!({ "domain": x.domain, "url": x.url }))
            .collect::<Vec<_>>()
    )
}

#[test]
fn rank_and_answer_parsers() {
    let t = &V["tracking"];
    for c in t["markets"].as_array().expect("m") {
        let m = T::market_of(&market(&c["in"])).expect("known");
        let mut got = json!({ "gl": m.gl, "hl": m.hl, "loc": m.loc });
        if let Some(l) = m.location {
            got["location"] = json!(l);
        }
        // Node made every country it didn't know the US, and every language English; we don't.
        let want = match c["in"]["country"].as_str().or(c["in"].as_str()) {
            Some("Brazil") => json!({ "gl": "br", "hl": "pt", "loc": 2076 }),
            Some("Germany") => json!({ "gl": "de", "hl": "de", "loc": 2276 }),
            Some("united arab emirates") => json!({ "gl": "ae", "hl": "en", "loc": 2784 }),
            _ => c["out"].clone(),
        };
        assert_eq!(got, want, "{}", c["in"]);
    }
    for c in t["hosts"].as_array().expect("h") {
        assert_eq!(T::host_of(st(&c["in"])), st(&c["out"]), "{}", c["in"]);
        assert_eq!(
            json!(T::on_site(st(&c["in"]), "fernway.io")),
            c["on"],
            "{}",
            c["in"]
        );
    }
    let fx = |n: &str| -> Value { t["fixtures"][n].clone() };
    let crawl = |body: &Value| {
        let (ok, r, f) = T::parse_crawl4ai(body, "fernway.io");
        json!({ "ok": ok, "rows": rows(&r), "features": f.iter().map(|x| json!({ "name": x.name, "you": x.you })).collect::<Vec<_>>() })
    };
    assert_eq!(crawl(&fx("track-crawl4ai-20.json")), t["crawl20"]);
    assert_eq!(crawl(&fx("track-crawl4ai-100.json")), t["crawl100"]);
    let odd = json!({ "results": [{ "position": "2", "url": "https://www.fernway.io/x" }, { "position": 0, "url": "https://a" }, { "position": 3 }], "blocks": ["organic", "ai_overview", "featured_snippet", "local_pack", "some_new_block", "related_searches"], "ai_overview": { "sources": [{ "url": "https://blog.fernway.io/" }] }, "featured_snippet": { "url": "https://other.io" } });
    assert_eq!(crawl(&odd), t["crawlFeatures"]);
    assert_eq!(
        crawl(&json!({ "results": [], "empty_reason": "google_no_results" })),
        t["crawlEmpty"]
    );
    let (ok, r) = T::parse_anyapi(&fx("track-anyapi.json"));
    assert_eq!(json!({ "ok": ok, "rows": rows(&r) }), t["anyapi"]);
    let (ok, r, types) = T::parse_dataforseo(&fx("track-dataforseo.json"));
    assert_eq!(
        json!({ "ok": ok, "rows": rows(&r), "types": types }),
        t["dfs"]
    );
    for (f, k) in [
        ("track-chatgpt.json", "chatgpt"),
        ("track-gemini.json", "gemini"),
    ] {
        let (text, s, named) = T::parse_chatgpt(&fx(f));
        assert_eq!(
            json!({ "text": text, "sources": sources(&s), "named": named }),
            t[k],
            "{k}"
        );
    }
    for (site, k) in [("fernway.io", "aio"), ("larkfield.com", "aioOther")] {
        let a = T::parse_ai_overview(&fx("track-aioverview.json"), site);
        let mut rank = json!({ "pos": a.rank.0 });
        if let Some(u) = a.rank.1 {
            rank["url"] = json!(u);
        }
        assert_eq!(
            S::norm(
                json!({ "text": a.text, "sources": sources(&a.sources), "shown": a.shown, "rank": rank })
            ),
            t[k],
            "{k}"
        );
    }
    let brands: Vec<(String, String)> = t["brands"]
        .as_object()
        .expect("b")
        .iter()
        .map(|(d, n)| (d.clone(), st(n).to_owned()))
        .collect();
    for c in t["brandOrder"].as_array().expect("o") {
        let got: Vec<String> = T::brands_in_order(st(&c["text"]), &brands)
            .into_iter()
            .map(|f| f.name)
            .collect();
        let want: Vec<String> = c["out"]
            .as_array()
            .expect("o")
            .iter()
            .map(|f| st(&f["name"]).to_owned())
            .collect();
        assert_eq!(got, want, "{}", c["text"]);
    }
}

#[test]
fn weekly_plan() {
    let w = &V["weekly"];
    for c in w["docs"].as_array().expect("docs") {
        let got = W::plan_from("co_1", &c["doc"]).map(|p| {
            let mut brands = serde_json::Map::new();
            for (d, n) in &p.brands {
                brands.insert(d.clone(), json!(n));
            }
            json!({
                "companyId": p.company_id, "site": p.site, "company": p.company, "market": { "country": p.market.country, "language": p.market.language },
                "marketKey": p.market_key, "keywords": p.keywords, "prompts": p.prompts.iter().map(|(id, t)| json!({ "id": id, "text": t })).collect::<Vec<_>>(), "brands": brands, "engines": p.engines,
            })
        });
        let mut want = c["out"].clone();
        // No country set: Node checked the US in English; now nothing is assumed.
        if want.is_object() && c["doc"]["context"]["country"].is_null() {
            want["market"] = json!({ "country": "", "language": "" });
            want["marketKey"] = json!("");
        }
        assert_eq!(got.unwrap_or(Value::Null), want, "{}", c["doc"]);
    }
    for c in w["weeks"].as_array().expect("weeks") {
        let d: chrono::DateTime<chrono::Utc> = st(&c["in"]).parse().expect("date");
        assert_eq!(W::week_of(d), st(&c["out"]));
    }
    for c in w["brandNames"].as_array().expect("names") {
        assert_eq!(W::brand_name(st(&c["in"])), st(&c["out"]), "{}", c["in"]);
    }
}

#[test]
fn sitemaps_stages_suggestions_windows() {
    for c in V["sitemaps"].as_array().expect("sm") {
        let (kind, locs) = sitemap::parse_sitemap(st(&c["in"]));
        assert_eq!(
            json!({ "kind": kind, "locs": locs }),
            c["out"],
            "{:?}",
            c["in"]
        );
    }
    for c in V["stages"].as_array().expect("stages") {
        assert_eq!(
            stage::stage_of(st(&c["k"]), &strs(&c["intents"]), st(&c["kind"])),
            st(&c["out"]),
            "{}",
            c["k"]
        );
    }
    for c in V["sellers"].as_array().expect("sellers") {
        assert_eq!(
            stage::seller_kind(st(&c["pitch"]), &strs(&c["offerings"])),
            st(&c["out"])
        );
    }
    for c in V["suggest"].as_array().expect("suggest") {
        let i: suggest::Input = serde_json::from_value(c["in"].clone()).expect("input");
        assert_eq!(
            S::to_json(&suggest::suggest_prompts(&i, 25, 2026)),
            c["prompts"],
            "prompts for {}",
            c["in"]["site"]
        );
        assert_eq!(
            S::to_json(&suggest::keyword_starters(&i, 3)),
            c["starters"],
            "starters for {}",
            c["in"]["site"]
        );
    }
    for c in V["windows"].as_array().expect("windows") {
        let now: chrono::DateTime<chrono::Utc> = st(&c["now"]).parse().expect("now");
        let w =
            S::gsc_report::gsc_window(c["days"].as_i64().expect("days"), now, c["last"].as_str());
        let got = json!({ "days": w.days, "start": w.start, "end": w.end, "bStart": w.b_start, "bEnd": w.b_end, "partialEnd": w.partial_end });
        assert_eq!(got, c["out"], "{}", c["now"]);
    }
}
