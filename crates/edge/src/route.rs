//! The pure part of gtm-pages (no Cloudflare types, so it is tested on the host): the audience routing map
//! (Node `lib/lp-edge-route.ts`: pickEdge, edgeMatch, fnvBucket, usesCountry, isMoved), the input checks and the
//! after-form page rewrites, all with the TypeScript Worker's exact answers.

use regex_lite::{NoExpand, Regex};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

pub const NOT_FOUND: &str = "<!doctype html><title>Not found</title><p style=\"font:16px system-ui;padding:40px\">This page isn’t here.</p>";
const THANKS: &str = "<section id=\"form\"><div class=\"w\"><div class=\"fcard\"><h2>Thanks, we’ve got it</h2><div class=\"ok\">We’ll be in touch shortly.</div></div></div></section>";

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|_| Regex::new("$^").unwrap_or_else(|_| unreachable!()))
}
static HOST: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$"));
static SLUG: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z0-9-]{1,80}$"));
static TOKEN: LazyLock<Regex> = LazyLock::new(|| re(r"^[\w-]{6,40}\.[\w-]{6,40}$"));
static VERSION: LazyLock<Regex> = LazyLock::new(|| re(r"^[\w-]{1,60}$"));
static FILE: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z0-9]{1,40}$|^default$"));
static MOVED: LazyLock<Regex> = LazyLock::new(|| re(r"^/[a-z0-9/-]{1,200}$"));
static VIA: LazyLock<Regex> = LazyLock::new(|| re(r"^/lp-site/([a-z0-9.-]{3,253})(/.*)?$"));
static EBOOK: LazyLock<Regex> = LazyLock::new(|| re(r"^/a/[\w-]{4,40}/[\w-]{2,40}$"));
static COOKIE: LazyLock<Regex> = LazyLock::new(|| re(r"(?:^|;\s*)lpvid=([\w-]{6,40})"));
static COUNTRY: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z]{2}$"));
static SENT_BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r#"(?s)<template id="lp-sent">(.*?)</template>"#));
static FORM_BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<!--lp-form-->.*?<!--/lp-form-->"));

pub fn ok_host(h: &str) -> bool {
    HOST.is_match(h)
}
pub fn ok_slug(s: &str) -> bool {
    SLUG.is_match(s)
}
pub fn ok_token(t: &str) -> bool {
    TOKEN.is_match(t)
}
pub fn ok_version(v: &str) -> bool {
    VERSION.is_match(v) && v != "base"
}
pub fn ok_file(f: &str) -> bool {
    FILE.is_match(f)
}
/// `/lp-site/<host>/<rest>` on the pages host: (host, rest or "/").
pub fn via(path: &str) -> Option<(String, String)> {
    let c = VIA.captures(path)?;
    Some((c[1].to_owned(), c.get(2).map_or("/", |m| m.as_str()).to_owned()))
}
pub fn is_ebook(path: &str) -> bool {
    EBOOK.is_match(path)
}
pub fn cookie_id(cookie: &str) -> Option<String> {
    COOKIE.captures(cookie).map(|c| c[1].to_owned())
}
/// cf-ipcountry as the Worker trusts it: two capitals, not XX.
pub fn country_of(cc: &str) -> Option<String> {
    let cc = cc.trim();
    (COUNTRY.is_match(cc) && cc != "XX").then(|| cc.to_owned())
}

/// sha256 hex, first 40 characters (names a company page's file from its link token).
pub fn sha40(s: &str) -> String {
    let d = Sha256::digest(s.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect::<String>()[..40].to_owned()
}

/// JS `String(x ?? "")` for the values a routing map holds.
pub fn js_str(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e21 => format!("{}", f as i64),
            Some(f) => f.to_string(),
            None => n.to_string(),
        },
        Value::Array(a) => a.iter().map(js_str).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
fn norm(v: &str) -> String {
    v.trim().to_lowercase()
}
fn country(v: &str) -> String {
    let n = norm(v);
    let a = match n.as_str() {
        "us" | "usa" => "united states",
        "uk" | "gb" => "united kingdom",
        "in" => "india",
        "de" => "germany",
        "fr" => "france",
        "ca" => "canada",
        "au" => "australia",
        "sg" => "singapore",
        "nl" => "netherlands",
        "ie" => "ireland",
        _ => return n,
    };
    a.to_owned()
}

/// fnv1a over UTF-16 code units (JS `charCodeAt`), % 100.
pub fn fnv_bucket(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for u in s.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(0x0100_0193);
    }
    h % 100
}

#[derive(Default, Clone, Debug)]
pub struct Visit {
    pub v: Option<String>,
    pub utm_source: Option<String>,
    pub utm_campaign: Option<String>,
    pub country: Option<String>,
    pub cookie_id: Option<String>,
}

fn hit(c: &Value, f: &Visit) -> bool {
    let vals: Vec<String> = c["values"]
        .as_array()
        .map(|a| a.iter().map(|x| norm(&js_str(x))).filter(|x| !x.is_empty()).collect())
        .unwrap_or_default();
    fn has(x: &Option<String>) -> Option<&str> {
        x.as_deref().filter(|s| !s.is_empty())
    }
    match c["field"].as_str() {
        Some("utm_source") => has(&f.utm_source).is_some_and(|s| vals.contains(&norm(s))),
        Some("utm_campaign") => has(&f.utm_campaign).is_some_and(|s| vals.contains(&norm(s))),
        Some("country") => {
            let k = country(f.country.as_deref().unwrap_or(""));
            !k.is_empty() && vals.iter().any(|x| country(x) == k)
        }
        // industry, size, title, list, tier, stage: account facts the edge doesn't have
        _ => false,
    }
}
pub fn edge_match(a: &Value, f: &Visit) -> bool {
    let Some(rules) = a["rules"].as_array().filter(|r| !r.is_empty()) else {
        return false;
    };
    let hits: Vec<bool> = rules
        .iter()
        .map(|r| if r["rules"].is_array() { edge_match(r, f) } else { hit(r, f) })
        .collect();
    if a["match"] == "any" { hits.iter().any(|h| *h) } else { hits.iter().all(|h| *h) }
}

#[derive(Debug, PartialEq)]
pub struct Pick {
    pub file: String,
    pub version_id: String,
    pub holdout: bool,
    pub would_be: Option<String>,
    pub uses_cookie: bool,
}
fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(f64::NAN)
}
/// The file a request gets (JS `undefined` file names stay "undefined", as the Worker's template string made them).
pub fn pick_edge(r: &Value, f: &Visit) -> Pick {
    let versions = r["versions"].as_array().cloned().unwrap_or_default();
    let forced = f
        .v
        .as_deref()
        .filter(|v| !v.is_empty())
        .and_then(|v| versions.iter().find(|x| x["id"].as_str() == Some(v)));
    let Some(m) = forced.or_else(|| versions.iter().find(|x| edge_match(&x["audience"], f))) else {
        return Pick { file: "default".into(), version_id: "base".into(), holdout: false, would_be: None, uses_cookie: false };
    };
    let name = |v: &Value| if v.is_null() { "undefined".to_owned() } else { js_str(v) };
    let holdout = num(&r["holdout"]);
    let uses_cookie = holdout > 0.0;
    let page_id = name(&r["pageId"]);
    if uses_cookie
        && let Some(c) = f.cookie_id.as_deref().filter(|c| !c.is_empty())
        && f64::from(fnv_bucket(&format!("{c}:{page_id}"))) < holdout
    {
        return Pick { file: name(&m["held"]), version_id: "base".into(), holdout: true, would_be: Some(name(&m["id"])), uses_cookie };
    }
    Pick { file: name(&m["file"]), version_id: name(&m["id"]), holdout: false, would_be: None, uses_cookie }
}
/// Does any version use the visitor's country (then even base answers can't sit in a shared cache)?
pub fn uses_country(r: &Value) -> bool {
    let auds: Vec<Value> = r["versions"].as_array().map(|a| a.iter().map(|v| v["audience"].clone()).collect()).unwrap_or_default();
    serde_json::to_string(&auds).unwrap_or_default().contains("\"country\"")
}

/// A routing map file: Some(Ok(routes)) or Some(Err(moved to)), None when it isn't one (a bad map serves the base).
pub fn parse_routes(text: &str) -> Option<Result<Value, String>> {
    let j: Value = serde_json::from_str(text).ok()?;
    if j["v"] == 1 && j["versions"].is_array() {
        return Some(Ok(j));
    }
    let to = j["moved"].as_str().filter(|m| MOVED.is_match(m))?;
    Some(Err(to.to_owned()))
}

/// After a form: the thank-you (or the ebook's own block), or the error line.
pub fn after_form(mut page: String, sent: bool, error: bool) -> String {
    let has_form = page.contains("<!--lp-form-->");
    let block = SENT_BLOCK.captures(&page).map(|c| c[1].to_owned());
    if sent && let Some(b) = block.filter(|_| has_form) {
        page = FORM_BLOCK.replace(&page, NoExpand(&b)).into_owned();
    } else if sent {
        page = if has_form {
            FORM_BLOCK.replace(&page, NoExpand(THANKS)).into_owned()
        } else {
            page.replacen("<main>", "<main><div class=\"w ok\" style=\"margin-top:20px\">Thanks, we’ve got it. We’ll be in touch shortly.</div>", 1)
        };
    }
    if error {
        page = page.replacen(
            "<!--lp-form-->",
            "<div class=\"w\" style=\"color:#b42318;padding-top:24px\">That didn’t go through. Please try again.</div><!--lp-form-->",
            1,
        );
    }
    page
}

/// JS `encodeURIComponent`.
pub fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}
/// JS `str.slice(0, n)` (UTF-16 units; a split surrogate pair is dropped rather than kept half).
pub fn slice16(s: &str, n: usize) -> &str {
    let mut used = 0;
    for (i, c) in s.char_indices() {
        used += c.len_utf16();
        if used > n {
            return &s[..i];
        }
    }
    s
}
/// The first path segment after trimming slashes (JS `pathname.replace(/^\/+|\/+$/g, "").split("/")[0]`).
pub fn slug_of(path: &str) -> &str {
    path.trim_matches('/').split('/').next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn routes() -> Value {
        json!({ "v": 1, "pageId": "pg_1", "stamp": "s", "holdout": 20, "versions": [
            { "id": "ver_a", "file": "va", "held": "ha", "audience": { "match": "all", "rules": [{ "field": "utm_source", "values": ["LinkedIn"] }] } },
            { "id": "ver_b", "file": "vb", "held": "hb", "audience": { "match": "any", "rules": [{ "field": "industry", "values": ["x"] }, { "match": "all", "rules": [{ "field": "country", "values": ["usa"] }] }] } },
        ] })
    }

    #[test]
    fn fnv_matches_node() {
        // Values from Node's fnvBucket (lib/lp-edge-route.ts), incl. a surrogate pair.
        let got: Vec<u32> = ["", "abc:pg_1", "AbCdEf12:page_xyz", "é😀:p"].iter().map(|s| fnv_bucket(s)).collect();
        assert_eq!(got, [61, 62, 18, 35]);
    }
    #[test]
    fn picks() {
        let r = routes();
        let p = pick_edge(&r, &Visit { utm_source: Some(" linkedin ".into()), ..Default::default() });
        assert_eq!((p.file.as_str(), p.uses_cookie), ("va", true));
        let p = pick_edge(&r, &Visit { country: Some("US".into()), ..Default::default() });
        assert_eq!(p.file, "vb");
        let p = pick_edge(&r, &Visit { v: Some("ver_b".into()), utm_source: Some("linkedin".into()), ..Default::default() });
        assert_eq!(p.file, "vb", "?v forces");
        let p = pick_edge(&r, &Visit::default());
        assert_eq!((p.file.as_str(), p.version_id.as_str(), p.uses_cookie), ("default", "base", false));
        assert!(uses_country(&r));
    }
    #[test]
    fn checks_and_rewrites() {
        assert!(ok_host("go.acme.com") && !ok_host("localhost"));
        assert!(ok_token("abcdef.ghijkl") && !ok_token("abc.def"));
        assert!(!ok_version("base") && ok_version("ver_1"));
        assert!(ok_file("default") && ok_file("undefined") && !ok_file("../x"));
        assert_eq!(via("/lp-site/acme.com/x/y"), Some(("acme.com".into(), "/x/y".into())));
        assert_eq!(via("/lp-site/acme.com"), Some(("acme.com".into(), "/".into())));
        assert_eq!(cookie_id("a=1; lpvid=abcdefgh"), Some("abcdefgh".into()));
        assert_eq!(parse_routes(r#"{"moved":"/new"}"#), Some(Err("/new".into())));
        assert_eq!(parse_routes(r#"{"moved":"https://x"}"#), None);
        let p = "<main><!--lp-form-->F<!--/lp-form--><template id=\"lp-sent\">$1 S</template>".to_owned();
        assert!(after_form(p.clone(), true, false).starts_with("<main>$1 S<template"));
        assert!(after_form(p, false, true).contains("didn’t go through. Please try again.</div><!--lp-form-->F"));
        assert_eq!(slug_of("//abc/def/"), "abc");
        assert_eq!(slice16("a😀b", 2), "a");
        assert_eq!(enc("a b/é"), "a%20b%2F%C3%A9");
    }
}
