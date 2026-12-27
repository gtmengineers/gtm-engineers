//! `lib/lp-proof.ts`: the proof library (case studies, logos, quotes, stats, assets), picking proof for a section,
//! number and competitor checks, and cleaning untrusted input into an item. Items are `serde_json::Value` objects
//! shaped like the TS `ProofItem`.
use crate::lp::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const PROOF_KINDS: [&str; 5] = ["case", "logo", "quote", "stat", "asset"];
pub fn proof_kind_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "case" => "Case study",
        "logo" => "Customer logo",
        "quote" => "Quote",
        "stat" => "Stat",
        "asset" => "Ebook or report",
        _ => return None,
    })
}
/// Size buckets (employees): key, label, min, max.
pub const SIZES: [(&str, &str, f64, f64); 5] = [
    ("1-50", "1–50", 1., 50.),
    ("51-200", "51–200", 51., 200.),
    ("201-1000", "201–1,000", 201., 1000.),
    ("1001-5000", "1,001–5,000", 1001., 5000.),
    ("5000+", "5,000+", 5001., f64::INFINITY),
];
pub const STAGES: [(&str, &str); 6] = [
    ("target", "Target"),
    ("aware", "Aware"),
    ("interested", "Interested"),
    ("sales", "With sales"),
    ("opportunity", "Opportunity"),
    ("won", "Customer"),
];

pub(crate) fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex")
}
macro_rules! lazy_re {
    ($name:ident, $p:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| re($p));
    };
}
/// JS `\s` as a character class body.
pub(crate) const WS: &str = r"\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}";

fn norm(v: &str) -> String {
    js::trim(v).to_lowercase()
}
fn sv(p: &Value, k: &str) -> String {
    js::s(&p[k])
}

// ---- approval ------------------------------------------------------------------------------------------------------------
lazy_re!(
    HTTPS_OK,
    &format!(r#"(?i)^https?://[^{WS}"'<>]+\.[^{WS}"'<>]+$"#)
);
pub fn https_ok(s: &Value) -> bool {
    HTTPS_OK.is_match(js::trim(&js::s(s)))
}
/// Why it can't be approved (or None).
pub fn approval_problem(p: &Value) -> Option<String> {
    if !https_ok(&p["source"]) {
        return Some("Add the source link to approve".into());
    }
    let kind = sv(p, "kind");
    let t = |k: &str| !js::trim(&sv(p, k)).is_empty();
    let m = if kind == "case" && !t("title") {
        "Add the headline"
    } else if kind == "quote" && !t("quote") {
        "Add the quote"
    } else if kind == "stat" && p["stats"].as_array().is_none_or(|a| a.is_empty()) {
        "Add the number"
    } else if kind == "logo" && !(t("customer") || t("title")) {
        "Add the company name"
    } else if kind == "asset" && !t("title") {
        "Add the title"
    } else {
        return None;
    };
    Some(m.into())
}
/// Approved, with a source: the only items pages may use.
pub fn usable(p: &Value) -> bool {
    js::truthy(&p["approved"]) && https_ok(&p["source"])
}

// ---- what an audience is about ---------------------------------------------------------------------------------------------
fn is_aud(r: &Value) -> bool {
    r["rules"].is_array()
}
/// The industries, titles, stages and size range an audience's rules name (all branches), plus `extra` (a partial Target).
pub fn target_of(a: Option<&Value>, extra: Option<&Value>) -> Value {
    let (mut ind, mut tit, mut st) = (Vec::new(), Vec::new(), Vec::new());
    let (mut smin, mut smax) = (Value::Null, Value::Null);
    fn walk(
        x: &Value,
        ind: &mut Vec<String>,
        tit: &mut Vec<String>,
        st: &mut Vec<String>,
        smin: &mut Value,
        smax: &mut Value,
    ) {
        for r in x["rules"].as_array().into_iter().flatten() {
            if is_aud(r) {
                walk(r, ind, tit, st, smin, smax);
                continue;
            }
            match r["field"].as_str() {
                Some("industry") => ind.extend(js::strs(&r["values"])),
                Some("title") => tit.extend(js::strs(&r["values"])),
                Some("stage") => st.extend(js::strs(&r["values"])),
                Some("size") => {
                    if !r["min"].is_null() {
                        *smin = r["min"].clone();
                    }
                    if !r["max"].is_null() {
                        *smax = r["max"].clone();
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(a) = a.filter(|a| !a.is_null()) {
        walk(a, &mut ind, &mut tit, &mut st, &mut smin, &mut smax);
    }
    let e = extra.cloned().unwrap_or(Value::Null);
    ind.extend(js::strs(&e["industries"]));
    tit.extend(js::strs(&e["titles"]));
    st.extend(js::strs(&e["stages"]));
    let ind = js::uniq(
        ind.iter()
            .map(|x| js::trim(x).to_string())
            .filter(|x| !x.is_empty())
            .collect(),
    );
    let mut t = Map::new();
    t.insert("industries".into(), json!(ind));
    t.insert("titles".into(), json!(js::uniq(tit)));
    t.insert("stages".into(), json!(js::uniq(st)));
    let pick = |x: &Value, y: Value| if x.is_null() { y } else { x.clone() };
    let (mn, mx) = (pick(&e["sizeMin"], smin), pick(&e["sizeMax"], smax));
    if !mn.is_null() {
        t.insert("sizeMin".into(), mn);
    }
    if !mx.is_null() {
        t.insert("sizeMax".into(), mx);
    }
    Value::Object(t)
}

const FAMILIES: [&[&str]; 8] = [
    &[
        "manufacturing",
        "automotive",
        "auto components",
        "industrial",
        "engineering",
        "machinery",
        "chemicals",
        "steel",
        "metals",
        "electronics",
        "aerospace",
    ],
    &[
        "banking",
        "bank",
        "credit union",
        "financial services",
        "finance",
        "nbfc",
        "fintech",
        "insurance",
        "payments",
        "lending",
        "wealth",
    ],
    &[
        "software",
        "saas",
        "technology",
        "it services",
        "internet",
        "developer tools",
        "cloud",
    ],
    &[
        "healthcare",
        "health",
        "hospital",
        "pharma",
        "pharmaceuticals",
        "life sciences",
        "medical",
    ],
    &[
        "retail",
        "ecommerce",
        "e-commerce",
        "consumer",
        "d2c",
        "fmcg",
        "quick commerce",
    ],
    &[
        "logistics",
        "transport",
        "freight",
        "shipping",
        "supply chain",
    ],
    &["legal services", "legal", "law firm"],
    &["agencies", "agency", "marketing", "advertising", "media"],
];
fn family_of(s: &str) -> i32 {
    let n = norm(s);
    FAMILIES
        .iter()
        .position(|f| {
            f.iter().any(|w| {
                n == *w
                    || n.contains(w)
                    || (js::len(w) > 4 && w.contains(n.as_str()) && js::len(&n) > 3)
            })
        })
        .map_or(-1, |i| i as i32)
}
/// 3 = same industry, 2 = same family, 0 = no tie.
pub fn industry_score(item_inds: &[String], want: &[String]) -> f64 {
    let mut best = 0.;
    for a in item_inds {
        for b in want {
            let (x, y) = (norm(a), norm(b));
            if x.is_empty() || y.is_empty() {
                continue;
            }
            if x == y || x.contains(&y) || y.contains(&x) {
                return 3.;
            }
            let (fa, fb) = (family_of(&x), family_of(&y));
            if fa >= 0 && fa == fb {
                best = 2.;
            }
        }
    }
    best
}
fn tags(p: &Value, k: &str) -> Vec<String> {
    js::strs(&p["tags"][k])
}
fn num_or(v: &Value, d: f64) -> f64 {
    if v.is_null() { d } else { js::number(v) }
}
fn score(p: &Value, t: &Value) -> f64 {
    let ind = industry_score(&tags(p, "industries"), &js::strs(&t["industries"])) * 10.;
    let titles = js::strs(&t["titles"]);
    let per = if !titles.is_empty()
        && tags(p, "personas").iter().any(|x| {
            titles
                .iter()
                .any(|y| norm(y).contains(&norm(x)) || norm(x).contains(&norm(y)))
        }) {
        2.
    } else {
        0.
    };
    let stages: Vec<String> = js::strs(&t["stages"]).iter().map(|x| norm(x)).collect();
    let st = if !stages.is_empty() && tags(p, "stages").iter().any(|x| stages.contains(&norm(x))) {
        1.
    } else {
        0.
    };
    let has_size = !t["sizeMin"].is_null() || !t["sizeMax"].is_null();
    let sz = if has_size
        && tags(p, "sizes").iter().any(|k| {
            SIZES.iter().find(|s| s.0 == k).is_some_and(|b| {
                b.3 >= num_or(&t["sizeMin"], 0.) && b.2 <= num_or(&t["sizeMax"], f64::INFINITY)
            })
        }) {
        1.
    } else {
        0.
    };
    ind + per + st + sz
}

static KINDS_FOR: LazyLock<Value> = LazyLock::new(
    || json!({ "case": ["case"], "logos": ["logo", "case"], "quote": ["quote", "case"], "numbers": ["stat", "case"], "asset": ["asset"] }),
);
/// KINDS_FOR: which kinds of items each section takes.
pub fn kinds_for() -> &'static Value {
    &KINDS_FOR
}
/// The kinds one section takes (None for sections that take no proof).
pub fn kinds_of(section_kind: &str) -> Option<Vec<String>> {
    KINDS_FOR.get(section_kind).map(js::strs)
}
fn fits(p: &Value, kinds: &[String]) -> bool {
    let k = sv(p, "kind");
    kinds.contains(&k)
        && (k != "case"
            || match kinds.first().map(String::as_str) {
                Some("quote") => js::truthy(&p["quote"]),
                Some("stat") => p["stats"].as_array().is_some_and(|a| !a.is_empty()),
                _ => true,
            })
}
/// Usable items of these kinds, best for the target first (ties: library order): `[{ item, why, score }]`.
pub fn rank_proof(items: &[Value], kinds: &[String], t: &Value) -> Vec<Value> {
    let want = js::strs(&t["industries"]);
    let ind = want.first().cloned();
    let mut out: Vec<Value> = items
        .iter()
        .filter(|p| usable(p) && fits(p, kinds))
        .enumerate()
        .map(|(i, item)| {
            let s = score(item, t);
            let k = industry_score(&tags(item, "industries"), &want);
            let why = if k == 3. {
                let hit = tags(item, "industries").into_iter().find(|x| {
                    want.iter()
                        .any(|y| norm(x).contains(&norm(y)) || norm(y).contains(&norm(x)))
                });
                format!(
                    "Same industry ({})",
                    hit.or(ind.clone()).unwrap_or_else(|| "undefined".into())
                )
            } else if k == 2. {
                format!(
                    "Closest industry to {}",
                    ind.clone().unwrap_or_else(|| "undefined".into())
                )
            } else {
                match &ind {
                    Some(x) if !x.is_empty() => format!("No {x} proof yet · closest approved"),
                    _ => "Approved".into(),
                }
            };
            json!({ "item": item, "why": why, "score": s * 1000. - i as f64 })
        })
        .collect();
    out.sort_by(|a, b| {
        sc(b)
            .partial_cmp(&sc(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}
fn sc(v: &Value) -> f64 {
    v["score"].as_f64().unwrap_or(0.)
}
pub(crate) fn lib_items(lib: &Value) -> Vec<Value> {
    match lib {
        Value::Array(a) => a.clone(),
        Value::Object(m) => m.values().cloned().collect(),
        _ => Vec::new(),
    }
}
/// The items a section shows: `{ items, why, fallback, dropped }`. `ids`: an array of proof ids (or null).
pub fn pick_for(
    section_kind: &str,
    ids: Option<&Value>,
    lib: &Value,
    t: &Value,
    n: Option<usize>,
) -> Value {
    let all = lib_items(lib);
    let kinds = kinds_of(section_kind).unwrap_or_default();
    let want = n.unwrap_or(match section_kind {
        "logos" => 6,
        "numbers" => 4,
        _ => 1,
    });
    let by_id = |id: &str| all.iter().rev().find(|p| js::s(&p["id"]) == id);
    let mut dropped: Vec<String> = Vec::new();
    let ids = ids.map(js::strs).unwrap_or_default();
    let mut named: Vec<Value> = Vec::new();
    for id in &ids {
        if let Some(p) = by_id(id) {
            if !usable(p) || !fits(p, &kinds) {
                dropped.push(js::s(&p["id"]));
            } else {
                named.push(p.clone());
            }
        }
    }
    for id in &ids {
        if by_id(id).is_none() {
            dropped.push(id.clone());
        }
    }
    if !named.is_empty() {
        return json!({ "items": named, "why": "Picked", "fallback": false, "dropped": dropped });
    }
    let ranked = rank_proof(&all, &kinds, t);
    let why = ranked
        .first()
        .map_or("Nothing approved yet".to_string(), |r| js::s(&r["why"]));
    if section_kind == "logos" {
        let mut order = ranked.clone();
        let logo = |r: &Value| i32::from(r["item"]["kind"] == "logo");
        order.sort_by(|a, b| {
            let d = (sc(b) / 1000.).floor() - (sc(a) / 1000.).floor();
            d.partial_cmp(&0.)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then((logo(b) - logo(a)).cmp(&0))
        });
        let mut seen: Vec<String> = Vec::new();
        let mut out: Vec<Value> = Vec::new();
        for r in &order {
            let c = sv(&r["item"], "customer");
            let k = norm(&if c.is_empty() {
                sv(&r["item"], "title")
            } else {
                c
            });
            if !k.is_empty() && !seen.contains(&k) {
                seen.push(k);
                out.push(r["item"].clone());
            }
            if out.len() >= want {
                break;
            }
        }
        return json!({ "items": out, "why": why, "fallback": true, "dropped": dropped });
    }
    let items: Vec<Value> = ranked
        .iter()
        .take(want)
        .map(|r| r["item"].clone())
        .collect();
    json!({ "items": items, "why": why, "fallback": true, "dropped": dropped })
}

// ---- items → a section's fields --------------------------------------------------------------------------------------------
fn join_truthy(xs: &[String], sep: &str) -> String {
    xs.iter()
        .filter(|x| !x.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(sep)
}
fn who_of(p: &Value) -> String {
    join_truthy(
        &[
            sv(p, "person"),
            join_truthy(&[sv(p, "role"), sv(p, "customer")], ", "),
        ],
        " · ",
    )
}
fn stat_lines(s: &[Value]) -> String {
    s.iter()
        .filter(|x| !js::trim(&sv(x, "value")).is_empty())
        .take(4)
        .map(|x| {
            format!(
                "{} | {}",
                js::trim(&sv(x, "value")),
                js::trim(&sv(x, "label"))
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
/// The fields a section gets from its picked items.
pub fn proof_fields(section_kind: &str, items: &[Value]) -> Map<String, Value> {
    let mut o = Map::new();
    let Some(p) = items.first() else { return o };
    let mut put = |k: &str, v: String| {
        o.insert(k.into(), Value::String(v));
    };
    match section_kind {
        "case" => {
            put("title", sv(p, "title"));
            put("body", sv(p, "story"));
            put("quote", sv(p, "quote"));
            put(
                "who",
                if js::truthy(&p["quote"]) {
                    who_of(p)
                } else {
                    String::new()
                },
            );
            put("stats", stat_lines(&arr(&p["stats"])));
            put("metric", String::new());
        }
        "logos" => {
            let names: Vec<String> = items
                .iter()
                .map(|x| {
                    let logo = sv(x, "logo");
                    let fav = logo.is_empty() || logo.contains("google.com/s2/favicons");
                    if !fav && https_ok(&x["logo"]) {
                        logo
                    } else {
                        let c = sv(x, "customer");
                        if c.is_empty() { sv(x, "title") } else { c }
                    }
                })
                .filter(|x| !x.is_empty())
                .collect();
            put("names", names.join("\n"));
        }
        "quote" => {
            put("quote", sv(p, "quote"));
            put("who", who_of(p));
        }
        "numbers" => {
            let st: Vec<Value> = items
                .iter()
                .filter_map(|x| arr(&x["stats"]).into_iter().next())
                .collect();
            put("items", stat_lines(&st));
        }
        "asset" if js::truthy(&p["assetId"]) => put("asset", sv(p, "assetId")),
        _ => {}
    }
    o
}
/// One section with its proof filled: `{ fields, pick }`, or None.
pub fn fill_proof(
    section_kind: &str,
    ids: Option<&Value>,
    lib: Option<&Value>,
    t: &Value,
) -> Option<Value> {
    let lib = lib.filter(|l| !l.is_null())?;
    let ids = ids.filter(|x| x.as_array().is_some_and(|a| !a.is_empty()))?;
    kinds_of(section_kind)?;
    let pick = pick_for(section_kind, Some(ids), lib, t, None);
    let items = arr(&pick["items"]);
    if items.is_empty() {
        return None;
    }
    Some(json!({ "fields": proof_fields(section_kind, &items), "pick": pick }))
}
/// Words that say what an item is.
pub fn proof_name(p: &Value) -> String {
    let or = |a: String, b: String| if a.is_empty() { b } else { a };
    match sv(p, "kind").as_str() {
        "case" => format!("{} story", or(sv(p, "customer"), sv(p, "title"))),
        "logo" => format!("{} logo", or(sv(p, "customer"), sv(p, "title"))),
        "quote" => format!("{} quote", sv(p, "customer")),
        "stat" => {
            let s0 = &p["stats"][0];
            js::trim(&format!("{} {}", js::s(&s0["value"]), js::s(&s0["label"]))).to_string()
        }
        _ => sv(p, "title"),
    }
}
/// Every piece of text an item vouches for.
pub fn proof_text(p: &Value) -> String {
    let mut xs: Vec<String> = ["title", "customer", "story", "quote", "person", "role"]
        .iter()
        .map(|k| sv(p, k))
        .collect();
    for s in arr(&p["stats"]) {
        xs.push(sv(&s, "value"));
        xs.push(sv(&s, "label"));
    }
    join_truthy(&xs, " \n ")
}

// ---- numbers ----------------------------------------------------------------------------------------------------------------
lazy_re!(
    NUM,
    &format!(
        r"(?i)(?:[₹$€£][{WS}]?)?[0-9][0-9,]*(?:\.[0-9]+)?[{WS}]?(?:%|x(?-u:\b)|k(?-u:\b)|m(?-u:\b)|cr(?-u:\b)|crore|lakh|l(?-u:\b)|bn(?-u:\b))?"
    )
);
fn is_year(d: &str) -> bool {
    d.len() == 4
        && (d.starts_with("19") || d.starts_with("20"))
        && d.chars().all(|c| c.is_ascii_digit())
}
fn is_single(d: &str) -> bool {
    d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9')
}
/// The numbers in some copy ("41%", "$1.2M", "3,200", "14"). Years and single digits 1–9 alone are ignored.
pub fn numbers_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for m in NUM.find_iter(text) {
        let raw = js::trim(m.as_str()).to_string();
        let digits: String = raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if digits.is_empty() || is_single(&digits) || is_year(&digits) {
            continue;
        }
        out.push(raw);
    }
    js::uniq(out)
}
fn canon(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '₹' | '$' | '€' | '£' | ',') && !js::is_ws(*c))
        .collect::<String>()
        .replace("crore", "cr")
}
/// Numbers in `copy` that no source contains.
pub fn unsourced(copy: &str, sources: &[String]) -> Vec<String> {
    let hay = sources
        .iter()
        .map(|s| canon(s))
        .collect::<Vec<_>>()
        .join(" | ");
    numbers_in(copy)
        .into_iter()
        .filter(|n| {
            let c = canon(n);
            let mut bare = c.clone();
            for suf in ["%", "x", "k", "m", "cr", "lakh", "l", "bn"] {
                if let Some(b) = c.strip_suffix(suf) {
                    bare = b.to_string();
                    break;
                }
            }
            !hay.contains(&c) && !(js::len(&bare) > 1 && hay.contains(&bare))
        })
        .collect()
}

// ---- competitor names ---------------------------------------------------------------------------------------------------------
/// The first competitor (by domain) the copy names, or None.
pub fn names_competitor(copy: &str, competitors: &[String]) -> Option<String> {
    for d in competitors {
        let mut x = d.as_str();
        for p in ["https://", "http://"] {
            if let Some(r) = x.strip_prefix(p) {
                x = r;
                break;
            }
        }
        let x = x.strip_prefix("www.").unwrap_or(x);
        let n: String = x
            .split('.')
            .next()
            .unwrap_or("")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if n.len() > 2
            && Regex::new(&format!(r"(?i)(?-u:\b){n}(?-u:\b)")).is_ok_and(|r| r.is_match(copy))
        {
            let mut c = n.chars();
            let first = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>())
                .unwrap_or_default();
            return Some(format!("{first}{}", c.as_str()));
        }
    }
    None
}

// ---- untrusted input → an item ---------------------------------------------------------------------------------------------
lazy_re!(TAG, r"<[^>]*>");
lazy_re!(SP, r"[ \t]+");
pub(crate) fn clean(s: &Value, n: usize) -> String {
    let x = TAG.replace_all(&js::s(s), "").into_owned();
    js::cut(js::trim(&SP.replace_all(&x, " ")), n)
}
fn list(v: &Value, n: usize, len: usize) -> Vec<String> {
    let items: Vec<String> = match v {
        Value::Array(a) => a.iter().map(|x| clean(x, len)).collect(),
        _ => js::s(v)
            .split([',', '\n'])
            .map(|x| clean(&Value::String(x.into()), len))
            .collect(),
    };
    js::uniq(items.into_iter().filter(|x| !x.is_empty()).collect())
        .into_iter()
        .take(n)
        .collect()
}
fn url_of(s: &Value) -> String {
    let v = clean(s, 500);
    if https_ok(&Value::String(v.clone())) {
        v
    } else {
        String::new()
    }
}
lazy_re!(ID_OK, r"^[A-Za-z0-9_-]{2,40}$");
lazy_re!(QUOTES, r#"^["“]|["”]$"#);
/// An item from the person's input (create or update), as `{ kind, customer, domain?, title, stats, story?, quote?,
/// person?, role?, logo?, photo?, assetId?, tags, source?, approved }`.
pub fn clean_proof(b: &Value, cur: Option<&Value>) -> Value {
    let cur = cur.cloned().unwrap_or(Value::Null);
    let bo = b.is_object();
    let kind = match b["kind"].as_str() {
        Some(k) if PROOF_KINDS.contains(&k) => k.to_string(),
        _ => cur["kind"].as_str().unwrap_or("case").to_string(),
    };
    let pick = |k: &str, f: &dyn Fn(&Value) -> String| -> Value {
        if bo && js::has(b, k) {
            Value::String(f(&b[k]))
        } else {
            cur[k].clone()
        }
    };
    let stats = if bo && js::has(b, "stats") {
        let a = b["stats"].as_array().cloned().unwrap_or_default();
        Value::Array(
            a.iter()
                .take(6)
                .map(
                    |s| json!({ "value": clean(&s["value"], 30), "label": clean(&s["label"], 80) }),
                )
                .filter(|s| s["value"] != "")
                .collect(),
        )
    } else if cur["stats"].is_null() {
        json!([])
    } else {
        cur["stats"].clone()
    };
    let bt = &b["tags"];
    let tag = |k: &str, f: &dyn Fn(&str) -> bool| -> Value {
        if js::truthy(bt) && js::has(bt, k) {
            json!(
                list(&bt[k], 12, 60)
                    .into_iter()
                    .filter(|x| f(x))
                    .collect::<Vec<_>>()
            )
        } else if cur["tags"][k].is_null() {
            json!([])
        } else {
            cur["tags"][k].clone()
        }
    };
    let tags = json!({
        "industries": tag("industries", &|_| true),
        "personas": tag("personas", &|_| true),
        "sizes": tag("sizes", &|k| SIZES.iter().any(|s| s.0 == k)),
        "stages": tag("stages", &|k| STAGES.iter().any(|s| s.0 == k)),
    });
    let nn = |v: Value| {
        if v.is_null() {
            Value::String(String::new())
        } else {
            v
        }
    };
    let opt = |o: &mut Map<String, Value>, k: &str, v: Value| {
        if js::truthy(&v) {
            o.insert(k.into(), v);
        }
    };
    let mut o = Map::new();
    o.insert("kind".into(), Value::String(kind));
    o.insert("customer".into(), nn(pick("customer", &|v| clean(v, 80))));
    let dom = pick("domain", &|v| {
        let c = clean(v, 120);
        let c = c
            .strip_prefix("https://")
            .or_else(|| c.strip_prefix("http://"))
            .unwrap_or(&c)
            .to_string();
        c.split('/').next().unwrap_or("").to_string()
    });
    opt(&mut o, "domain", dom);
    o.insert("title".into(), nn(pick("title", &|v| clean(v, 160))));
    o.insert("stats".into(), stats);
    opt(&mut o, "story", pick("story", &|v| clean(v, 2000)));
    opt(
        &mut o,
        "quote",
        pick("quote", &|v| {
            QUOTES.replace_all(&clean(v, 600), "").into_owned()
        }),
    );
    opt(&mut o, "person", pick("person", &|v| clean(v, 80)));
    opt(&mut o, "role", pick("role", &|v| clean(v, 80)));
    opt(&mut o, "logo", pick("logo", &url_of));
    opt(&mut o, "photo", pick("photo", &url_of));
    opt(
        &mut o,
        "assetId",
        pick("assetId", &|v| {
            let s = js::s(v);
            if ID_OK.is_match(&s) { s } else { String::new() }
        }),
    );
    o.insert("tags".into(), tags);
    opt(&mut o, "source", pick("source", &url_of));
    let approved = if bo && js::has(b, "approved") {
        js::truthy(&b["approved"])
    } else {
        cur["approved"].as_bool().unwrap_or(false)
    };
    o.insert("approved".into(), Value::Bool(approved));
    let mut out = Value::Object(o);
    if approved && approval_problem(&out).is_some() {
        out["approved"] = Value::Bool(false);
    }
    out
}

// ---- reading a customer-story page ----------------------------------------------------------------------------------------------
fn ent(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "’")
        .replace("&rsquo;", "’")
        .replace("&#8217;", "’")
        .replace("&lsquo;", "‘")
        .replace("&#8216;", "‘")
        .replace("&ldquo;", "“")
        .replace("&#8220;", "“")
        .replace("&rdquo;", "”")
        .replace("&#8221;", "”")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}
lazy_re!(
    SCRIPTS,
    r"(?i)<script[\s\S]*?</script>|<style[\s\S]*?</style>"
);
lazy_re!(TAGS1, r"<[^>]+>");
lazy_re!(WS_RUN, &format!("[{WS}]+"));
fn text(s: &str) -> String {
    let x = SCRIPTS.replace_all(s, " ");
    let x = TAGS1.replace_all(&x, " ");
    js::trim(&WS_RUN.replace_all(&ent(&x), " ")).to_string()
}
lazy_re!(
    CHROME,
    r"(?i)<nav[\s\S]*?</nav>|<header[\s\S]*?</header>|<footer[\s\S]*?</footer>"
);
lazy_re!(H1, r"(?i)<h1[^>]*>([\s\S]*?)</h1>");
lazy_re!(TITLE, r"(?i)<title>([\s\S]*?)</title>");
lazy_re!(P, r"(?i)<p[^>]*>([\s\S]*?)</p>");
lazy_re!(BQ, r"(?i)<blockquote[^>]*>([\s\S]*?)</blockquote>");
lazy_re!(QUOTED, r#"[“"]([^”"]{30,300})[”"]"#);
lazy_re!(
    STAT,
    &format!(
        r"(?i)((?:[₹$€£][{WS}]?)?[0-9][0-9,.]*[{WS}]?(?:%|x|k|cr|crore|hours|hrs|days|weeks)?)[{WS}]+([a-z][^.,;:]{{6,60}})"
    )
);
fn cap1(r: &Regex, s: &str) -> Option<String> {
    r.captures(s)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}
/// `s.split(/(?<=[.!?])\s+/)`.
fn sentences(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if js::is_ws(c) && matches!(prev, Some('.' | '!' | '?')) {
            while chars.peek().is_some_and(|x| js::is_ws(*x)) {
                chars.next();
            }
            out.push(std::mem::take(&mut cur));
            prev = None;
            continue;
        }
        cur.push(c);
        prev = Some(c);
    }
    out.push(cur);
    out
}
/// A case study's parts from a page's HTML.
pub fn case_from_html(html: &str, page_url: &str) -> Value {
    let meta = |p: &str| -> Option<String> {
        let a = re(&format!(
            r#"(?i)<meta[^>]+(?:property|name)=["']{p}["'][^>]*content=["']([^"']+)["']"#
        ));
        let b = re(&format!(
            r#"(?i)<meta[^>]+content=["']([^"']+)["'][^>]*(?:property|name)=["']{p}["']"#
        ));
        cap1(&a, html).or_else(|| cap1(&b, html))
    };
    let body = CHROME.replace_all(html, " ").into_owned();
    let h1 = text(&cap1(&H1, &body).unwrap_or_default());
    let og_t = ent(&meta("og:title").unwrap_or_default());
    let t0 = if !og_t.is_empty() {
        og_t
    } else if !h1.is_empty() {
        h1
    } else {
        text(&cap1(&TITLE, html).unwrap_or_default())
    };
    let title = clean(&Value::String(t0), 160);
    let paras: Vec<String> = P
        .captures_iter(&body)
        .map(|c| text(c.get(1).map_or("", |m| m.as_str())))
        .filter(|p| js::len(p) > 60)
        .collect();
    let bq0 = text(&cap1(&BQ, &body).unwrap_or_default());
    let bq = if !bq0.is_empty() {
        bq0
    } else {
        cap1(&QUOTED, &text(&body)).unwrap_or_default()
    };
    let mut stats: Vec<Value> = Vec::new();
    let mut all = paras.clone();
    all.extend(sentences(&text(&body)));
    for p in &all {
        for c in STAT.captures_iter(p) {
            let v = js::trim(c.get(1).map_or("", |m| m.as_str())).to_string();
            if is_year(&v) || is_single(&v) || stats.iter().any(|s| s["value"] == v.as_str()) {
                continue;
            }
            stats.push(
                json!({ "value": v, "label": js::trim(c.get(2).map_or("", |m| m.as_str())) }),
            );
            if stats.len() >= 4 {
                break;
            }
        }
        if stats.len() >= 4 {
            break;
        }
    }
    let host = url::Url::parse(page_url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.strip_prefix("www.").unwrap_or(h).to_string())
        })
        .unwrap_or_default();
    let og = ent(&meta("og:image").unwrap_or_default());
    let mut o = Map::new();
    o.insert("kind".into(), json!("case"));
    o.insert("title".into(), json!(title));
    let story = js::cut(
        &paras.iter().take(2).cloned().collect::<Vec<_>>().join(" "),
        900,
    );
    if !story.is_empty() {
        o.insert("story".into(), json!(story));
    }
    if !bq.is_empty() {
        o.insert("quote".into(), json!(clean(&Value::String(bq), 600)));
    }
    o.insert("stats".into(), Value::Array(stats));
    if https_ok(&Value::String(og.clone())) {
        o.insert("photo".into(), json!(og));
    }
    o.insert("source".into(), json!(page_url));
    o.insert("domain".into(), json!(host));
    Value::Object(o)
}
