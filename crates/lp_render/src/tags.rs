//! Personalization tags for ABM pages (Node `lib/abm-lp-tags.ts`). A tag sits inside any text field as
//! `{{key|fallback}}`: each target account's value goes in, else the fallback, else (no fallback) the field counts as
//! missing for that account. Older pages wrote "[Company]" in the words and "{company}" in a part's text: both are
//! read as tags (`migrate_text`).

use crate::render::helpers::{encode_uri_component, js_num, js_round, js_str, js_trim};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// One tag in the menu. `fallback` is the one suggested when the tag is inserted.
#[derive(Debug, Clone, Copy)]
pub struct TagDef {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub hint: &'static str,
    pub fallback: &'static str,
    pub image: bool,
}

const fn t(
    key: &'static str,
    label: &'static str,
    group: &'static str,
    hint: &'static str,
    fallback: &'static str,
) -> TagDef {
    TagDef {
        key,
        label,
        group,
        hint,
        fallback,
        image: false,
    }
}
const fn ti(
    key: &'static str,
    label: &'static str,
    group: &'static str,
    hint: &'static str,
) -> TagDef {
    TagDef {
        key,
        label,
        group,
        hint,
        fallback: "",
        image: true,
    }
}

/// Every tag, in menu order.
pub const TAGS: &[TagDef] = &[
    t(
        "company.name",
        "Company name",
        "Company",
        "The account’s name",
        "your team",
    ),
    t(
        "company.website",
        "Website",
        "Company",
        "Their domain, like acme.com",
        "your site",
    ),
    t(
        "company.industry",
        "Industry",
        "Company",
        "From the account list",
        "your industry",
    ),
    t(
        "company.size",
        "Size",
        "Company",
        "People at the company, like “296 people”",
        "your team",
    ),
    t(
        "company.city",
        "City",
        "Company",
        "Head office city, from enrichment",
        "your area",
    ),
    t(
        "company.country",
        "Country",
        "Company",
        "Head office country",
        "your market",
    ),
    ti(
        "company.logo",
        "Logo",
        "Company",
        "Their logo, for picture fields",
    ),
    t(
        "person.first_name",
        "First name",
        "Person",
        "The main contact in the buying group (the champion, else the first found)",
        "there",
    ),
    t(
        "person.title",
        "Job title",
        "Person",
        "The main contact’s job title",
        "your team",
    ),
    t(
        "research.pain",
        "Their pain",
        "Research",
        "The problem research found (gaps, what they need)",
        "",
    ),
    t(
        "research.priority",
        "Their priority",
        "Research",
        "What they’re working toward, from their site, posts and job ads",
        "",
    ),
    t(
        "research.signal",
        "Recent signal",
        "Research",
        "The newest finding: hiring, funding, a launch, a new office",
        "",
    ),
    t(
        "research.tech",
        "Their tech",
        "Research",
        "Tools and partners research found",
        "",
    ),
    t(
        "you.name",
        "Your company",
        "Your company",
        "Your brand name",
        "",
    ),
    t(
        "you.case_study",
        "Matching case study",
        "Your company",
        "Your best customer result for their industry",
        "",
    ),
    t(
        "you.customer",
        "Matching customer",
        "Your company",
        "A customer of yours in their industry",
        "teams like yours",
    ),
    ti(
        "you.customer_logo",
        "Matching customer logo",
        "Your company",
        "That customer’s logo, for picture fields",
    ),
    t(
        "you.quote",
        "Matching quote",
        "Your company",
        "A customer quote, their industry first",
        "",
    ),
];
/// `TAG[key]`.
pub fn tag(key: &str) -> Option<&'static TagDef> {
    TAGS.iter().find(|t| t.key == key)
}
pub const GROUPS: [&str; 4] = ["Company", "Person", "Research", "Your company"];
pub fn group_tint(g: &str) -> &'static str {
    match g {
        "Company" => "#7c3aed",
        "Person" => "#0a66c2",
        "Research" => "#0b7d55",
        _ => "#b45309",
    }
}

/// One tag in text: `{{key}}` or `{{key|fallback}}`. Keys are lower case with a dot.
pub static TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{\s*([a-z_]+\.[a-z_]+)\s*(?:\|([^{}]*))?\}\}").expect("TAG_RE")
});
/// `TAG_RE`: group 1 the key, group 2 the fallback.
pub fn tag_re() -> &'static Regex {
    &TAG_RE
}

/// A piece of text: words, or a tag with its fallback.
#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Text(String),
    Tag { key: String, fb: String },
}
impl Seg {
    /// As Node's object (`{t:"text",v}` / `{t:"tag",key,fb}`).
    pub fn to_json(&self) -> Value {
        match self {
            Seg::Text(v) => json!({ "t": "text", "v": v }),
            Seg::Tag { key, fb } => json!({ "t": "tag", "key": key, "fb": fb }),
        }
    }
}
pub fn parse_tags(s: &str) -> Vec<Seg> {
    let mut out = vec![];
    let mut last = 0;
    for c in TAG_RE.captures_iter(s) {
        let m = c.get(0).expect("m");
        if m.start() > last {
            out.push(Seg::Text(s[last..m.start()].to_string()));
        }
        out.push(Seg::Tag {
            key: c[1].to_string(),
            fb: js_trim(c.get(2).map_or("", |x| x.as_str())).to_string(),
        });
        last = m.end();
    }
    if last < s.len() {
        out.push(Seg::Text(s[last..].to_string()));
    }
    out
}
pub fn tag_text(key: &str, fb: &str) -> String {
    if fb.is_empty() {
        format!("{{{{{key}}}}}")
    } else {
        format!("{{{{{key}|{}}}}}", fb.replace(['{', '}', '|'], ""))
    }
}
static HAS_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{\s*[a-z_]+\.[a-z_]+").expect("re"));
pub fn has_tags(s: Option<&str>) -> bool {
    s.is_some_and(|s| !s.is_empty() && HAS_TAG.is_match(s))
}
/// The tags in a text: `(key, fallback)`.
pub fn tags_in(s: Option<&str>) -> Vec<(String, String)> {
    parse_tags(s.unwrap_or(""))
        .into_iter()
        .filter_map(|x| match x {
            Seg::Tag { key, fb } => Some((key, fb)),
            Seg::Text(_) => None,
        })
        .collect()
}

/// Markers the preview turns into highlights (never sent to a real visitor).
pub const HL_TAG: char = '\u{E000}';
pub const HL_FB: char = '\u{E001}';
pub const HL_END: char = '\u{E002}';
pub const HL_AI: char = '\u{E003}';
pub fn strip_hl(s: &str) -> String {
    s.chars()
        .filter(|c| !('\u{E000}'..='\u{E003}').contains(c))
        .collect()
}

/// `fillTags`' answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Filled {
    pub text: String,
    pub missing: Vec<String>,
    pub fallbacks: Vec<String>,
}
impl Filled {
    pub fn to_json(&self) -> Value {
        json!({ "text": self.text, "missing": self.missing, "fallbacks": self.fallbacks })
    }
}
static SP2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").expect("re"));
static SP_PUNCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+([,.!?:;])").expect("re"));
/// After a tag left a hole: double spaces, spaces before punctuation, ends.
pub(crate) fn close_holes(text: &str) -> String {
    let a = SP2.replace_all(text, " ");
    let b = SP_PUNCT.replace_all(&a, "$1");
    js_trim(&b).to_string()
}
/// A value from a tag map (`vals?.[key]?.trim()`), when it has words.
pub(crate) fn tag_val<'a>(vals: Option<&'a Value>, key: &str) -> Option<&'a str> {
    vals.and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .map(js_trim)
        .filter(|v| !v.is_empty())
}
/// Text with every tag filled: the account's value, else the tag's fallback. `missing` lists tags that had neither.
/// `vals`: the tag map (`None`/`null` = everyone else).
pub fn fill_tags(s: &str, vals: Option<&Value>, highlight: bool) -> Filled {
    let (mut missing, mut fallbacks) = (vec![], vec![]);
    let text = TAG_RE
        .replace_all(s, |c: &regex::Captures| {
            let key = &c[1];
            if let Some(v) = tag_val(vals, key) {
                return if highlight {
                    format!("{HL_TAG}{v}{HL_END}")
                } else {
                    v.to_string()
                };
            }
            let f = js_trim(c.get(2).map_or("", |x| x.as_str()));
            if !f.is_empty() {
                fallbacks.push(key.to_string());
                return if highlight {
                    format!("{HL_FB}{f}{HL_END}")
                } else {
                    f.to_string()
                };
            }
            missing.push(key.to_string());
            String::new()
        })
        .into_owned();
    let text = if missing.is_empty() {
        text
    } else {
        close_holes(&text)
    };
    Filled {
        text,
        missing,
        fallbacks,
    }
}

static OLD_ANY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\[{]|× Your company").expect("re"));
static OLD_YOU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"× Your company\b").expect("re"));
static OLD_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[(company|company name|industry|website|first name|job title)\]").expect("re")
});
static OLD_CURLY: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(r"(^|[^{])\{(company|industry|size|you)\}(?!\})").expect("re")
});
/// Old words read as tags: "[Company]" (template words) and "{company}" (a part's text). Other [blanks] stay blanks.
pub fn migrate_text(s: &str) -> String {
    if s.is_empty() || !OLD_ANY.is_match(s) {
        return s.to_string();
    }
    let a = OLD_YOU.replace_all(s, "× {{you.name}}");
    let b = OLD_BRACKET.replace_all(&a, |c: &regex::Captures| {
        let key = match c[1].to_lowercase().as_str() {
            "company" | "company name" => "company.name",
            "industry" => "company.industry",
            "website" => "company.website",
            "first name" => "person.first_name",
            _ => "person.title",
        };
        tag_text(key, tag(key).map_or("", |t| t.fallback))
    });
    OLD_CURLY
        .replace_all(&b, |c: &fancy_regex::Captures| {
            let key = match &c[2] {
                "company" => "company.name",
                "industry" => "company.industry",
                "size" => "company.size",
                _ => "you.name",
            };
            format!(
                "{}{}",
                &c[1],
                tag_text(key, tag(key).map_or("", |t| t.fallback))
            )
        })
        .into_owned()
}

// ---- what an account has ---------------------------------------------------------------------------------------------
const COUNTRIES: &[&str] = &[
    "United States",
    "United Kingdom",
    "Canada",
    "Germany",
    "France",
    "India",
    "Australia",
    "Netherlands",
    "Ireland",
    "Spain",
    "Singapore",
    "Sweden",
    "Brazil",
    "Japan",
    "USA",
    "UK",
];
fn country_of_city(c: &str) -> Option<&'static str> {
    Some(match c {
        "london" | "manchester" => "United Kingdom",
        "new york" | "austin" | "boston" | "chicago" | "denver" | "reno" | "seattle"
        | "san francisco" => "United States",
        "toronto" => "Canada",
        "berlin" => "Germany",
        "dublin" => "Ireland",
        "amsterdam" => "Netherlands",
        _ => return None,
    })
}
static PLACE_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+and\s+|,|·|/").expect("re"));
/// "London and New York" → London, United Kingdom; "United States" → no city. `(city, country)`.
pub fn place_parts(place: Option<&str>) -> (Option<String>, Option<String>) {
    let p = js_trim(place.unwrap_or(""));
    if p.is_empty() || p == "–" {
        return (None, None);
    }
    let first = js_trim(PLACE_SPLIT.split(p).next().unwrap_or("")).to_string();
    let is_country = |x: &str| {
        COUNTRIES
            .iter()
            .any(|c| c.to_lowercase() == x.to_lowercase())
    };
    if is_country(p) {
        let c = match p {
            "USA" => "United States",
            "UK" => "United Kingdom",
            x => x,
        };
        return (None, Some(c.to_string()));
    }
    let last = js_trim(p.split(',').next_back().unwrap_or("")).to_string();
    let country = if is_country(&last) && last != first {
        Some(last)
    } else {
        country_of_city(&first.to_lowercase()).map(str::to_string)
    };
    (Some(first), country)
}
pub fn size_word(n: Option<f64>) -> String {
    match n {
        None => String::new(),
        Some(n) if n == 0. || n.is_nan() => String::new(),
        Some(n) if n >= 1000. => format!("{}k people", js_num(js_round(n / 100.) / 10.)),
        Some(n) => format!("{} people", js_num(n)),
    }
}
pub fn logo_of(domain: Option<&str>) -> String {
    match domain {
        Some(d) if !d.is_empty() => format!(
            "https://www.google.com/s2/favicons?domain={}&sz=128",
            encode_uri_component(d)
        ),
        _ => String::new(),
    }
}
fn first_name(n: &str) -> String {
    let w = js_trim(n).split_whitespace().next().unwrap_or("");
    if w.encode_utf16().count() > 1 && !w.ends_with('.') {
        w.to_string()
    } else {
        String::new()
    }
}
fn nf(t: &Value) -> String {
    match t.as_str() {
        Some(t) if !t.is_empty() && t != "Not found" && t != "–" => js_trim(t).to_string(),
        _ => String::new(),
    }
}
fn or(a: String, b: impl FnOnce() -> String) -> String {
    if a.is_empty() { b() } else { a }
}

/// The account's side of the tags, from the ABM account (list, enrichment, buying group, research report, findings).
pub fn account_tags(a: &Value) -> Value {
    let r = &a["research"];
    let rep = &a["report"];
    let (city, country) = place_parts(a["place"].as_str());
    let people = a["people"].as_array().cloned().unwrap_or_default();
    let champ = people
        .iter()
        .find(|p| p["role"] == "Champion")
        .or(people.first());
    let findings = a["findings"].as_array().cloned().unwrap_or_default();
    let mut newest: Option<&Value> = None;
    for f in &findings {
        let at = f["at"].as_str().unwrap_or("");
        if newest.is_none_or(|n| at > n["at"].as_str().unwrap_or("")) {
            newest = Some(f);
        }
    }
    let row = |rows: &Value, keys: &[&str]| -> Value {
        rows.as_array()
            .and_then(|rs| {
                rs.iter().find(|r| {
                    r[0].as_str()
                        .is_some_and(|k| keys.contains(&k.to_lowercase().as_str()))
                })
            })
            .map_or(Value::Null, |r| r[1].clone())
    };
    let domain = a["domain"].as_str();
    let v: Vec<(&str, String)> = vec![
        ("company.name", js_str(&a["name"])),
        ("company.website", domain.unwrap_or("").to_string()),
        (
            "company.industry",
            a["industry"].as_str().unwrap_or("").to_string(),
        ),
        ("company.size", size_word(a["employees"].as_f64())),
        ("company.city", city.unwrap_or_default()),
        ("company.country", country.unwrap_or_default()),
        ("company.logo", logo_of(domain)),
        (
            "person.first_name",
            champ.map_or(String::new(), |c| {
                first_name(c["name"].as_str().unwrap_or(""))
            }),
        ),
        (
            "person.title",
            champ
                .and_then(|c| c["title"].as_str())
                .unwrap_or("")
                .to_string(),
        ),
        (
            "research.pain",
            or(nf(&rep["gaps"]["text"]), || nf(&r["help"][0]["goal"])),
        ),
        (
            "research.priority",
            or(nf(&r["goal"]), || nf(&rep["business"]["text"])),
        ),
        (
            "research.signal",
            or(newest.map_or(String::new(), |n| nf(&n["title"])), || {
                nf(&rep["signals"][0]["text"])
            }),
        ),
        (
            "research.tech",
            or(
                nf(&row(&r["howSell"], &["tech", "stack", "tools", "partners"])),
                || nf(&row(&r["doing"], &["tech", "stack"])),
            ),
        ),
    ];
    Value::Object(
        v.into_iter()
            .filter(|(_, x)| !x.is_empty())
            .map(|(k, x)| (k.to_string(), Value::String(x)))
            .collect::<Map<_, _>>(),
    )
}

/// Your side of the tags for one account: your name, and the proof and customer that match its industry. `proof`:
/// `[{fact, type, topics, source}]`; `customers`: `[{name, industry?, domain?}]`.
pub fn you_tags(you: &str, industry: Option<&str>, proof: &Value, customers: &Value) -> Value {
    let ind = industry.unwrap_or("").to_lowercase();
    let proof = proof.as_array().cloned().unwrap_or_default();
    let on = |p: &Value| {
        !ind.is_empty()
            && (p["topics"].as_array().is_some_and(|ts| {
                ts.iter()
                    .any(|t| t.as_str().unwrap_or("").to_lowercase().contains(&ind))
            }) || p["fact"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains(&ind))
    };
    let best = |ty: &str| -> Option<Value> {
        let of: Vec<&Value> = proof.iter().filter(|p| p["type"] == ty).collect();
        of.iter()
            .find(|p| on(p))
            .or(of.first())
            .map(|p| (*p).clone())
    };
    let cs = best("case study").or_else(|| best("number"));
    let qt = best("quote");
    let customers = customers.as_array().cloned().unwrap_or_default();
    let cust = customers
        .iter()
        .find(|c| !ind.is_empty() && c["industry"].as_str().unwrap_or("").to_lowercase() == ind)
        .or(customers.first());
    let v: Vec<(&str, String)> = vec![
        ("you.name", you.to_string()),
        (
            "you.case_study",
            cs.map_or(String::new(), |p| {
                p["fact"].as_str().unwrap_or("").to_string()
            }),
        ),
        (
            "you.quote",
            qt.map_or(String::new(), |p| {
                p["fact"].as_str().unwrap_or("").to_string()
            }),
        ),
        (
            "you.customer",
            cust.and_then(|c| c["name"].as_str())
                .unwrap_or("")
                .to_string(),
        ),
        (
            "you.customer_logo",
            logo_of(cust.and_then(|c| c["domain"].as_str())),
        ),
    ];
    Value::Object(
        v.into_iter()
            .filter(|(_, x)| !x.is_empty() && x != "Your company")
            .map(|(k, x)| (k.to_string(), Value::String(x)))
            .collect(),
    )
}

/// For each field and tag: which accounts have no value (they see the fallback, or the field is left short).
/// `fields`: `[{id, label, text}]`; `accounts`: `[{id, name, tags?}]` → `[{field, label, key, tag, missing, fallback}]`.
pub fn tag_gaps(fields: &Value, accounts: &Value) -> Value {
    let mut out: Vec<Value> = vec![];
    let accounts = accounts.as_array().cloned().unwrap_or_default();
    for f in fields.as_array().into_iter().flatten() {
        for (key, fb) in tags_in(f["text"].as_str()) {
            if out
                .iter()
                .any(|g| g["field"] == f["id"] && g["key"] == key.as_str())
            {
                continue;
            }
            let missing: Vec<Value> = accounts
                .iter()
                .filter(|a| tag_val(Some(&a["tags"]), &key).is_none())
                .map(|a| a["name"].clone())
                .collect();
            if !missing.is_empty() {
                out.push(json!({ "field": f["id"], "label": f["label"], "key": key, "tag": tag(&key).map_or(key.as_str(), |t| t.label), "missing": missing, "fallback": fb }));
            }
        }
    }
    Value::Array(out)
}
