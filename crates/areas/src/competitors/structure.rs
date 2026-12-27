//! Competitor site structure (Node `pipeline/competitors/structure.ts` + `lib/structure.ts`): how a competitor has
//! built its site, from every sitemap file it publishes (plain free fetches, only counts per folder kept), the monthly
//! competitor research already paid for (traffic per folder), and one sample page per pattern (a free fetch first, the
//! paid page reader when blocked), shown as a folder tree; takeaways written by the company's AI.
//!
//! Kept as one snapshot per company × site × month (`competitor_structure`). The tree is built when it's shown, from
//! the stored counts and the latest research.
//!
//! Not ported: Search Console clicks for the company's own site (`gscPages`): Rust has no Search Console reader yet,
//! so the own site's traffic comes from the research rows (Node does the same when Search Console isn't connected).

use super::Comp;
use super::net::{DataCall, Net, get_public, host_of, period};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const ACTION: &str = "search.competitor_structure";
pub const PATTERN_MIN: i64 = 20;
pub const PAGE_READS: usize = 8;
const PAGE_MAX_USD: f64 = 0.006;
const SITE_MAX_USD: f64 = 0.05;
const MAX_FOLDERS: usize = 2000;
const MAX_KIDS: usize = 300;
const MAX_TOP: usize = 500;
const SAMPLES: usize = 5;
const SLUGS: usize = 5000;
const TOP_ROWS: usize = 10;

fn max_files() -> i64 {
    std::env::var("STRUCTURE_MAX_FILES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
}
fn max_ms() -> u64 {
    std::env::var("STRUCTURE_MAX_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90_000)
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("regex")
}
macro_rules! lazy_re {
    ($name:ident, $s:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| re($s));
    };
}

lazy_re!(
    NOT_A_PAGE,
    r"(?i)\.(jpe?g|png|gif|webp|svg|avif|ico|pdf|docx?|xlsx?|pptx?|zip|mp4|mov|mp3|css|js|json|xml|txt|rss)$"
);

// ---- small JavaScript equivalents -----------------------------------------------------------------------------------

/// A JSON number as JavaScript prints it (integers without ".0").
pub fn jn(x: f64) -> Value {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
fn jo(x: Option<f64>) -> Value {
    x.map_or(Value::Null, jn)
}
fn ji(x: Option<i64>) -> Value {
    x.map_or(Value::Null, |n| json!(n))
}
/// `Math.round`.
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn u16len(s: &str) -> usize {
    s.encode_utf16().count()
}
/// `s.slice(0, n)` in UTF-16 units.
fn u16slice(s: &str, n: usize) -> String {
    let v: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&v)
}
/// `n.toLocaleString("en-US")` for whole numbers.
fn locale(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}
/// `decodeURIComponent` (None where JavaScript throws).
fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = |c: u8| (c as char).to_digit(16);
            let (Some(x), Some(y)) = (
                b.get(i + 1).and_then(|c| h(*c)),
                b.get(i + 2).and_then(|c| h(*c)),
            ) else {
                return None;
            };
            out.push((x * 16 + y) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
/// Object keys in JavaScript's order: array-index keys ascending first, then the rest as inserted.
fn js_order<'a>(keys: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let idx = |k: &str| -> Option<u64> {
        if k == "0"
            || (!k.is_empty()
                && !k.starts_with('0')
                && k.bytes().all(|c| c.is_ascii_digit())
                && k.len() <= 10)
        {
            k.parse::<u64>().ok().filter(|n| *n < 4_294_967_295)
        } else {
            None
        }
    };
    let all: Vec<&String> = keys.collect();
    let mut ints: Vec<(&String, u64)> =
        all.iter().filter_map(|k| idx(k).map(|n| (*k, n))).collect();
    ints.sort_by_key(|x| x.1);
    ints.into_iter()
        .map(|x| x.0)
        .chain(all.iter().copied().filter(|k| idx(k).is_none()))
        .collect()
}

/// An insertion-ordered map (Node object / Map).
#[derive(Debug, Clone)]
pub struct OMap<T> {
    keys: Vec<String>,
    vals: HashMap<String, T>,
}
impl<T> Default for OMap<T> {
    fn default() -> Self {
        Self {
            keys: vec![],
            vals: HashMap::new(),
        }
    }
}
impl<T> OMap<T> {
    pub fn get(&self, k: &str) -> Option<&T> {
        self.vals.get(k)
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut T> {
        self.vals.get_mut(k)
    }
    pub fn contains(&self, k: &str) -> bool {
        self.vals.contains_key(k)
    }
    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
    pub fn insert(&mut self, k: String, v: T) {
        if !self.vals.contains_key(&k) {
            self.keys.push(k.clone());
        }
        self.vals.insert(k, v);
    }
    /// Entries in JavaScript object order.
    pub fn js_entries(&self) -> Vec<(&String, &T)> {
        js_order(self.keys.iter())
            .into_iter()
            .map(|k| (k, &self.vals[k]))
            .collect()
    }
    /// Entries in insertion order (a JavaScript `Map`).
    pub fn entries(&self) -> impl Iterator<Item = (&String, &T)> {
        self.keys.iter().map(|k| (k, &self.vals[k]))
    }
}

// ---- lib/structure.ts ------------------------------------------------------------------------------------------------

/// Each kind: its slot, what planning it's called, and whether it's editorial.
pub fn kind_info(k: &str) -> (&'static str, Option<&'static str>, bool) {
    match k {
        "integrations" => ("app", Some("integration pages"), false),
        "comparisons" => ("competitor", Some("comparison pages"), false),
        "templates" => ("name", Some("template pages"), false),
        "glossary" => ("term", Some("glossary pages"), false),
        "blog" => ("post", Some("blog posts"), true),
        "customers" => ("customer", None, true),
        "docs" => ("article", None, true),
        "tools" => ("tool", Some("tool pages"), false),
        "locations" => ("place", Some("location pages"), false),
        "product" => ("page", Some("product pages"), false),
        "lang" => ("lang", None, false),
        _ => ("page", None, false),
    }
}

const LANGS: &[&str] = &[
    "ar", "bg", "bn", "ca", "cs", "da", "de", "el", "en", "es", "et", "fa", "fi", "fr", "he", "hi",
    "hr", "hu", "id", "it", "ja", "ko", "lt", "lv", "ms", "nb", "nl", "no", "pl", "pt", "ro", "ru",
    "sk", "sl", "sr", "sv", "th", "tr", "uk", "vi", "zh",
];
lazy_re!(LANG_SEG, r"^([a-z]{2})(?:[-_][a-z]{2,4})?$");
/// "/de/", "/pt-br/", "/en-gb/": a language folder.
pub fn is_lang(seg: &str) -> bool {
    let l = seg.to_lowercase();
    LANG_SEG
        .captures(&l)
        .is_some_and(|m| LANGS.contains(&&m[1]))
        && l != "en-us"
}

lazy_re!(
    K_INT,
    r"^(integrations?|apps?|connectors?|marketplace|plugins?|extensions?|addons?|add-ons?)$"
);
lazy_re!(
    K_CMP,
    r"^(vs|versus|compare|comparisons?|alternatives?|competitors?|switch|switching)$"
);
lazy_re!(K_CMP2, r"-vs-|-alternatives?$");
lazy_re!(K_TPL, r"^(templates?|examples?|samples?|forms?|clauses?)$");
lazy_re!(
    K_GLO,
    r"^(glossary|dictionary|terms|definitions?|wiki|encyclopedia|what-is)$"
);
lazy_re!(
    K_BLOG,
    r"^(blog|news|articles?|insights|resources|guides?|posts?|learn|academy|library|magazine|hub|webinars?|podcasts?|events?|reports?|ebooks?)$"
);
lazy_re!(
    K_CUS,
    r"^(customers?|case-stud(y|ies)|stories|success-stories|testimonials|reviews)$"
);
lazy_re!(
    K_DOCS,
    r"^(docs?|help|support|kb|knowledge-base|documentation|api|developers?|changelog|faq)$"
);
lazy_re!(
    K_TOOLS,
    r"^(tools?|calculators?|generators?|free-tools?|graders?|checkers?)$"
);
lazy_re!(
    K_LOC,
    r"^(locations?|cities|city|near-me|areas?|states?|countries)$"
);
lazy_re!(
    K_PROD,
    r"^(features?|product|products|platform|solutions?|use-cases?|industries|industry|for|roles?|teams?)$"
);
lazy_re!(K_PRICE, r"^(pricing|plans|price)$");

/// A section's kind from its address.
pub fn kind_of(path: &str) -> &'static str {
    if path == "/" {
        return "home";
    }
    if path == "Other" {
        return "other";
    }
    let seg = path
        .split('/')
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_lowercase();
    if path == "/{lang}/" || is_lang(&seg) {
        return "lang";
    }
    let s = seg.as_str();
    if K_INT.is_match(s) {
        "integrations"
    } else if K_CMP.is_match(s) || K_CMP2.is_match(s) {
        "comparisons"
    } else if K_TPL.is_match(s) {
        "templates"
    } else if K_GLO.is_match(s) {
        "glossary"
    } else if K_BLOG.is_match(s) {
        "blog"
    } else if K_CUS.is_match(s) {
        "customers"
    } else if K_DOCS.is_match(s) {
        "docs"
    } else if K_TOOLS.is_match(s) {
        "tools"
    } else if K_LOC.is_match(s) {
        "locations"
    } else if K_PROD.is_match(s) {
        "product"
    } else if K_PRICE.is_match(s) {
        "pricing"
    } else {
        "other"
    }
}

/// Share of a site's search traffic, 0–100.
pub fn share_of(t: Option<f64>, total: Option<f64>) -> Option<f64> {
    match (t, total) {
        (Some(t), Some(tot)) if tot != 0.0 && !tot.is_nan() => Some(t / tot * 100.0),
        _ => None,
    }
}
pub fn last_slug(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn get_i(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_f64).map_or(0, |x| x as i64)
}

/// A competitor's structure with your own numbers beside each section, pattern and total.
pub fn with_you(theirs: &Value, mine: Option<&Value>) -> Value {
    let Some(mine) = mine.filter(|m| !m.is_null()) else {
        return theirs.clone();
    };
    if theirs["mine"] == Value::Bool(true) {
        return theirs.clone();
    }
    let slugs: HashSet<String> = mine["slugs"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let folders = mine["folders"].as_array().cloned().unwrap_or_default();
    let other = folders
        .iter()
        .find(|f| f["path"] == "Other")
        .map_or(0, |f| get_i(f, "pages"));
    let by_path = |p: &str| {
        mine["byPath"]
            .get(p)
            .and_then(Value::as_f64)
            .map_or(0, |x| x as i64)
    };
    let by_kind = |k: &str| {
        mine["byKind"]
            .get(k)
            .and_then(Value::as_f64)
            .map_or(0, |x| x as i64)
    };
    let you_of = |f: &Value| -> i64 {
        let kind = f["kind"].as_str().unwrap_or("");
        let path = f["path"].as_str().unwrap_or("");
        if path == "Other" {
            other
        } else if kind == "home" {
            i64::from(mine["pages"].as_f64().is_some_and(|p| p != 0.0))
        } else if kind == "other" || kind == "pricing" {
            by_path(path)
        } else if kind == "lang" {
            by_kind("lang")
        } else {
            by_kind(kind)
        }
    };
    let mut out = theirs.clone();
    if let Some(fs) = out["folders"].as_array_mut() {
        for f in fs.iter_mut() {
            let y = you_of(f);
            let o = f.as_object_mut().expect("folder");
            o.insert("you".into(), json!(y));
            if let Some(kids) = o.get_mut("kids").and_then(Value::as_array_mut) {
                for k in kids.iter_mut() {
                    if k["more"] == Value::Bool(true) {
                        continue;
                    }
                    let path = k["path"].as_str().unwrap_or("").to_owned();
                    let y = if k["page"] == Value::Bool(true) {
                        if slugs.contains(&last_slug(&path)) {
                            json!(1)
                        } else {
                            Value::Null
                        }
                    } else {
                        json!(by_path(&path))
                    };
                    k.as_object_mut().expect("kid").insert("you".into(), y);
                }
            }
        }
    }
    if let Some(ps) = out["patterns"].as_array_mut() {
        for p in ps.iter_mut() {
            let kind = p["kind"].as_str().unwrap_or("").to_owned();
            let y = if kind == "other" {
                by_path(p["section"].as_str().unwrap_or(""))
            } else {
                by_kind(&kind)
            };
            p.as_object_mut()
                .expect("pattern")
                .insert("you".into(), json!(y));
        }
    }
    out.as_object_mut().expect("site").insert(
        "you".into(),
        json!({ "pages": mine["pages"], "sections": folders.len(), "patterns": mine["patterns"].as_array().map_or(0, Vec::len), "traffic": mine["traffic"] }),
    );
    out
}

// ---- 1. Counting every sitemap file ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct KidCount {
    pub n: i64,
    pub s: Vec<String>,
}
#[derive(Debug, Clone, Default)]
pub struct FolderCount {
    pub n: i64,
    pub d2: i64,
    pub deep: i64,
    pub kids: OMap<KidCount>,
    pub more: i64,
    pub s: Vec<String>,
    pub lo: Option<String>,
    pub hi: Option<String>,
}
#[derive(Debug, Clone, Default)]
pub struct Files {
    pub read: i64,
    pub total: i64,
    pub capped: bool,
    pub failed: i64,
}
#[derive(Debug, Clone, Default)]
pub struct Counts {
    pub pages: i64,
    pub home: i64,
    pub folders: OMap<FolderCount>,
    pub top: OMap<i64>,
    pub top_more: i64,
    pub files: Files,
    pub slugs: Option<Vec<String>>,
    pub gsc: Option<Vec<(String, f64)>>,
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
impl Counts {
    pub fn to_value(&self) -> Value {
        let mut folders = Map::new();
        for (k, f) in self.folders.entries() {
            let mut kids = Map::new();
            for (s, kd) in f.kids.js_entries() {
                kids.insert(s.clone(), json!({ "n": kd.n, "s": kd.s }));
            }
            let mut o = json!({ "n": f.n, "d2": f.d2, "deep": f.deep, "kids": kids, "more": f.more, "s": f.s });
            if let Some(lo) = &f.lo {
                o["lo"] = json!(lo);
            }
            if let Some(hi) = &f.hi {
                o["hi"] = json!(hi);
            }
            folders.insert(k.clone(), o);
        }
        let mut top = Map::new();
        for (k, n) in self.top.entries() {
            top.insert(k.clone(), json!(n));
        }
        let mut o = json!({ "pages": self.pages, "home": self.home, "folders": folders, "top": top, "topMore": self.top_more,
            "files": { "read": self.files.read, "total": self.files.total, "capped": self.files.capped, "failed": self.files.failed } });
        if let Some(s) = &self.slugs {
            o["slugs"] = json!(s);
        }
        if let Some(g) = &self.gsc {
            o["gsc"] = Value::Array(
                g.iter()
                    .map(|(u, t)| json!({ "url": u, "t": jn(*t) }))
                    .collect(),
            );
        }
        o
    }
    pub fn from_value(v: &Value) -> Counts {
        let mut c = Counts {
            pages: get_i(v, "pages"),
            home: get_i(v, "home"),
            top_more: get_i(v, "topMore"),
            ..Default::default()
        };
        if let Some(fs) = v["folders"].as_object() {
            for (k, f) in fs {
                let mut kids = OMap::default();
                if let Some(ks) = f["kids"].as_object() {
                    for (s, kd) in ks {
                        kids.insert(
                            s.clone(),
                            KidCount {
                                n: get_i(kd, "n"),
                                s: strs(&kd["s"]),
                            },
                        );
                    }
                }
                c.folders.insert(
                    k.clone(),
                    FolderCount {
                        n: get_i(f, "n"),
                        d2: get_i(f, "d2"),
                        deep: get_i(f, "deep"),
                        kids,
                        more: get_i(f, "more"),
                        s: strs(&f["s"]),
                        lo: f["lo"].as_str().map(str::to_owned),
                        hi: f["hi"].as_str().map(str::to_owned),
                    },
                );
            }
        }
        if let Some(t) = v["top"].as_object() {
            for (k, n) in t {
                c.top.insert(k.clone(), n.as_f64().unwrap_or(0.0) as i64);
            }
        }
        let f = &v["files"];
        c.files = Files {
            read: get_i(f, "read"),
            total: get_i(f, "total"),
            capped: f["capped"] == Value::Bool(true),
            failed: get_i(f, "failed"),
        };
        if v["slugs"].is_array() {
            c.slugs = Some(strs(&v["slugs"]));
        }
        if let Some(g) = v["gsc"].as_array() {
            c.gsc = Some(
                g.iter()
                    .map(|r| {
                        (
                            r["url"].as_str().unwrap_or("").to_owned(),
                            r["t"].as_f64().unwrap_or(0.0),
                        )
                    })
                    .collect(),
            );
        }
        c
    }
}

fn decode_loc(s: &str) -> String {
    lazy_re!(CDATA, r"^<!\[CDATA\[|\]\]>$");
    CDATA
        .replace_all(s, "")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}
fn segs_of(url: &str) -> Option<Vec<String>> {
    let u = url::Url::parse(url).ok()?;
    let p = decode_uri_component(u.path())?;
    Some(
        p.to_lowercase()
            .split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// Add one address to the counts (kept: numbers, a few samples, the lastmod range; not the address).
pub fn count_one(c: &mut Counts, url: &str, lastmod: Option<&str>, keep_slugs: bool) {
    lazy_re!(YM, r"^\d{4}-\d{2}");
    let Some(segs) = segs_of(url) else { return };
    let path = format!("/{}", segs.join("/"));
    if NOT_A_PAGE.is_match(&path) {
        return;
    }
    c.pages += 1;
    if keep_slugs
        && let Some(sl) = c.slugs.as_mut()
        && sl.len() < SLUGS
        && let Some(last) = segs.last()
    {
        sl.push(last.clone());
    }
    if segs.is_empty() {
        c.home = 1;
        return;
    }
    if segs.len() == 1 {
        if c.top.contains(&path) || c.top.len() < MAX_TOP {
            let n = c.top.get(&path).copied().unwrap_or(0) + 1;
            c.top.insert(path, n);
        } else {
            c.top_more += 1;
        }
        return;
    }
    let key = format!("/{}/", segs[0]);
    if !c.folders.contains(&key) {
        if c.folders.len() >= MAX_FOLDERS {
            c.top_more += 1;
            return;
        }
        c.folders.insert(key.clone(), FolderCount::default());
    }
    let f = c.folders.get_mut(&key).expect("folder");
    f.n += 1;
    if segs.len() == 2 {
        f.d2 += 1;
    } else {
        f.deep += 1;
        let seg = &segs[1];
        if !f.kids.contains(seg) && f.kids.len() < MAX_KIDS {
            f.kids.insert(seg.clone(), KidCount::default());
        }
        if let Some(k) = f.kids.get_mut(seg) {
            k.n += 1;
            if k.s.len() < 3 {
                k.s.push(path.clone());
            }
        } else {
            f.more += 1;
        }
    }
    if f.s.len() < SAMPLES {
        f.s.push(path);
    }
    if let Some(d) = lastmod
        .map(|l| u16slice(l, 10))
        .filter(|d| !d.is_empty() && YM.is_match(d))
    {
        if f.lo.as_ref().is_none_or(|lo| d < *lo) {
            f.lo = Some(d.clone());
        }
        if f.hi.as_ref().is_none_or(|hi| d > *hi) {
            f.hi = Some(d);
        }
    }
}

/// One sitemap file: the child sitemaps it lists (an index) or its addresses counted (a urlset or plain text).
pub fn count_file(c: &mut Counts, text: &str, domain: &str, keep_slugs: bool) -> Vec<String> {
    lazy_re!(INDEX, r"(?i)<sitemapindex[\s>]");
    lazy_re!(INDEX_LOC, r"(?is)<sitemap\b[^>]*>.*?<loc>\s*(.*?)\s*</loc>");
    lazy_re!(URLSET, r"(?i)<urlset[\s>]");
    lazy_re!(URL, r"(?is)<url\b[^>]*>(.*?)</url>");
    lazy_re!(LOC, r"(?is)<loc>\s*(.*?)\s*</loc>");
    lazy_re!(LASTMOD, r"(?i)<lastmod>\s*([^<\s]+)\s*</lastmod>");
    lazy_re!(HTTP, r"(?i)^https?://");
    lazy_re!(LINE, r"(?i)^https?://\S+$");
    lazy_re!(XMLISH, r"^\s*<");
    if INDEX.is_match(text) {
        return INDEX_LOC
            .captures_iter(text)
            .map(|m| decode_loc(&m[1]))
            .filter(|u| HTTP.is_match(u))
            .collect();
    }
    if URLSET.is_match(text) {
        for m in URL.captures_iter(text) {
            let body = &m[1];
            let Some(loc) = LOC.captures(body) else {
                continue;
            };
            let u = decode_loc(&loc[1]);
            if !HTTP.is_match(&u) || host_of(&u) != domain {
                continue;
            }
            let lm = LASTMOD.captures(body).map(|x| x[1].to_owned());
            count_one(c, &u, lm.as_deref(), keep_slugs);
        }
        return vec![];
    }
    if XMLISH.is_match(text) {
        return vec![];
    }
    for line in text.split('\n') {
        let u = line.strip_suffix('\r').unwrap_or(line).trim();
        if LINE.is_match(u) && host_of(u) == domain {
            count_one(c, u, None, keep_slugs);
        }
    }
    vec![]
}

fn unpack(b: &[u8]) -> String {
    if b.len() > 2 && b[0] == 0x1f && b[1] == 0x8b {
        use std::io::Read;
        let mut out = Vec::new();
        if flate2::read::GzDecoder::new(b)
            .read_to_end(&mut out)
            .is_err()
        {
            return String::new();
        }
        return String::from_utf8_lossy(&out).into_owned();
    }
    String::from_utf8_lossy(b).into_owned()
}

async fn fetch_bytes(net: &dyn Net, url: &str) -> Option<Vec<u8>> {
    get_public(
        net,
        url,
        "application/xml,text/xml,text/plain,*/*;q=0.8",
        60_000_000,
        20_000,
    )
    .await
    .map(|r| r.body)
}

/// Options for [`count_sitemaps`].
#[derive(Debug, Clone, Default)]
pub struct CountOpts {
    pub max_files: Option<i64>,
    pub max_ms: Option<u64>,
    pub keep_slugs: bool,
    pub parallel: Option<usize>,
}

/// Every sitemap file of a site, a few at a time, within the caps. Never fails. Files fetched together are counted in
/// queue order (Node counts them as each answers).
pub async fn count_sitemaps(net: &dyn Net, domain: &str, o: &CountOpts) -> Counts {
    lazy_re!(SM, r"(?im)^\s*sitemap\s*:\s*(\S+)");
    lazy_re!(HTTP, r"(?i)^https?://");
    lazy_re!(XML, r"(?i)<(urlset|sitemapindex)[\s>]");
    let max_files = o.max_files.unwrap_or_else(max_files);
    let max_ms = o.max_ms.unwrap_or_else(max_ms);
    let t0 = std::time::Instant::now();
    let mut c = Counts::default();
    if o.keep_slugs {
        c.slugs = Some(vec![]);
    }
    let origin = format!("https://{domain}");
    let robots = fetch_bytes(net, &format!("{origin}/robots.txt"))
        .await
        .map(|b| unpack(&b))
        .unwrap_or_default();
    let listed: Vec<String> = SM
        .captures_iter(&robots)
        .map(|m| m[1].to_owned())
        .filter(|u| HTTP.is_match(u) && host_of(u).ends_with(domain))
        .collect();
    let mut queue: std::collections::VecDeque<String> = Default::default();
    let mut seen: HashSet<String> = HashSet::new();
    for u in &listed {
        if seen.insert(u.clone()) {
            queue.push_back(u.clone());
        }
    }
    if listed.is_empty() {
        for u in [
            format!("{origin}/sitemap.xml"),
            format!("{origin}/sitemap_index.xml"),
            format!("{origin}/wp-sitemap.xml"),
        ] {
            let t = fetch_bytes(net, &u)
                .await
                .map(|b| unpack(&b))
                .unwrap_or_default();
            seen.insert(u);
            if !XML.is_match(&t) {
                continue;
            }
            c.files.read += 1;
            for k in count_file(&mut c, &t, domain, o.keep_slugs) {
                if seen.insert(k.clone()) {
                    queue.push_back(k);
                }
            }
            break;
        }
    }
    let parallel = o.parallel.unwrap_or(6).max(1);
    while c.files.read < max_files
        && (t0.elapsed().as_millis() as u64) < max_ms
        && !queue.is_empty()
    {
        let n = parallel
            .min((max_files - c.files.read) as usize)
            .min(queue.len());
        let batch: Vec<String> = queue.drain(..n).collect();
        c.files.read += n as i64;
        let got = futures::future::join_all(batch.iter().map(|u| fetch_bytes(net, u))).await;
        for b in got {
            let t = b.map(|b| unpack(&b)).unwrap_or_default();
            if t.is_empty() {
                c.files.failed += 1;
                continue;
            }
            for k in count_file(&mut c, &t, domain, o.keep_slugs) {
                if !seen.contains(&k) && host_of(&k).ends_with(domain) {
                    seen.insert(k.clone());
                    queue.push_back(k);
                }
            }
        }
    }
    c.files.total = c.files.read + queue.len() as i64;
    c.files.capped = !queue.is_empty();
    c
}

// ---- 2. Patterns ----------------------------------------------------------------------------------------------------

fn slot_of(folder: &str, kind: &str) -> String {
    lazy_re!(NON, r"[^a-z0-9]+");
    if kind != "other" {
        return kind_info(kind).0.into();
    }
    let seg = folder.split('/').find(|s| !s.is_empty()).unwrap_or("page");
    let s = if let Some(x) = seg.strip_suffix("ies") {
        format!("{x}y")
    } else {
        seg.to_owned()
    };
    let s = s.strip_suffix('s').map(str::to_owned).unwrap_or(s);
    let s = NON.replace_all(&s, "-").into_owned();
    if s.is_empty() { "page".into() } else { s }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub shape: String,
    pub section: String,
    pub kind: &'static str,
    pub pages: i64,
    pub since: Option<String>,
}
impl Found {
    pub fn to_value(&self) -> Value {
        json!({ "shape": self.shape, "section": self.section, "kind": self.kind, "pages": self.pages, "since": self.since })
    }
}

/// Address shapes made from one template.
pub fn detect_patterns(c: &Counts) -> Vec<Found> {
    let mut out = vec![];
    let mut lang = 0;
    let mut lang_lo: Option<String> = None;
    for (key, f) in c.folders.js_entries() {
        let seg = key.split('/').nth(1).unwrap_or("");
        if is_lang(seg) {
            lang += f.n;
            if let Some(lo) = &f.lo
                && lang_lo.as_ref().is_none_or(|l| lo < l)
            {
                lang_lo = Some(lo.clone());
            }
            continue;
        }
        let kind = kind_of(key);
        if kind_info(kind).2 {
            continue;
        }
        let since = f.lo.as_ref().map(|l| u16slice(l, 7));
        if f.d2 >= PATTERN_MIN && f.d2 as f64 >= f.n as f64 * 0.5 {
            out.push(Found {
                shape: format!("{key}{{{}}}", slot_of(key, kind)),
                section: key.clone(),
                kind,
                pages: f.n,
                since,
            });
        } else if f.deep >= PATTERN_MIN && f.kids.entries().filter(|(_, k)| k.n >= 2).count() >= 3 {
            out.push(Found {
                shape: format!("{key}{{type}}/{{{}}}", slot_of(key, kind)),
                section: key.clone(),
                kind,
                pages: f.n,
                since,
            });
        }
    }
    if lang >= PATTERN_MIN {
        out.push(Found {
            shape: "/{lang}/…".into(),
            section: "/{lang}/".into(),
            kind: "lang",
            pages: lang,
            since: lang_lo.map(|l| u16slice(&l, 7)),
        });
    }
    out
}

// ---- 3. Roll-up ------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub k: Option<String>,
    pub url: String,
    pub t: f64,
    pub brand: bool,
}
#[derive(Debug, Clone, Default)]
pub struct Research {
    pub keywords: Vec<Row>,
    pub traffic: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub top: String,
    pub sub: Option<String>,
    pub path: String,
}
impl Place {
    pub fn to_value(&self) -> Value {
        json!({ "top": self.top, "sub": self.sub, "path": self.path })
    }
}
/// Where an address sits in the tree.
pub fn place_of(url: &str) -> Option<Place> {
    lazy_re!(HTTP, r"(?i)^https?://");
    let u = if HTTP.is_match(url) {
        url.to_owned()
    } else {
        format!(
            "https://x{}{url}",
            if url.starts_with('/') { "" } else { "/" }
        )
    };
    let segs = segs_of(&u)?;
    let path = format!("/{}", segs.join("/"));
    if segs.is_empty() {
        return Some(Place {
            top: "/".into(),
            sub: None,
            path,
        });
    }
    if is_lang(&segs[0]) {
        return Some(Place {
            top: "/{lang}/".into(),
            sub: Some(format!("/{}/", segs[0])),
            path,
        });
    }
    if segs.len() == 1 {
        return Some(Place {
            top: path.clone(),
            sub: None,
            path,
        });
    }
    Some(Place {
        top: format!("/{}/", segs[0]),
        sub: (segs.len() >= 3).then(|| format!("/{}/{}/", segs[0], segs[1])),
        path,
    })
}

#[derive(Default)]
struct Acc {
    t: f64,
    kw: i64,
    any: bool,
    urls: OMap<(f64, i64)>,
}

struct Kid {
    path: String,
    pages: Option<i64>,
    traffic: Option<f64>,
    kw: Option<i64>,
    page: bool,
    more: bool,
}
impl Kid {
    fn to_value(&self) -> Value {
        let mut o = json!({ "path": self.path, "pages": ji(self.pages), "traffic": jo(self.traffic), "kw": ji(self.kw) });
        if self.page {
            o["page"] = json!(true);
        }
        if self.more {
            o["more"] = json!(true);
        }
        o
    }
}
struct Folder {
    path: String,
    kind: &'static str,
    pages: Option<i64>,
    traffic: Option<f64>,
    kw: Option<i64>,
    kids: Vec<Kid>,
    pattern: bool,
}
impl Folder {
    fn to_value(&self) -> Value {
        let mut o = json!({ "path": self.path, "kind": self.kind, "pages": ji(self.pages), "traffic": jo(self.traffic), "kw": ji(self.kw),
            "kids": self.kids.iter().map(Kid::to_value).collect::<Vec<_>>() });
        if self.pattern {
            o["pattern"] = json!(true);
        }
        o
    }
}

fn by_traffic(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    b.unwrap_or(-1.0)
        .partial_cmp(&a.unwrap_or(-1.0))
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// What [`build_structure`] is built from.
#[derive(Default)]
pub struct BuildIn<'a> {
    pub domain: &'a str,
    pub mine: bool,
    pub period: &'a str,
    pub at: &'a str,
    pub counts: Option<&'a Counts>,
    pub research: Option<&'a Research>,
    pub outlines: Option<&'a Map<String, Value>>,
    pub own_keywords: Option<&'a HashSet<String>>,
    pub takeaways: Option<Value>,
    pub take_status: Option<String>,
}

/// The tree, the patterns and the totals for one site (Node `buildStructure`).
pub fn build_structure(i: BuildIn<'_>) -> Value {
    let empty = Counts::default();
    let c = i.counts.unwrap_or(&empty);
    let kw_rows: &[Row] = i.research.map_or(&[], |r| r.keywords.as_slice());
    let gsc_rows: Vec<Row> = c
        .gsc
        .as_ref()
        .map(|g| {
            g.iter()
                .map(|(u, t)| Row {
                    k: None,
                    url: u.clone(),
                    t: *t,
                    brand: false,
                })
                .collect()
        })
        .unwrap_or_default();
    let use_gsc = i.mine && !gsc_rows.is_empty();
    let t_rows: &[Row] = if use_gsc { &gsc_rows } else { kw_rows };
    let total: Option<f64> = if use_gsc {
        Some(gsc_rows.iter().map(|r| r.t).sum())
    } else {
        i.research.and_then(|r| r.traffic).or(if t_rows.is_empty() {
            None
        } else {
            Some(t_rows.iter().map(|r| r.t).sum())
        })
    };
    let mut acc: OMap<Acc> = OMap::default();
    let mut add = |key: &str, path: &str, t: f64, kw: i64| {
        if !acc.contains(key) {
            acc.insert(key.to_owned(), Acc::default());
        }
        let a = acc.get_mut(key).expect("acc");
        a.t += t;
        a.kw += kw;
        a.any = true;
        let u = a.urls.get(path).copied().unwrap_or((0.0, 0));
        a.urls.insert(path.to_owned(), (u.0 + t, u.1 + kw));
    };
    for r in t_rows {
        let Some(p) = place_of(&r.url) else { continue };
        add(&p.top, &p.path, r.t, 0);
        if let Some(s) = &p.sub {
            add(s, &p.path, r.t, 0);
        }
    }
    for r in kw_rows {
        let Some(p) = place_of(&r.url) else { continue };
        add(&p.top, &p.path, 0.0, 1);
        if let Some(s) = &p.sub {
            add(s, &p.path, 0.0, 1);
        }
    }
    let t_of = |k: &str| acc.get(k).filter(|a| a.any).map(|a| js_round(a.t));
    let kw_of = |k: &str| acc.get(k).filter(|a| a.any).map(|a| a.kw);

    let mut lang_keys: Vec<String> = c
        .folders
        .js_entries()
        .into_iter()
        .map(|(k, _)| k.clone())
        .filter(|k| is_lang(k.split('/').nth(1).unwrap_or("")))
        .collect();
    let mut folders: Vec<Folder> = vec![];
    let kids_for = |key: &str, f: &FolderCount| -> Vec<Kid> {
        let mut subs: Vec<Kid> = f
            .kids
            .js_entries()
            .into_iter()
            .filter(|(_, k)| k.n >= 2)
            .map(|(seg, k)| {
                let p = format!("{key}{seg}/");
                Kid {
                    traffic: t_of(&p),
                    kw: kw_of(&p),
                    path: p,
                    pages: Some(k.n),
                    page: false,
                    more: false,
                }
            })
            .collect();
        subs.sort_by(|a, b| by_traffic(a.traffic, b.traffic).then(b.pages.cmp(&a.pages)));
        subs.truncate(5);
        let in_sub = |p: &str| subs.iter().any(|s| p.starts_with(&s.path));
        let mut pages: Vec<(&String, &(f64, i64))> = acc
            .get(key)
            .map(|a| {
                a.urls
                    .entries()
                    .filter(|(p, u)| !in_sub(p) && u.0 > 0.0)
                    .collect()
            })
            .unwrap_or_default();
        pages.sort_by(|a, b| {
            b.1.0
                .partial_cmp(&a.1.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let pages: Vec<Kid> = pages
            .into_iter()
            .take(3)
            .map(|(p, u)| Kid {
                path: p.clone(),
                pages: Some(1),
                traffic: Some(js_round(u.0)),
                kw: Some(u.1),
                page: true,
                more: false,
            })
            .collect();
        let mut kids: Vec<Kid> = subs.into_iter().chain(pages).collect();
        let shown: i64 = kids.iter().map(|k| k.pages.unwrap_or(0)).sum();
        let left = f.n - shown;
        let ft = t_of(key);
        if !kids.is_empty() && left > 0 {
            let traffic = ft.map(|ft| {
                (ft - kids.iter().map(|k| k.traffic.unwrap_or(0.0)).sum::<f64>()).max(0.0)
            });
            kids.push(Kid {
                path: format!("… {} more pages", locale(left)),
                pages: None,
                traffic,
                kw: None,
                page: false,
                more: true,
            });
        }
        kids
    };
    for (key, f) in c.folders.js_entries() {
        if lang_keys.contains(key) {
            continue;
        }
        folders.push(Folder {
            path: key.clone(),
            kind: kind_of(key),
            pages: Some(f.n),
            traffic: t_of(key),
            kw: kw_of(key),
            kids: kids_for(key, f),
            pattern: false,
        });
    }
    for (key, _) in acc.entries() {
        if key.ends_with('/')
            && key.split('/').count() == 3
            && key != "/{lang}/"
            && !c.folders.contains(key)
            && !folders.iter().any(|f| &f.path == key)
            && !is_lang(key.split('/').nth(1).unwrap_or(""))
        {
            folders.push(Folder {
                path: key.clone(),
                kind: kind_of(key),
                pages: None,
                traffic: t_of(key),
                kw: kw_of(key),
                kids: vec![],
                pattern: false,
            });
        }
    }
    let n_of = |k: &str| c.folders.get(k).map_or(0, |f| f.n);
    if !lang_keys.is_empty() || acc.contains("/{lang}/") {
        lang_keys.sort_by_key(|k| std::cmp::Reverse(n_of(k)));
        let ls = &lang_keys;
        let label = if ls.is_empty() {
            "/{lang}/".to_owned()
        } else {
            format!(
                "{}{}",
                ls.iter().take(3).cloned().collect::<Vec<_>>().join(" "),
                if ls.len() > 3 { " …" } else { "" }
            )
        };
        let kids = if ls.len() > 1 {
            ls.iter()
                .take(5)
                .map(|k| Kid {
                    path: k.clone(),
                    pages: Some(n_of(k)),
                    traffic: t_of(k),
                    kw: kw_of(k),
                    page: false,
                    more: false,
                })
                .collect()
        } else {
            vec![]
        };
        folders.push(Folder {
            path: label,
            kind: "lang",
            pages: if ls.is_empty() {
                None
            } else {
                Some(ls.iter().map(|k| n_of(k)).sum())
            },
            traffic: t_of("/{lang}/"),
            kw: kw_of("/{lang}/"),
            kids,
            pattern: false,
        });
    }
    let mut singles: Vec<String> = vec![];
    for k in c
        .top
        .js_entries()
        .into_iter()
        .map(|(k, _)| k.clone())
        .chain(
            acc.entries()
                .map(|(k, _)| k.clone())
                .filter(|k| !k.ends_with('/') && k != "/"),
        )
    {
        if !singles.contains(&k) {
            singles.push(k);
        }
    }
    let big: Vec<String> = singles
        .iter()
        .filter(|p| {
            t_of(p).unwrap_or(0.0) > 0.0
                && total
                    .is_some_and(|tot| tot != 0.0 && t_of(p).unwrap_or(0.0) / tot * 100.0 >= 1.0)
        })
        .cloned()
        .collect();
    for p in &big {
        folders.push(Folder {
            path: p.clone(),
            kind: kind_of(p),
            pages: Some(1),
            traffic: t_of(p),
            kw: kw_of(p),
            kids: vec![],
            pattern: false,
        });
    }
    if c.home != 0 || t_of("/").is_some_and(|t| t != 0.0) {
        folders.push(Folder {
            path: "/".into(),
            kind: "home",
            pages: Some(1),
            traffic: t_of("/"),
            kw: kw_of("/"),
            kids: vec![],
            pattern: false,
        });
    }
    folders.sort_by(|a, b| {
        by_traffic(a.traffic, b.traffic).then(b.pages.unwrap_or(0).cmp(&a.pages.unwrap_or(0)))
    });
    let mut keep: Vec<Folder> = vec![];
    let rest: Vec<&String> = singles.iter().filter(|p| !big.contains(p)).collect();
    let mut o_pages: i64 = rest
        .iter()
        .map(|p| c.top.get(p).copied().unwrap_or(0))
        .sum::<i64>()
        + c.top_more;
    let (mut o_t, mut o_any, mut o_kw) = (0.0, false, 0i64);
    for p in &rest {
        if let Some(t) = t_of(p) {
            o_t += t;
            o_any = true;
        }
        o_kw += acc.get(p).map_or(0, |a| a.kw);
    }
    for f in folders {
        if keep.len() < TOP_ROWS
            && !(f.pages.unwrap_or(0) <= 1 && f.traffic.is_none() && f.kind != "home")
        {
            keep.push(f);
        } else {
            o_pages += f.pages.unwrap_or(0);
            if let Some(t) = f.traffic {
                o_t += t;
                o_any = true;
            }
            o_kw += f.kw.unwrap_or(0);
        }
    }
    if o_pages != 0 || o_any {
        keep.push(Folder {
            path: "Other".into(),
            kind: "other",
            pages: Some(o_pages),
            traffic: o_any.then(|| js_round(o_t)),
            kw: o_any.then_some(o_kw),
            kids: vec![],
            pattern: false,
        });
    }

    // Patterns.
    let empty_own = HashSet::new();
    let own = i.own_keywords.unwrap_or(&empty_own);
    let mut patterns: Vec<(Option<f64>, i64, Value)> = vec![];
    for p in detect_patterns(c) {
        let folder_path = if p.kind == "lang" {
            keep.iter()
                .find(|f| f.kind == "lang")
                .map_or(p.section.clone(), |f| f.path.clone())
        } else {
            p.section.clone()
        };
        if let Some(f) = keep.iter_mut().find(|x| x.path == folder_path) {
            f.pattern = true;
        }
        let tk = if p.kind == "lang" {
            "/{lang}/".to_owned()
        } else {
            p.section.clone()
        };
        let mut rows: Vec<&Row> = kw_rows
            .iter()
            .filter(|r| place_of(&r.url).is_some_and(|pl| pl.top == tk))
            .collect();
        let top_url = acc.get(&tk).and_then(|a| {
            let mut v: Vec<(&String, &(f64, i64))> = a.urls.entries().collect();
            v.sort_by(|x, y| {
                y.1.0
                    .partial_cmp(&x.1.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            v.first().map(|x| x.0.clone())
        });
        let sample = top_url.or_else(|| {
            if p.kind == "lang" {
                let f = c.folders.get(lang_keys.first().map_or("", String::as_str));
                f.and_then(|f| {
                    f.s.iter()
                        .find(|s| s.split('/').count() > 3)
                        .cloned()
                        .or_else(|| f.s.first().cloned())
                })
            } else {
                c.folders.get(&p.section).and_then(|f| f.s.first().cloned())
            }
        });
        rows.retain(|r| {
            !r.brand
                && r.k
                    .as_ref()
                    .is_some_and(|k| !k.is_empty() && !own.contains(k))
        });
        rows.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap_or(std::cmp::Ordering::Equal));
        let mut keywords: Vec<String> = vec![];
        for r in rows {
            let k = r.k.clone().unwrap_or_default();
            if !keywords.contains(&k) {
                keywords.push(k);
            }
        }
        keywords.truncate(5);
        let outline = i
            .outlines
            .and_then(|o| {
                o.get(&p.section)
                    .filter(|v| !v.is_null())
                    .or_else(|| o.get(&folder_path))
            })
            .cloned()
            .unwrap_or(Value::Null);
        let traffic = t_of(&tk);
        patterns.push((
            traffic,
            p.pages,
            json!({ "shape": p.shape, "section": folder_path, "kind": p.kind, "pages": p.pages, "traffic": jo(traffic), "since": p.since,
                "sample": sample, "outline": outline, "keywords": keywords }),
        ));
    }
    patterns.sort_by(|a, b| by_traffic(a.0, b.0).then(b.1.cmp(&a.1)));
    patterns.truncate(6);

    let mut by_kind = Map::new();
    let mut by_path = Map::new();
    let bump = |m: &mut Map<String, Value>, k: &str, n: i64| {
        let cur = m.get(k).and_then(Value::as_i64).unwrap_or(0);
        m.insert(k.to_owned(), json!(cur + n));
    };
    for (key, f) in c.folders.js_entries() {
        let k = if is_lang(key.split('/').nth(1).unwrap_or("")) {
            "lang"
        } else {
            kind_of(key)
        };
        bump(&mut by_kind, k, f.n);
        by_path.insert(key.clone(), json!(f.n));
        for (seg, kd) in f.kids.js_entries() {
            by_path.insert(format!("{key}{seg}/"), json!(kd.n));
        }
    }
    for (p, n) in c.top.js_entries() {
        by_path.insert(p.clone(), json!(n));
        if kind_of(p) == "pricing" {
            bump(&mut by_kind, "pricing", *n);
        }
    }
    let mut out = json!({
        "domain": i.domain, "mine": i.mine, "period": i.period, "at": i.at,
        "pages": if c.pages != 0 { json!(c.pages) } else { Value::Null },
        "traffic": jo(total.map(js_round)),
        "folders": keep.iter().map(Folder::to_value).collect::<Vec<_>>(),
        "patterns": patterns.into_iter().map(|p| p.2).collect::<Vec<_>>(),
        "files": { "read": c.files.read, "total": c.files.total, "capped": c.files.capped },
        "takeaways": i.takeaways.unwrap_or(Value::Null),
        "takeawayStatus": i.take_status.unwrap_or_else(|| "none".into()),
        "byKind": by_kind, "byPath": by_path,
    });
    if let Some(sl) = &c.slugs {
        let mut u: Vec<&String> = vec![];
        let mut seen = HashSet::new();
        for s in sl {
            if seen.insert(s) {
                u.push(s);
            }
        }
        out["slugs"] = json!(u);
    }
    out
}

// ---- 4. How a page is built -----------------------------------------------------------------------------------------

const DROP_SCHEMA: &[&str] = &[
    "WebSite",
    "WebPage",
    "Organization",
    "ImageObject",
    "SiteNavigationElement",
    "ListItem",
    "EntryPoint",
    "SearchAction",
    "ReadAction",
    "WPHeader",
    "WPFooter",
    "WPSideBar",
    "Person",
    "Thing",
    "PropertyValueSpecification",
    "Question",
    "Answer",
    "Offer",
];
lazy_re!(
    CTA_WORDS,
    r"(?i)^(get|start|try|book|request|sign ?up|connect|download|use|switch|contact|talk|schedule|see (a )?demo|join|install|add to|create|buy|claim)\b"
);

fn words(s: &str) -> usize {
    lazy_re!(
        W,
        r"[A-Za-z0-9\x{C0}-\x{24F}][A-Za-z0-9_'’\x{C0}-\x{24F}-]*"
    );
    W.find_iter(s).count()
}
fn clean(s: &str) -> String {
    lazy_re!(TAG, r"<[^>]+>");
    lazy_re!(APOS, r"&#39;|&rsquo;|&#8217;");
    lazy_re!(ENT, r"&[a-z]+;");
    lazy_re!(WS, r"\s+");
    let s = TAG.replace_all(s, " ");
    let s = s.replace("&nbsp;", " ").replace("&amp;", "&");
    let s = APOS.replace_all(&s, "’");
    let s = s.replace("&quot;", "\"");
    let s = ENT.replace_all(&s, " ");
    WS.replace_all(&s, " ").trim().to_owned()
}
fn round_w(n: f64) -> f64 {
    if n >= 100.0 {
        js_round(n / 50.0) * 50.0
    } else {
        js_round(n / 10.0) * 10.0
    }
}
fn short(s: &str, n: usize) -> String {
    if u16len(s) > n {
        format!("{}…", u16slice(s, n - 1).trim_end())
    } else {
        s.to_owned()
    }
}

/// Schema types from a page's JSON-LD, without the ones every site has.
pub fn schema_types(html: &str) -> Vec<String> {
    lazy_re!(
        LD,
        r#"(?is)<script[^>]*type=["']?application/ld\+json["']?[^>]*>(.*?)</script>"#
    );
    fn walk(o: &Value, depth: usize, out: &mut Vec<String>) {
        if depth > 6 {
            return;
        }
        match o {
            Value::Array(a) => {
                for x in a {
                    walk(x, depth + 1, out);
                }
            }
            Value::Object(m) => {
                let t = m.get("@type").cloned().unwrap_or(Value::Null);
                let list = if let Value::Array(a) = t { a } else { vec![t] };
                for x in list {
                    if let Value::String(s) = x
                        && !DROP_SCHEMA.contains(&s.as_str())
                    {
                        let v = s
                            .strip_prefix("https://schema.org/")
                            .or_else(|| s.strip_prefix("http://schema.org/"))
                            .unwrap_or(&s)
                            .to_owned();
                        if !out.contains(&v) {
                            out.push(v);
                        }
                    }
                }
                if let Some(g) = m.get("@graph")
                    && super::net::truthy(g)
                {
                    walk(g, depth + 1, out);
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    for m in LD.captures_iter(html) {
        if let Ok(v) = serde_json::from_str::<Value>(m[1].trim()) {
            walk(&v, 0, &mut out);
        }
    }
    out.truncate(6);
    out
}

fn links_words(paths: &[String]) -> String {
    let mut g: OMap<i64> = OMap::default();
    for p in paths {
        let Some(pl) = place_of(p) else { continue };
        if pl.top == "/" {
            continue;
        }
        let n = g.get(&pl.top).copied().unwrap_or(0);
        g.insert(pl.top, n + 1);
    }
    let has = |k: &str| g.contains(&format!("{k}/"));
    let mut e: Vec<(String, i64)> = g.entries().map(|(k, n)| (k.clone(), *n)).collect();
    e.sort_by(|a, b| {
        (has(&b.0) as i64 - has(&a.0) as i64)
            .cmp(&0)
            .then(b.1.cmp(&a.1))
    });
    e.into_iter()
        .take(4)
        .map(|(k, n)| {
            if k.ends_with('/') {
                format!("{n} {k} page{}", if n == 1 { "" } else { "s" })
            } else if has(&k) {
                format!("the {k}/ hub")
            } else {
                k
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Clone)]
enum Ev {
    H(usize, String),
    P(String),
    Table(i64, String),
    Li(bool),
    Faq,
    Cta(String),
    Img(String),
}

type Block = (String, String, String);
fn block(tag: &str, text: String, note: String) -> Block {
    (tag.to_owned(), text, note)
}

fn outline_from(
    ev: &[Ev],
    url: &str,
    n_words: usize,
    links: &[String],
    schema: Vec<String>,
) -> Value {
    lazy_re!(QEND, r"\?\s*$");
    lazy_re!(FAQ, r"(?i)faq|question");
    let mut blocks: Vec<Block> = vec![];
    let mut freq: OMap<i64> = OMap::default();
    for e in ev {
        if let Ev::Cta(t) = e {
            let n = freq.get(t).copied().unwrap_or(0);
            freq.insert(t.clone(), n + 1);
        }
    }
    let mut fe: Vec<(String, i64)> = freq.entries().map(|(k, n)| (k.clone(), *n)).collect();
    fe.sort_by_key(|a| std::cmp::Reverse(a.1));
    let cta = fe.first().map(|x| x.0.clone()).unwrap_or_default();
    let h1 = ev.iter().position(|e| matches!(e, Ev::H(1, _)));
    let start = h1.unwrap_or(0);
    let mut i = start;
    if let Some(h1) = h1 {
        if let Ev::H(_, t) = &ev[h1] {
            blocks.push(block("H1", short(t, 80), String::new()));
        }
        let mut j = h1 + 1;
        while j < ev.len() && !matches!(ev[j], Ev::H(..)) {
            match &ev[j] {
                Ev::P(t) if !blocks.iter().any(|b| b.0 == "P") => blocks.push(block(
                    "P",
                    short(t, 48),
                    format!("~{} words", round_w(words(t) as f64)),
                )),
                Ev::Img(t) if !blocks.iter().any(|b| b.0 == "IMG") => blocks.push(block(
                    "IMG",
                    short(if t.is_empty() { "Picture" } else { t }, 48),
                    "under the title".into(),
                )),
                Ev::Cta(t) if blocks[0].2.is_empty() => {
                    blocks[0].2 = format!("“{}” beside it", short(t, 30))
                }
                Ev::Table(rows, t) => blocks.push(block(
                    "TBL",
                    short(if t.is_empty() { "Table" } else { t }, 48),
                    format!("{rows} rows"),
                )),
                _ => {}
            }
            j += 1;
        }
        i = h1 + 1;
    }
    while i < ev.len() && blocks.len() < 10 {
        if let Ev::H(2, et) = &ev[i] {
            let (mut h3, mut li, mut ol, mut faq, mut w) = (0, 0, 0, 0, 0usize);
            let mut j = i + 1;
            while j < ev.len() {
                match &ev[j] {
                    Ev::H(l, _) if *l <= 2 => break,
                    Ev::H(_, t) => {
                        h3 += 1;
                        if QEND.is_match(t) {
                            faq += 1;
                        }
                    }
                    Ev::Li(o) => {
                        li += 1;
                        if *o {
                            ol += 1;
                        }
                    }
                    Ev::Faq => faq += 1,
                    Ev::P(t) => w += words(t),
                    _ => {}
                }
                j += 1;
            }
            let is_faq = FAQ.is_match(et) || faq >= 3;
            let note = if is_faq && (faq > 0 || h3 > 0) {
                format!("{} FAQs", if faq > 0 { faq } else { h3 })
            } else if ol >= 2 {
                format!("{ol} steps")
            } else if h3 >= 2 {
                format!("{h3} subheads")
            } else if li >= 3 {
                format!("{li} points")
            } else if w > 0 {
                format!("~{} words", round_w(w as f64))
            } else {
                String::new()
            };
            blocks.push(block("H2", short(et, 70), note));
            for x in ev.iter().take(j).skip(i + 1) {
                if blocks.len() >= 10 {
                    break;
                }
                if let Ev::Table(rows, t) = x {
                    blocks.push(block(
                        "TBL",
                        short(if t.is_empty() { et } else { t }, 48),
                        format!("{rows} rows"),
                    ));
                }
            }
            i = j - 1;
        }
        i += 1;
    }
    if !cta.is_empty() && blocks.len() < 11 {
        blocks.push(block("CTA", short(&cta, 48), "button".into()));
    }
    let mut where_ = "";
    if !cta.is_empty() {
        let at: Vec<usize> = ev
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Ev::Cta(t) if *t == cta))
            .map(|(k, _)| k)
            .collect();
        let n = ev.len() as f64;
        let early = at
            .iter()
            .any(|k| (*k as f64) <= ((start + 3) as f64).max(n * 0.25));
        let late = at.iter().any(|k| (*k as f64) >= n * 0.7);
        where_ = if early && late {
            " (above the fold and at the end)"
        } else if early {
            " (above the fold)"
        } else if late {
            " (end of page)"
        } else {
            ""
        };
    }
    json!({ "url": url, "words": jn(round_w(n_words as f64)), "links": links.len(), "schema": schema, "linksTo": links_words(links),
        "cta": if cta.is_empty() { String::new() } else { format!("{}{where_}", short(&cta, 48)) },
        "blocks": blocks.into_iter().map(|b| json!({ "tag": b.0, "text": b.1, "note": b.2 })).collect::<Vec<_>>() })
}

fn path_norm(p: &str) -> String {
    let t = p.trim_end_matches('/');
    if t.is_empty() {
        "/".into()
    } else {
        t.to_owned()
    }
}

struct Cap {
    tag: String,
    attrs: String,
    text: String,
}
struct HtmlState<'a> {
    open: Vec<Cap>,
    ev: Vec<Ev>,
    table: Option<(i64, String)>,
    links: Vec<String>,
    base: Option<url::Url>,
    here: String,
    domain: &'a str,
}
impl HtmlState<'_> {
    fn close(&mut self, tag: &str) {
        lazy_re!(HREF, r#"(?i)\bhref=["']([^"'#]+)["']"#);
        lazy_re!(BTNISH, r"(?i)\b(btn|button|cta)\b");
        lazy_re!(ARROW, r"\s*[→›>]+$");
        let Some(i) = self.open.iter().rposition(|c| c.tag == tag) else {
            return;
        };
        let c = self.open.remove(i);
        let t = clean(&c.text);
        if tag.len() == 2 && tag.starts_with('h') && tag.as_bytes()[1].is_ascii_digit() {
            if !t.is_empty() {
                self.ev.push(Ev::H((tag.as_bytes()[1] - b'0') as usize, t));
            }
        } else if tag == "p" {
            if words(&t) >= 4 {
                self.ev.push(Ev::P(t));
            }
        } else if tag == "summary" {
            self.ev.push(Ev::Faq);
        } else if tag == "caption" {
            if let Some(tb) = self.table.as_mut() {
                tb.1 = t;
            }
        } else if tag == "a" || tag == "button" {
            if tag == "a"
                && let Some(h) = HREF.captures(&c.attrs)
                && let Some(u) = self.base.as_ref().and_then(|b| b.join(&h[1]).ok())
            {
                let p = path_norm(u.path());
                if host_of(u.as_str()) == self.domain && p != self.here && !self.links.contains(&p)
                {
                    self.links.push(p);
                }
            }
            let buttonish = tag == "button" || BTNISH.is_match(&c.attrs);
            if !t.is_empty()
                && u16len(&t) <= 40
                && ((buttonish && words(&t) <= 6) || (CTA_WORDS.is_match(&t) && words(&t) <= 5))
            {
                self.ev.push(Ev::Cta(ARROW.replace(&t, "").into_owned()));
            }
        }
    }
}

/// A page's outline from its HTML: the main content only.
pub fn parse_outline_html(html: &str, url: &str, domain: &str) -> Value {
    static DROP: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r"(?is)<(script|style|noscript|svg|template|iframe)\b.*?</\1>")
            .expect("re")
    });
    static CHROME: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r"(?is)<(nav|header|footer|aside)\b.*?</\1>").expect("re")
    });
    lazy_re!(COMMENT, r"(?s)<!--.*?-->");
    lazy_re!(MAIN, r"(?is)<main\b.*?</main>");
    lazy_re!(TOK, r"<(/?)([a-zA-Z][a-zA-Z0-9]*)\b([^>]*)>|([^<]+)");
    lazy_re!(CAPS, r"^(h[1-6]|p|a|button|summary|caption)$");
    lazy_re!(HP, r"^(h[1-6]|p)$");
    lazy_re!(ALT, r#"(?i)\balt=["']([^"']*)["']"#);
    lazy_re!(BLOCKY, r"^(div|section|li|td|th|article)$");
    let schema = schema_types(html);
    let body = COMMENT.replace_all(html, "").into_owned();
    let body = DROP.replace_all(&body, " ").into_owned();
    let body = match MAIN.find(&body) {
        Some(m) => m.as_str().to_owned(),
        None => CHROME.replace_all(&body, " ").into_owned(),
    };
    let base = url::Url::parse(url).ok();
    let mut st = HtmlState {
        open: vec![],
        ev: vec![],
        table: None,
        links: vec![],
        here: base
            .as_ref()
            .map(|u| path_norm(u.path()))
            .unwrap_or_default(),
        base,
        domain,
    };
    let mut lists: Vec<bool> = vec![];
    let mut all = String::new();
    for m in TOK.captures_iter(&body) {
        if let Some(t) = m.get(4) {
            let t = t.as_str();
            all.push_str(t);
            for c in st.open.iter_mut() {
                c.text.push_str(t);
            }
            continue;
        }
        let end = &m[1] == "/";
        let tag = m[2].to_lowercase();
        let attrs = m.get(3).map_or("", |x| x.as_str()).to_owned();
        if !end {
            if HP.is_match(&tag) {
                let n = st.open.iter().filter(|c| c.tag == "p").count();
                for _ in 0..n {
                    st.close("p");
                }
            }
            if CAPS.is_match(&tag) {
                st.open.push(Cap {
                    tag,
                    attrs,
                    text: String::new(),
                });
            } else if tag == "table" {
                st.table = Some((0, String::new()));
            } else if tag == "tr" && st.table.is_some() {
                if let Some(t) = st.table.as_mut() {
                    t.0 += 1;
                }
            } else if tag == "ol" || tag == "ul" {
                lists.push(tag == "ol");
            } else if tag == "li" {
                st.ev.push(Ev::Li(lists.last().copied().unwrap_or(false)));
            } else if tag == "img" && !st.ev.iter().any(|e| matches!(e, Ev::Img(_))) {
                let alt = ALT
                    .captures(&attrs)
                    .and_then(|a| a.get(1).map(|x| x.as_str().to_owned()))
                    .unwrap_or_default();
                st.ev.push(Ev::Img(clean(&alt)));
            } else if tag == "br" {
                all.push(' ');
                for c in st.open.iter_mut() {
                    c.text.push(' ');
                }
            }
        } else {
            if CAPS.is_match(&tag) {
                st.close(&tag);
            } else if tag == "table" && st.table.is_some() {
                if let Some((rows, cap)) = st.table.take()
                    && rows != 0
                {
                    st.ev
                        .push(Ev::Table(if rows > 1 { rows - 1 } else { rows }, cap));
                }
            } else if tag == "ol" || tag == "ul" {
                lists.pop();
            }
            if BLOCKY.is_match(&tag) {
                all.push(' ');
                for c in st.open.iter_mut() {
                    c.text.push(' ');
                }
            }
        }
    }
    let rest: Vec<String> = st.open.iter().rev().map(|c| c.tag.clone()).collect();
    for t in rest {
        st.close(&t);
    }
    outline_from(&st.ev, url, words(&clean(&all)), &st.links, schema)
}

/// A page's outline from the page reader's text (markdown).
pub fn parse_outline_text(md: &str, url: &str, domain: &str) -> Value {
    lazy_re!(LINK, r"\[([^\]]*)\]\(([^)\s]+)[^)]*\)");
    lazy_re!(TABLE_SEP, r"^\|[\s:|-]+\|?$");
    lazy_re!(HEAD, r"^(#{1,6})\s+(.*)$");
    lazy_re!(LINKTXT, r"\[([^\]]*)\]\([^)]*\)");
    lazy_re!(HMARKS, r"[*_`#]");
    lazy_re!(LI, r"^(\d+[.)]|[-*+])\s+");
    lazy_re!(IMGLINK, r"!?\[([^\]]*)\]\([^)]*\)");
    lazy_re!(PMARKS, r"[*_`>]");
    lazy_re!(TMARKS, r"[#*_`>|-]");
    let mut ev: Vec<Ev> = vec![];
    let mut links: Vec<String> = vec![];
    let base = url::Url::parse(url).ok();
    let mut table = 0i64;
    let mut para = String::new();
    let flush = |para: &mut String, ev: &mut Vec<Ev>| {
        if !para.is_empty() && words(para) >= 4 {
            ev.push(Ev::P(para.clone()));
        }
        para.clear();
    };
    for raw in md.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw).trim();
        for l in LINK.captures_iter(line) {
            if let Some(b) = &base
                && let Ok(u) = b.join(&l[2])
                && host_of(u.as_str()) == domain
                && u.path() != b.path()
            {
                let p = path_norm(u.path());
                if !links.contains(&p) {
                    links.push(p);
                }
            }
            let t = clean(&l[1]);
            if !t.is_empty() && CTA_WORDS.is_match(&t) && words(&t) <= 5 {
                ev.push(Ev::Cta(t));
            }
        }
        if line.starts_with('|') {
            flush(&mut para, &mut ev);
            if !TABLE_SEP.is_match(line) {
                table += 1;
            }
            continue;
        }
        if table != 0 {
            ev.push(Ev::Table((table - 1).max(1), String::new()));
            table = 0;
        }
        if let Some(h) = HEAD.captures(line) {
            flush(&mut para, &mut ev);
            let txt = LINKTXT.replace_all(&h[2], "$1");
            let txt = HMARKS.replace_all(&txt, "");
            ev.push(Ev::H(h[1].len(), clean(&txt)));
            continue;
        }
        if let Some(li) = LI.captures(line) {
            flush(&mut para, &mut ev);
            ev.push(Ev::Li(li[1].bytes().any(|c| c.is_ascii_digit())));
            continue;
        }
        if line.is_empty() {
            flush(&mut para, &mut ev);
            continue;
        }
        if !para.is_empty() {
            para.push(' ');
        }
        let x = IMGLINK.replace_all(line, "$1");
        para.push_str(&PMARKS.replace_all(&x, ""));
    }
    flush(&mut para, &mut ev);
    if table != 0 {
        ev.push(Ev::Table((table - 1).max(1), String::new()));
    }
    let text = IMGLINK.replace_all(md, "$1");
    let text = TMARKS.replace_all(&text, " ");
    outline_from(&ev, url, words(&text), &links, vec![])
}

fn looks_blocked(html: &str) -> bool {
    lazy_re!(
        B,
        r"(?i)(just a moment|attention required|access denied|verify you are human|enable javascript and cookies|captcha)"
    );
    u16len(html) < 600 || B.is_match(&u16slice(html, 4000))
}

async fn fetch_html(net: &dyn Net, url: &str) -> Option<String> {
    let r = get_public(
        net,
        url,
        "text/html,application/xhtml+xml",
        8_000_000,
        20_000,
    )
    .await?;
    if !r.content_type.to_lowercase().contains("html") {
        return None;
    }
    let t = r.text();
    (!looks_blocked(&t)).then_some(t)
}

/// The paid page reader: HTML when it returns it, else its text; and what it cost.
async fn extract(net: &dyn Net, company: &str, url: &str) -> (Option<String>, Option<String>, f64) {
    lazy_re!(HTMLISH, r"(?is)<[a-z].*>");
    let c = DataCall::post(
        "treg.web.extract",
        json!({ "url": url }),
        company,
        format!("structure:{url}:{}", period()),
        PAGE_MAX_USD,
    );
    let Ok(r) = net.data(c).await else {
        return (None, None, 0.0);
    };
    let p = r
        .body
        .pointer("/output/pages/0")
        .filter(|v| !v.is_null())
        .or_else(|| r.body.pointer("/pages/0"))
        .filter(|v| !v.is_null());
    let ok = (200..300).contains(&r.status) && !r.treg_error && p.is_some_and(super::net::truthy);
    let pick = |vals: [Option<&Value>; 4]| {
        vals.into_iter().flatten().find_map(|v| {
            v.as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
        })
    };
    let (html, text) = match p.filter(|_| ok) {
        Some(p) => (
            pick([
                p.get("html"),
                p.get("raw_html"),
                p.get("cleaned_html"),
                p.get("raw"),
            ]),
            pick([
                p.get("markdown"),
                p.get("content"),
                p.get("text"),
                p.is_string().then_some(p),
            ]),
        ),
        None => (None, None),
    };
    (html.filter(|h| HTMLISH.is_match(h)), text, r.cost_usd)
}

/// One sample page: a free fetch first; when that's blocked, the paid page reader.
pub async fn read_outline(
    net: &dyn Net,
    company: &str,
    domain: &str,
    path: &str,
) -> (Option<Value>, f64) {
    let url = format!("https://{domain}{path}");
    let free = fetch_html(net, &url).await;
    if let Some(f) = &free {
        let o = parse_outline_html(f, &url, domain);
        if o["blocks"].as_array().map_or(0, Vec::len) >= 2 {
            return (Some(o), 0.0);
        }
    }
    let (html, text, usd) = extract(net, company, &url).await;
    if let Some(h) = html {
        return (Some(parse_outline_html(&h, &url, domain)), usd);
    }
    if let Some(t) = text {
        let mut o = parse_outline_text(&t, &url, domain);
        if let Some(f) = &free {
            o["schema"] = json!(schema_types(f));
        }
        return (Some(o), usd);
    }
    (None, usd)
}

/// Which pages to read: one sample per pattern, then the biggest other sections by traffic, up to PAGE_READS.
pub fn samples_to_read(s: &Value, c: &Counts) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for p in s["patterns"].as_array().into_iter().flatten() {
        if let Some(sample) = p["sample"].as_str()
            && !sample.is_empty()
            && p["kind"] != "lang"
        {
            out.push((
                p["section"].as_str().unwrap_or("").to_owned(),
                sample.to_owned(),
            ));
        }
    }
    for f in s["folders"].as_array().into_iter().flatten() {
        if out.len() >= PAGE_READS {
            break;
        }
        let path = f["path"].as_str().unwrap_or("");
        if f["pattern"] == Value::Bool(true)
            || path == "Other"
            || f["kind"] == "lang"
            || out.iter().any(|o| o.0 == path)
        {
            continue;
        }
        let top = f["kids"]
            .as_array()
            .and_then(|k| k.iter().find(|k| k["page"] == Value::Bool(true)))
            .and_then(|k| k["path"].as_str().map(str::to_owned))
            .or_else(|| {
                if path.ends_with('/') {
                    c.folders.get(path).and_then(|f| f.s.first().cloned())
                } else {
                    Some(path.to_owned())
                }
            });
        if let Some(top) = top.filter(|t| !t.is_empty()) {
            out.push((path.to_owned(), top));
        }
    }
    out.truncate(PAGE_READS);
    out
}

// ---- 5. Takeaways ---------------------------------------------------------------------------------------------------

/// Many pages, little traffic: not worth copying.
pub fn not_worth_copying(f: &Value, total: Option<f64>) -> bool {
    f["pages"].as_f64().unwrap_or(0.0) >= 500.0
        && share_of(Some(f["traffic"].as_f64().unwrap_or(0.0)), total).unwrap_or(0.0) < 2.0
}

pub fn takeaway_prompt(theirs: &Value, mine: Option<&Value>, company: &str) -> String {
    let pct_of = |t: &Value, tot: &Value| -> Value {
        match (t.as_f64(), tot.as_f64()) {
            (Some(t), Some(tot)) if tot != 0.0 => jn(js_round(t / tot * 1000.0) / 10.0),
            _ => Value::Null,
        }
    };
    let site = |s: Option<&Value>| -> Value {
        let Some(s) = s.filter(|s| !s.is_null()) else {
            return Value::Null;
        };
        json!({
            "domain": s["domain"], "pages": s["pages"], "searchTraffic": s["traffic"],
            "sections": s["folders"].as_array().into_iter().flatten().map(|f| json!({ "path": f["path"], "kind": f["kind"], "pages": f["pages"],
                "trafficShare": pct_of(&f["traffic"], &s["traffic"]), "keywords": f["kw"], "pattern": f["pattern"] == Value::Bool(true) })).collect::<Vec<_>>(),
            "patterns": s["patterns"].as_array().into_iter().flatten().map(|p| json!({ "shape": p["shape"], "section": p["section"], "pages": p["pages"],
                "trafficShare": pct_of(&p["traffic"], &s["traffic"]), "since": p["since"],
                "samplePage": if super::net::truthy(&p["outline"]) { let o = &p["outline"]; json!({
                    "outline": o["blocks"].as_array().into_iter().flatten().map(|b| {
                        let note = b["note"].as_str().unwrap_or("");
                        format!("{} {}{}", b["tag"].as_str().unwrap_or(""), b["text"].as_str().unwrap_or(""), if note.is_empty() { String::new() } else { format!(" ({note})") })
                    }).collect::<Vec<_>>(),
                    "words": o["words"], "internalLinks": o["links"], "schema": o["schema"], "callToAction": o["cta"] }) } else { Value::Null } })).collect::<Vec<_>>(),
        })
    };
    [
        format!("{} want to learn from how a competitor has structured its website.", if company.is_empty() { "We" } else { company }),
        "Below: the competitor's site structure (sections, page patterns made from one template, share of their search traffic, one sample page per pattern) and ours.".into(),
        "Write 3 to 5 takeaways: what they built, how much search traffic it brings, how the pages are built, and what we have. Each under 25 words, plain words, numbers only from the data below, never invented.".into(),
        "Lead with what brings them the most traffic that we lack or have little of. Include a section with many pages and under 2% of traffic as not worth copying, if there is one.".into(),
        r#"Reply with JSON only: {"takeaways":[{"text":"…","section":"<the section path from the data>","action":"plan|skip|none"}]}. action: plan = worth building ourselves, skip = not worth copying, none = just a fact."#.into(),
        String::new(),
        format!("Competitor: {}", site(Some(theirs))),
        format!("Us: {}", site(mine)),
    ]
    .join("\n")
}

/// One takeaway as the AI wrote it (zod `Reply`).
#[derive(Debug, Clone)]
pub struct RawTake {
    pub text: String,
    pub section: String,
    pub action: String,
}

fn parse_json(text: &str) -> Result<Value, String> {
    lazy_re!(FENCE, r"(?i)```(?:json)?");
    let t = FENCE.replace_all(text, "");
    let (Some(a), Some(b)) = (t.find('{'), t.rfind('}')) else {
        return Err("no JSON object in the reply".into());
    };
    if b <= a {
        return Err("no JSON object in the reply".into());
    }
    serde_json::from_str(&t[a..=b]).map_err(|e| e.to_string())
}
/// The zod check: 1–6 takeaways, each a non-empty text, section and action strings (defaults "" and "plan").
pub fn parse_reply(text: &str) -> Result<Vec<RawTake>, String> {
    let v = parse_json(text)?;
    let list = v["takeaways"].as_array().ok_or("takeaways: Required")?;
    if list.is_empty() || list.len() > 6 {
        return Err("takeaways: Array must contain between 1 and 6 element(s)".into());
    }
    list.iter()
        .map(|t| {
            let s = |k: &str, d: &str| -> Result<String, String> {
                match t.get(k) {
                    None => Ok(d.into()),
                    Some(Value::String(s)) => Ok(s.clone()),
                    _ => Err(format!("{k}: Expected string")),
                }
            };
            let text = match t.get("text") {
                Some(Value::String(s)) if !s.is_empty() => s.clone(),
                _ => return Err("text: Expected a non-empty string".into()),
            };
            Ok(RawTake {
                text,
                section: s("section", "")?,
                action: s("action", "plan")?,
            })
        })
        .collect()
}

/// The AI's takeaways, each tied to a section.
pub fn shape_takeaways(raw: &[RawTake], s: &Value) -> Value {
    lazy_re!(LANGISH, r"\{lang\}|^/[a-z]{2}/\s");
    let folders = s["folders"].as_array().cloned().unwrap_or_default();
    let patterns = s["patterns"].as_array().cloned().unwrap_or_default();
    let total = s["traffic"].as_f64();
    Value::Array(
        raw.iter()
            .take(5)
            .map(|t| {
                let sec = t.section.trim();
                let f = folders
                    .iter()
                    .find(|x| x["path"] == sec)
                    .or_else(|| if LANGISH.is_match(sec) { folders.iter().find(|x| x["kind"] == "lang") } else { None })
                    .or_else(|| {
                        folders.iter().find(|x| {
                            let p = x["path"].as_str().unwrap_or("");
                            !sec.is_empty() && p != "/" && p != "Other" && (p.starts_with(sec) || sec.starts_with(p))
                        })
                    });
                let p = patterns.iter().find(|x| f.is_some_and(|f| x["section"] == f["path"]) || x["shape"] == sec);
                let skip = t.action == "skip" || f.is_some_and(|f| not_worth_copying(f, total));
                let kind = f.map(|f| f["kind"].clone()).or_else(|| p.map(|p| p["kind"].clone())).filter(super::net::truthy);
                let keywords: Vec<Value> = if skip || t.action == "none" { vec![] } else { p.and_then(|p| p["keywords"].as_array().cloned()).unwrap_or_default() };
                let mut o = json!({ "text": t.text.trim(), "section": f.map_or(json!(t.section), |f| f["path"].clone()) });
                if let Some(k) = kind {
                    o["kind"] = k;
                }
                if skip {
                    o["skip"] = json!(true);
                }
                if !keywords.is_empty() {
                    o["keywords"] = json!(keywords);
                }
                o
            })
            .collect(),
    )
}

fn waiting(e: &gtm_ai::Error) -> String {
    lazy_re!(
        WAITING,
        r"(?i)not connected|signed out|not used with WRITER"
    );
    if e.not_connected || WAITING.is_match(&e.message) {
        "waiting_ai"
    } else {
        "failed"
    }
    .into()
}

/// Takeaways on the company's AI: `(status, takeaways)`.
pub async fn write_takeaways(
    net: &dyn Net,
    company: &str,
    user: &str,
    theirs: &Value,
    mine: Option<&Value>,
    company_name: &str,
) -> (String, Option<Value>) {
    let prompt = takeaway_prompt(theirs, mine, company_name);
    let system = "You are the company's own marketing assistant. Reply with JSON only. Never name a data supplier.";
    let reply = match net
        .write(user, company, &prompt, Some(system), 180_000)
        .await
    {
        Ok(r) => r,
        Err(e) => return (waiting(&e), None),
    };
    let e = match parse_reply(&reply) {
        Ok(r) => return ("done".into(), Some(shape_takeaways(&r, theirs))),
        Err(e) => e,
    };
    let again = format!(
        "{prompt}\n\nYour last reply wasn't valid JSON in that shape ({}). Reply again with the JSON only.",
        u16slice(&e, 120)
    );
    match net
        .write(user, company, &again, Some(system), 180_000)
        .await
    {
        Ok(r) => match parse_reply(&r) {
            Ok(r) => ("done".into(), Some(shape_takeaways(&r, theirs))),
            Err(_) => ("failed".into(), None),
        },
        Err(e) => (waiting(&e), None),
    }
}

// ---- 6. The run -------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct RunOpts {
    pub why: String,
    pub user_id: Option<String>,
    pub domains: Option<Vec<String>>,
    pub force: bool,
}

/// One research keyword row as structure reads it (`{ k, url, t: Number(t) || 0, brand: !!brand }`).
pub fn row_of(k: &Value) -> Row {
    let t = match &k["t"] {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => 0.0,
    };
    Row {
        k: k["k"].as_str().map(str::to_owned),
        url: k["url"].as_str().unwrap_or("").to_owned(),
        t: if t.is_nan() { 0.0 } else { t },
        brand: super::net::truthy(&k["brand"]),
    }
}

/// The latest research per site, in the company's main market (else any market it has).
async fn research(
    c: &Comp,
    company: &str,
    main: &str,
) -> Result<HashMap<String, Research>, sqlx::Error> {
    let latest: Option<String> =
        sqlx::query_scalar("select max(period) from competitor_snapshots where company_id = $1")
            .bind(company)
            .fetch_one(&c.db)
            .await?;
    let mut out = HashMap::new();
    let Some(latest) = latest else { return Ok(out) };
    let mut rows: Vec<(String, String, Value, Value)> = sqlx::query_as("select market, domain, metrics, keywords from competitor_snapshots where company_id = $1 and period = $2")
        .bind(company)
        .bind(&latest)
        .fetch_all(&c.db)
        .await?;
    rows.sort_by_key(|r| std::cmp::Reverse(r.0 == main));
    for (_, domain, metrics, keywords) in rows {
        if out.contains_key(&domain) {
            continue;
        }
        let traffic = metrics["traffic"].as_f64().filter(|t| *t != 0.0);
        out.insert(
            domain,
            Research {
                keywords: keywords
                    .as_array()
                    .map(|a| a.iter().map(row_of).collect())
                    .unwrap_or_default(),
                traffic,
            },
        );
    }
    Ok(out)
}

fn now_iso() -> String {
    super::net::iso(chrono::Utc::now())
}

struct Save<'a> {
    company: &'a str,
    per: &'a str,
    why: &'a str,
}
impl Save<'_> {
    #[allow(clippy::too_many_arguments)]
    async fn row(
        &self,
        c: &Comp,
        domain: &str,
        mine: bool,
        counts: &Counts,
        outlines: &Map<String, Value>,
        usd: f64,
        status: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "insert into competitor_structure (company_id, domain, period, mine, counts, outlines, takeaways, take_status, cost_usd, why, at)
             values ($1,$2,$3,$4,$5::jsonb,$6::jsonb,null,$7,$8,$9,now())
             on conflict (company_id, domain, period) do update set mine = excluded.mine, counts = excluded.counts, outlines = excluded.outlines,
               take_status = excluded.take_status, cost_usd = competitor_structure.cost_usd + excluded.cost_usd, why = excluded.why, at = now()",
        )
        .bind(self.company)
        .bind(domain)
        .bind(self.per)
        .bind(mine)
        .bind(counts.to_value())
        .bind(Value::Object(outlines.clone()))
        .bind(status)
        .bind(usd)
        .bind(self.why)
        .execute(&c.db)
        .await?;
        Ok(())
    }
}

async fn set_takeaways(
    c: &Comp,
    company: &str,
    domain: &str,
    per: &str,
    t: &Option<Value>,
    status: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("update competitor_structure set takeaways = $4::jsonb, take_status = $5 where company_id = $1 and domain = $2 and period = $3")
        .bind(company)
        .bind(domain)
        .bind(per)
        .bind(t.clone())
        .bind(status)
        .execute(&c.db)
        .await?;
    Ok(())
}

/// The country competitors are read in ("" when it has to be picked: then whatever was read before is shown).
fn main_market(doc: &Value) -> String {
    super::search_research::competitor_market(doc).unwrap_or_default()
}
fn company_name(doc: &Value) -> String {
    doc.pointer("/context/company")
        .filter(|v| !v.is_null())
        .map(super::net::js_str)
        .unwrap_or_default()
}
fn site_of(doc: &Value) -> String {
    host_of(
        &doc.pointer("/context/site")
            .filter(|v| !v.is_null())
            .map(super::net::js_str)
            .unwrap_or_default(),
    )
}

/// Node `runStructure`: `{ status, sites, usd, note, error? }`.
pub async fn run_structure(c: &Comp, company: &str, o: RunOpts) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let net = c.net();
    let nothing = json!({ "status": "nothing", "sites": 0, "usd": 0, "note": "" });
    let Some(doc) = c.search_doc(company).await.map_err(e)? else {
        return Ok(nothing);
    };
    let site = site_of(&doc);
    if site.is_empty() {
        return Ok(nothing);
    }
    // Takeaways an interrupted run left `writing` (their sites saved and paid for, the AI not finished): written now
    // from the saved read, before anything else, since a fill skips sites already saved.
    resume_takeaways(
        c,
        company,
        o.user_id
            .as_deref()
            .filter(|u| !u.is_empty())
            .unwrap_or("system"),
        20,
    )
    .await?;
    let rivals: Vec<String> = super::net::competitors_on(&doc)
        .into_iter()
        .filter(|d| !d.is_empty() && *d != site)
        .collect();
    let mut want: Vec<String> = match &o.domains {
        Some(d) if !d.is_empty() => d
            .iter()
            .map(|x| host_of(x))
            .filter(|d| rivals.contains(d))
            .collect(),
        _ => rivals.clone(),
    };
    // The operation: the same run after a restart adopts its hold and skips the sites it finished.
    let key = {
        let mut w = want.clone();
        w.sort();
        let rest = format!("{}|{}|{}", o.why, o.force, w.join(","));
        move |per: &str| format!("structure|{company}|{per}|{rest}")
    };
    let per = crate::recovery::period_for(&c.db, &key).await.map_err(e)?;
    let op_key = key(&per);
    let have: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select domain from competitor_structure where company_id = $1 and period = $2",
    )
    .bind(company)
    .bind(&per)
    .fetch_all(&c.db)
    .await
    .map_err(e)?
    .into_iter()
    .collect();
    if !o.force {
        want.retain(|d| !have.contains(d));
    }
    let own_due = !have.contains(&site) || o.force;
    if want.is_empty() && !own_due {
        return Ok(nothing);
    }
    let user = o
        .user_id
        .clone()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "system".into());
    let mut hold: Option<String> = None;
    let mut op: Option<crate::recovery::Op> = None;
    let mut done_before = 0;
    if !want.is_empty() {
        let Some(mut o2) = crate::recovery::Op::begin(&c.db, &op_key, company, "structure")
            .await
            .map_err(e)?
        else {
            return Ok(nothing);
        };
        want.retain(|d| !o2.is_done(d));
        done_before = o2.done.len();
        if want.is_empty() && done_before == 0 {
            o2.finish().await;
        } else {
            hold = match o2.hold.clone() {
                Some(h) => Some(h),
                None if want.is_empty() => None,
                None => {
                    let reference = format!(
                        "structure:{per}:{}:{}",
                        o.why,
                        u16slice(&want.join(","), 200)
                    );
                    let r = o2
                        .hold_new(
                            gtm_engine::ledger::Reserve {
                                company,
                                user: &user,
                                agent: "search",
                                action_key: ACTION,
                                units: want.len() as f64,
                                reference: &reference,
                                credits: None,
                                why: &o.why,
                            },
                            c.credits,
                        )
                        .await;
                    match r {
                        Ok(h) => Some(h),
                        Err(err) => {
                            o2.pause().await;
                            return Err(err.to_string());
                        }
                    }
                }
            };
            op = Some(o2);
        }
    }
    // A run stopped by an error: refunded when nothing was finished, else kept for the retry (or the sweep) to settle.
    async fn stop_op(c: &Comp, op: Option<crate::recovery::Op>, hold: &Option<String>) {
        let Some(op) = op else { return };
        if op.done.is_empty() && op.usd_done <= 0.0 {
            if let Some(h) = hold {
                c.refund(h).await;
            }
            op.finish().await;
        } else {
            op.pause().await;
        }
    }
    let sv = Save {
        company,
        per: &per,
        why: &o.why,
    };
    let r = match research(c, company, &main_market(&doc)).await {
        Ok(r) => r,
        Err(err) => {
            stop_op(c, op, &hold).await;
            return Err(err.to_string());
        }
    };
    // Your own site first (free): its sitemap (Search Console clicks: not ported yet).
    let mine_s: Option<Value> = async {
        let own = if own_due {
            let own = count_sitemaps(net, &site, &CountOpts { keep_slugs: true, ..Default::default() }).await;
            if let Err(err) = sv.row(c, &site, true, &own, &Map::new(), 0.0, "none").await {
                eprintln!("structure own site: {err}");
                return None;
            }
            own
        } else {
            let v: Option<Value> = sqlx::query_scalar("select counts from competitor_structure where company_id = $1 and domain = $2 and period = $3")
                .bind(company)
                .bind(&site)
                .bind(&per)
                .fetch_optional(&c.db)
                .await
                .ok()
                .flatten();
            Counts::from_value(&v?)
        };
        Some(build_structure(BuildIn { domain: &site, mine: true, period: &per, at: &now_iso(), counts: Some(&own), research: r.get(&site), ..Default::default() }))
    }
    .await;
    let own_keywords: HashSet<String> = r
        .get(&site)
        .map(|x| {
            x.keywords
                .iter()
                .filter_map(|k| k.k.clone().filter(|k| !k.is_empty()))
                .collect()
        })
        .unwrap_or_default();

    let (mut usd, mut done, mut reads) = (0.0, 0, 0);
    let mut built: Vec<Value> = vec![];
    let run: Result<(), sqlx::Error> = async {
        for d in &want {
            let counts = count_sitemaps(net, d, &CountOpts::default()).await;
            let base = build_structure(BuildIn {
                domain: d,
                mine: false,
                period: &per,
                at: &now_iso(),
                counts: Some(&counts),
                research: r.get(d),
                own_keywords: Some(&own_keywords),
                ..Default::default()
            });
            let mut outlines = Map::new();
            let mut site_usd = 0.0;
            for (section, path) in samples_to_read(&base, &counts) {
                if site_usd > SITE_MAX_USD {
                    break;
                }
                let (outline, u) = read_outline(net, company, d, &path).await;
                site_usd += u;
                if let Some(ol) = outline {
                    outlines.insert(section, ol);
                    reads += 1;
                }
            }
            usd += site_usd;
            if counts.pages == 0 && outlines.is_empty() && !r.contains_key(d) {
                sv.row(c, d, false, &counts, &outlines, site_usd, "none")
                    .await?;
                if let Some(op) = op.as_mut() {
                    op.progress(site_usd, None).await?;
                }
                continue;
            }
            sv.row(c, d, false, &counts, &outlines, site_usd, "writing")
                .await?;
            // Saved with what it cost before the next site.
            if let Some(op) = op.as_mut() {
                op.progress(site_usd, Some(d)).await?;
            }
            built.push(build_structure(BuildIn {
                domain: d,
                mine: false,
                period: &per,
                at: &now_iso(),
                counts: Some(&counts),
                research: r.get(d),
                outlines: Some(&outlines),
                own_keywords: Some(&own_keywords),
                ..Default::default()
            }));
            done += 1;
        }
        Ok(())
    }
    .await;
    if let Err(err) = run {
        stop_op(c, op, &hold).await;
        return Err(err.to_string());
    }
    // The whole operation's cost, sites finished before a restart included.
    if let Some(op) = &op {
        usd = op.usd_done;
    }
    let usd = js_round(usd * 1e6) / 1e6;
    let done_all = done + done_before;
    if let Some(h) = &hold {
        if done_all == 0 {
            c.refund(h).await;
        } else {
            let note = format!(
                "{done_all} competitor{} · {reads} sample page{} read",
                if done_all == 1 { "" } else { "s" },
                if reads == 1 { "" } else { "s" }
            );
            c.settle(
                h,
                usd,
                if usd > 0.0 { None } else { Some(0.0) },
                Some(&note),
            )
            .await
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(op) = op {
        op.finish().await;
    }
    let name = company_name(&doc);
    for s in &built {
        let (status, t) = write_takeaways(
            net,
            company,
            &user,
            &with_you(s, mine_s.as_ref()),
            mine_s.as_ref(),
            &name,
        )
        .await;
        set_takeaways(
            c,
            company,
            s["domain"].as_str().unwrap_or(""),
            &per,
            &t,
            &status,
        )
        .await
        .map_err(e)?;
    }
    if !want.is_empty() && done == 0 {
        return Ok(
            json!({ "status": "failed", "sites": 0, "usd": jn(usd), "note": "", "error": "Couldn't read their sites this time." }),
        );
    }
    Ok(
        json!({ "status": "done", "sites": done, "usd": jn(usd), "note": format!("{done} competitor{} · {reads} sample pages", if done == 1 { "" } else { "s" }) }),
    )
}

/// Sites whose takeaways were left `writing` for more than `stale_minutes` (an interrupted run): written now from
/// their saved read, nothing read again. Returns how many.
pub async fn resume_takeaways(
    c: &Comp,
    company: &str,
    user: &str,
    stale_minutes: i32,
) -> Result<usize, String> {
    let left: Vec<String> = sqlx::query_scalar(
        "select distinct domain from competitor_structure where company_id = $1 and take_status = 'writing' and not mine
            and at < now() - make_interval(mins => $2)",
    )
    .bind(company)
    .bind(stale_minutes)
    .fetch_all(&c.db)
    .await
    .map_err(|e| e.to_string())?;
    for d in &left {
        rewrite_takeaways(c, company, d, user).await?;
    }
    Ok(left.len())
}

/// Node `rewriteTakeaways`: the take status.
pub async fn rewrite_takeaways(
    c: &Comp,
    company: &str,
    domain: &str,
    user: &str,
) -> Result<String, String> {
    let all = structures(c, company).await?;
    let d = host_of(domain);
    let Some(s) = all["sites"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|y| y["domain"] == d.as_str() && y["mine"] != Value::Bool(true))
        })
        .cloned()
    else {
        return Ok("none".into());
    };
    let doc = c
        .search_doc(company)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or(Value::Null);
    let per = s["period"].as_str().unwrap_or("").to_owned();
    sqlx::query("update competitor_structure set take_status = 'writing' where company_id = $1 and domain = $2 and period = $3")
        .bind(company)
        .bind(&d)
        .bind(&per)
        .execute(&c.db)
        .await
        .map_err(|e| e.to_string())?;
    let mine = (!all["mine"].is_null()).then_some(&all["mine"]);
    let (status, t) = write_takeaways(c.net(), company, user, &s, mine, &company_name(&doc)).await;
    set_takeaways(c, company, &d, &per, &t, &status)
        .await
        .map_err(|e| e.to_string())?;
    Ok(status)
}

type StoredRow = (
    String,
    String,
    bool,
    Value,
    Value,
    Option<Value>,
    String,
    String,
);

/// Node `structures(companyId)`: `{ period, mine, sites }` (with `slugs` still on; the route strips them).
pub async fn structures(c: &Comp, company: &str) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let rows: Vec<StoredRow> = sqlx::query_as(
        r#"select distinct on (domain) domain, period, mine, counts, outlines, takeaways, take_status, to_char(at, 'YYYY-MM-DD"T"HH24:MI:SS"Z"') as at
           from competitor_structure where company_id = $1 order by domain, period desc"#,
    )
    .bind(company)
    .fetch_all(&c.db)
    .await
    .map_err(e)?;
    if rows.is_empty() {
        return Ok(json!({ "period": null, "mine": null, "sites": [] }));
    }
    let doc = c
        .search_doc(company)
        .await
        .map_err(e)?
        .unwrap_or(Value::Null);
    let site = site_of(&doc);
    let on: HashSet<String> = super::net::competitors_on(&doc).into_iter().collect();
    let r = research(c, company, &main_market(&doc)).await.map_err(e)?;
    let own_keywords: HashSet<String> = r
        .get(&site)
        .map(|x| {
            x.keywords
                .iter()
                .filter_map(|k| k.k.clone().filter(|k| !k.is_empty()))
                .collect()
        })
        .unwrap_or_default();
    let build = |row: &StoredRow| {
        let counts = Counts::from_value(&row.3);
        build_structure(BuildIn {
            domain: &row.0,
            mine: row.2,
            period: &row.1,
            at: &row.7,
            counts: Some(&counts),
            research: r.get(&row.0),
            outlines: row.4.as_object(),
            own_keywords: Some(&own_keywords),
            takeaways: row.5.clone(),
            take_status: Some(row.6.clone()),
        })
    };
    let mine = rows.iter().find(|x| x.0 == site).map(build);
    let mut sites: Vec<Value> = rows
        .iter()
        .filter(|x| x.0 != site && on.contains(&x.0))
        .map(|x| with_you(&build(x), mine.as_ref()))
        .collect();
    sites.sort_by(|a, b| {
        b["traffic"]
            .as_f64()
            .unwrap_or(0.0)
            .partial_cmp(&a["traffic"].as_f64().unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let period = rows.iter().map(|x| x.1.clone()).max();
    Ok(json!({ "period": period, "mine": mine, "sites": sites }))
}

/// Node `afterResearch`: competitors not yet read this month (free when nothing new).
pub async fn after_research(
    c: &Comp,
    company: &str,
    why: &str,
    user: Option<&str>,
) -> Result<Option<Value>, String> {
    let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty());
    if set("SKIP_ASK_READ") || set("SKIP_STRUCTURE") {
        return Ok(None);
    }
    run_structure(
        c,
        company,
        RunOpts {
            why: why.into(),
            user_id: user.map(str::to_owned),
            ..Default::default()
        },
    )
    .await
    .map(Some)
}
