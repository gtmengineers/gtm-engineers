//! `lib/lp-ads.ts`: ads → pages. Each ad points at one version of a landing page; the tracked link carries `?v=` and
//! the utm tags. Ads, pages and landings are `serde_json::Value` objects shaped like the TS types.
use crate::lp::js;
use crate::proof::{WS, re};
use crate::versions::resolve;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
use url::Url;

/// (id, label, utm_medium) of every ad platform; the last is the catch-all.
pub const PLATFORMS: [(&str, &str, &str); 6] = [
    ("linkedin", "LinkedIn", "paid_social"),
    ("google", "Google", "cpc"),
    ("meta", "Meta", "paid_social"),
    ("x", "X", "paid_social"),
    ("reddit", "Reddit", "paid_social"),
    ("other", "Other", "paid"),
];

static ONE: LazyLock<Regex> = LazyLock::new(|| re(&format!("(?-u:\\b)1[{WS}]*:[{WS}]*1(?-u:\\b)")));
static FEW: LazyLock<Regex> =
    LazyLock::new(|| re(&format!("(?-u:\\b)1[{WS}]*:[{WS}]*(?i:few)(?-u:\\b)")));
static NON_W: LazyLock<Regex> = LazyLock::new(|| re(&format!("[^A-Za-z0-9_{WS}-]")));
static SPACES: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{WS}_]+")));
static DASHES: LazyLock<Regex> = LazyLock::new(|| re("-+"));
/// A utm-safe slug (at most 40 UTF-16 units; "ad" when empty).
pub fn slug(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let a = ONE.replace_all(s, "1to1");
    let b = FEW.replace_all(&a, "1tofew");
    let c: String = b.to_lowercase().nfkd().collect();
    let d = NON_W.replace_all(&c, "");
    let e = SPACES.replace_all(&d, "-");
    let f = DASHES.replace_all(&e, "-");
    let g = f.strip_prefix('-').unwrap_or(&f);
    let g = g.strip_suffix('-').unwrap_or(g);
    let out = js::cut(g, 40);
    if out.is_empty() { "ad".into() } else { out }
}
/// A utm_campaign not used by another ad on the page. `ads`: `[{ id, campaign }]`.
pub fn free_campaign(want: &str, ads: &Value, self_id: Option<&str>) -> String {
    let base = slug(want);
    let mut c = base.clone();
    let list = ads.as_array().cloned().unwrap_or_default();
    let mut i = 2;
    while list
        .iter()
        .any(|a| self_id.is_none_or(|s| a["id"] != s) && a["campaign"] == c.as_str())
    {
        c = format!("{base}-{i}");
        i += 1;
    }
    c
}
fn set_param(u: &mut Url, k: &str, v: &str) {
    let mut pairs: Vec<(String, String)> = u.query_pairs().into_owned().collect();
    match pairs.iter().position(|(x, _)| x == k) {
        Some(i) => {
            pairs[i].1 = v.into();
            let mut n = 0;
            pairs.retain(|(x, _)| {
                if x == k {
                    n += 1;
                    n == 1
                } else {
                    true
                }
            });
        }
        None => pairs.push((k.into(), v.into())),
    }
    u.query_pairs_mut().clear().extend_pairs(pairs);
}
fn get_param(u: &Url, k: &str) -> Option<String> {
    u.query_pairs()
        .find(|(x, _)| x == k)
        .map(|(_, v)| v.into_owned())
}
/// The link to put in the ad. `ad`: `{ platform, campaign, content?, versionId }`.
pub fn tracked_link(page_url: &str, ad: &Value) -> String {
    let Ok(mut u) = Url::parse(page_url) else {
        return page_url.to_string();
    };
    let vid = js::s(&ad["versionId"]);
    if !vid.is_empty() && vid != "base" {
        set_param(&mut u, "v", &vid);
    }
    let p = PLATFORMS
        .iter()
        .find(|x| ad["platform"] == x.0)
        .unwrap_or(&PLATFORMS[PLATFORMS.len() - 1]);
    set_param(&mut u, "utm_source", p.0);
    set_param(&mut u, "utm_medium", p.2);
    set_param(&mut u, "utm_campaign", &js::s(&ad["campaign"]));
    if js::truthy(&ad["content"]) {
        set_param(&mut u, "utm_content", &js::s(&ad["content"]));
    }
    u.to_string()
}
/// What a tracked link carries: `{ version?, utm: { source?, campaign? } }`.
pub fn read_link(link: &str) -> Value {
    let Ok(u) = Url::parse(link) else {
        return json!({ "utm": {} });
    };
    let mut utm = serde_json::Map::new();
    if let Some(s) = get_param(&u, "utm_source") {
        utm.insert("source".into(), json!(s));
    }
    if let Some(s) = get_param(&u, "utm_campaign") {
        utm.insert("campaign".into(), json!(s));
    }
    let mut o = serde_json::Map::new();
    if let Some(v) = get_param(&u, "v") {
        o.insert("version".into(), json!(v));
    }
    o.insert("utm".into(), Value::Object(utm));
    Value::Object(o)
}
/// Which version a click on this link lands on for a visitor outside the holdout.
pub fn lands_on(page: &Value, link: &str) -> String {
    let r = read_link(link);
    js::s(
        &resolve(
            page,
            &json!({ "version": r["version"], "utm": r["utm"] }),
            &json!({ "fill": false }),
        )["versionId"],
    )
}
/// Problems with an ad's link, in plain words (empty = it lands where it should).
pub fn link_problems(page: &Value, ad: &Value, link: &str) -> Vec<String> {
    let mut out = Vec::new();
    if js::truthy(&page["status"]) && page["status"] != "live" {
        out.push("Page isn't live yet".into());
    }
    let vs = page["versions"].as_array().cloned().unwrap_or_default();
    let v = vs.iter().find(|x| x["id"] == ad["versionId"]);
    if ad["versionId"] != "base" && v.is_none() {
        out.push("That version was deleted · goes to Base".into());
    } else {
        let at = lands_on(page, link);
        let name = if at == "base" {
            "Base".into()
        } else {
            vs.iter()
                .find(|x| x["id"] == at.as_str())
                .map_or("another version".into(), |x| js::s(&x["name"]))
        };
        if v.is_some_and(|v| v["status"] != "ready") {
            out.push(format!(
                "Version is a draft · lands on {name} until it's ready"
            ));
        } else if ad["versionId"] != at.as_str() {
            out.push(format!("Lands on {name}"));
        }
    }
    out
}
/// An audience that catches this ad's clicks even without ?v (its utm_campaign).
pub fn ad_audience(ad: &Value) -> Value {
    json!({ "match": "any", "rules": [{ "field": "utm_campaign", "values": [ad["campaign"]] }] })
}
/// Does a version's own audience already catch this ad by its utm?
pub fn utm_catches(v: &Value, ad: &Value) -> bool {
    fn walk(a: &Value, ad: &Value) -> bool {
        a["rules"].as_array().into_iter().flatten().any(|r| {
            if r.get("rules").is_some() {
                return walk(r, ad);
            }
            let vals = r["values"].as_array().cloned().unwrap_or_default();
            let any = |k: &str| {
                vals.iter()
                    .any(|x| js::s(x).to_lowercase() == js::s(&ad[k]))
            };
            (r["field"] == "utm_campaign" && any("campaign"))
                || (r["field"] == "utm_source" && a["match"] == "any" && any("platform"))
        })
    }
    walk(&v["audience"], ad)
}
/// Click-through rate, once there are at least 100 impressions.
pub fn ctr_of(a: &Value) -> Option<f64> {
    let im = js::number(&a["impressions"]);
    if js::truthy(&a["impressions"]) && im >= 100. && !a["clicks"].is_null() {
        Some(js::number(&a["clicks"]) / im)
    } else {
        None
    }
}

// ---- one landing link per ad ------------------------------------------------------------------------------------------------------
fn path_of(u: &Url) -> String {
    let p = u.path().trim_end_matches('/');
    if p.is_empty() { "/".into() } else { p.into() }
}
fn host_of(u: &Url) -> String {
    match (u.host_str(), u.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.into(),
        _ => String::new(),
    }
}
/// Which page and version a landing link names: `{ kind: "none" | "page" | "company" | "url", … }`.
pub fn read_landing(url: Option<&str>, pages: &Value) -> Value {
    let s = js::trim(url.unwrap_or("")).to_string();
    if s.is_empty() {
        return json!({ "kind": "none" });
    }
    let Ok(u) = Url::parse(&s) else {
        return json!({ "kind": "url", "url": s });
    };
    for p in pages.as_array().into_iter().flatten() {
        let Ok(pu) = Url::parse(&js::s(&p["url"])) else {
            continue;
        };
        if host_of(&pu) != host_of(&u) || path_of(&pu) != path_of(&u) {
            continue;
        }
        if get_param(&u, "a").is_some_and(|a| !a.is_empty()) {
            return json!({ "kind": "company", "pageId": p["id"] });
        }
        let v = get_param(&u, "v").unwrap_or_default();
        if v.is_empty() {
            return json!({ "kind": "page", "pageId": p["id"], "versionId": "base" });
        }
        return if p["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|x| x["id"] == v.as_str())
        {
            json!({ "kind": "page", "pageId": p["id"], "versionId": v })
        } else {
            json!({ "kind": "page", "pageId": p["id"], "versionId": v, "gone": true })
        };
    }
    json!({ "kind": "url", "url": s })
}
/// Short warnings for a landing (empty = fine).
pub fn landing_warnings(l: &Value, pages: &Value) -> Vec<String> {
    if l["kind"] == "none" {
        return vec!["No landing page".into()];
    }
    if l["kind"] == "url" {
        return vec![];
    }
    let Some(p) = pages
        .as_array()
        .and_then(|a| a.iter().find(|x| x["id"] == l["pageId"]))
    else {
        return vec!["That page was deleted".into()];
    };
    let mut out = Vec::new();
    if p["status"] != "live" {
        out.push("Page not published".into());
    }
    if l["kind"] == "page" && js::truthy(&l["gone"]) {
        out.push("That version was deleted".into());
    } else if l["kind"] == "page"
        && l["versionId"] != "base"
        && p["versions"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["id"] == l["versionId"]))
            .is_none_or(|v| v["status"] != "ready")
    {
        out.push("Lands on a draft".into());
    }
    out
}
/// The industries a version's audience names (any depth).
pub fn industries_of(a: Option<&Value>) -> Vec<String> {
    fn walk(x: &Value, out: &mut Vec<String>) {
        for r in x["rules"].as_array().into_iter().flatten() {
            if r.get("rules").is_some() {
                walk(r, out);
            } else if r["field"] == "industry" {
                out.extend(r["values"].as_array().into_iter().flatten().map(js::s));
            }
        }
    }
    let mut out = Vec::new();
    if let Some(a) = a.filter(|a| !a.is_null()) {
        walk(a, &mut out);
    }
    js::uniq(out)
}
/// The ready version whose audience is this industry, else "base". `p`: `{ versions: [{ id, status, industries }] }`.
pub fn version_for_industry(p: &Value, industry: Option<&str>) -> String {
    let want = js::trim(industry.unwrap_or("")).to_lowercase();
    if want.is_empty() {
        return "base".into();
    }
    p["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| {
            v["status"] == "ready"
                && v["industries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|i| js::s(i).to_lowercase() == want)
        })
        .map_or("base".into(), |v| js::s(&v["id"]))
}
/// The link an ABM campaign uses: the page (+ ?v= or the company's ?a= token) + LinkedIn utm tags. `c`: `{ name, id }`.
pub fn campaign_link(page_url: &str, version_id: &str, c: &Value, token: Option<&str>) -> String {
    let mut url = page_url.to_string();
    if let Some(t) = token.filter(|t| version_id == "company" && !t.is_empty())
        && let Ok(mut u) = Url::parse(page_url)
    {
        set_param(&mut u, "a", t);
        url = u.to_string();
    }
    tracked_link(
        &url,
        &json!({ "platform": "linkedin", "campaign": slug(&js::s(&c["name"])), "content": c["id"], "versionId": if version_id == "company" { "base" } else { version_id } }),
    )
}
