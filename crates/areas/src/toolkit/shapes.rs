//! What each tool really returns, as rows people can read and open (Node `pipeline/tools/shapes.ts`). Each tool has a
//! reader for its real response (written from the data catalog's example response, kept in `examples.json`); the same
//! reader shows the sample until live data is on and reads live answers after. A row: a title, who/where it's from,
//! the text, the original link, a picture, a date, numbers with names, other facts.
use super::js::{self, WS};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{cell::Cell, collections::HashMap, sync::LazyLock};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}
/// One readable row.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default)]
    pub stats: Vec<(String, String)>,
    #[serde(default)]
    pub facts: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brands: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<Source>>,
}
type Reader = fn(&Value, &Value) -> Vec<View>;

// ---- helpers ----------------------------------------------------------------------------------------------------------
thread_local! {
    /// Set where Node's reader would throw (a property read on null, an invalid date's ISO string); the reader's
    /// rows are then dropped, as Node's try/catch does.
    static THREW: Cell<bool> = const { Cell::new(false) };
}
fn threw() {
    THREW.with(|t| t.set(true));
}
fn re(p: &str) -> Regex {
    Regex::new(p).expect("checked-in pattern")
}
/// `"text"[k]`: a string's own length and methods (a method reads as its source text, as `String(fn)` gives it).
fn of_string(t: &str, k: &str) -> Value {
    const METHODS: [&str; 48] = [
        "anchor",
        "at",
        "big",
        "blink",
        "bold",
        "charAt",
        "charCodeAt",
        "codePointAt",
        "concat",
        "endsWith",
        "fontcolor",
        "fontsize",
        "fixed",
        "includes",
        "indexOf",
        "isWellFormed",
        "italics",
        "lastIndexOf",
        "link",
        "localeCompare",
        "match",
        "matchAll",
        "normalize",
        "padEnd",
        "padStart",
        "repeat",
        "replace",
        "replaceAll",
        "search",
        "slice",
        "small",
        "split",
        "strike",
        "sub",
        "substr",
        "substring",
        "sup",
        "startsWith",
        "toString",
        "toWellFormed",
        "trim",
        "trimStart",
        "trimEnd",
        "toLocaleLowerCase",
        "toLocaleUpperCase",
        "toLowerCase",
        "toUpperCase",
        "valueOf",
    ];
    let name = match k {
        "length" => return json!(t.encode_utf16().count()),
        "constructor" => "String",
        "trimLeft" => "trimStart",
        "trimRight" => "trimEnd",
        k if METHODS.contains(&k) => k,
        k => {
            return k
                .parse::<usize>()
                .ok()
                .and_then(|i| t.encode_utf16().nth(i))
                .map_or(Value::Null, |u| sv(String::from_utf16_lossy(&[u])));
        }
    };
    sv(format!("function {name}() {{ [native code] }}"))
}
fn step(x: &Value, k: &str) -> Value {
    match x {
        Value::Object(m) => m.get(k).cloned().unwrap_or(Value::Null),
        Value::Array(a) => k
            .parse::<usize>()
            .ok()
            .and_then(|i| a.get(i))
            .cloned()
            .unwrap_or(Value::Null),
        Value::String(t) => of_string(t, k),
        _ => Value::Null,
    }
}
/// `get(o, "a.b.0")`: Null when any step is missing.
fn get(o: &Value, path: &str) -> Value {
    path.split('.').fold(o.clone(), |x, k| step(&x, k))
}
/// `x.k`, which throws on null.
fn dot(x: &Value, k: &str) -> Value {
    if x.is_null() {
        threw();
    }
    step(x, k)
}
/// `a ?? b`.
fn or(a: Value, b: Value) -> Value {
    if a.is_null() { b } else { a }
}
fn arr(o: &Value, path: &str) -> Vec<Value> {
    match if path.is_empty() {
        o.clone()
    } else {
        get(o, path)
    } {
        Value::Array(a) => a,
        _ => vec![],
    }
}
fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::trim(&js::string(v)).to_string()
    }
}
fn sv(x: impl Into<String>) -> Value {
    Value::String(x.into())
}
fn ov(x: Option<String>) -> Value {
    x.map_or(Value::Null, Value::String)
}
/// `text || undefined`.
fn some(x: String) -> Option<String> {
    (!x.is_empty()).then_some(x)
}
/// `a || b` on text.
fn either(a: String, b: impl FnOnce() -> String) -> String {
    if a.is_empty() { b() } else { a }
}
fn num(v: &Value) -> String {
    match v {
        Value::Number(n) => js::locale(n.as_f64().unwrap_or(f64::NAN)),
        _ => s(v),
    }
}
fn date(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(t) if t.is_empty() => None,
        Value::Number(n) => {
            let n = n.as_f64().unwrap_or(f64::NAN);
            let ms = if n > 1e12 { n } else { n * 1000. };
            match js::iso(ms) {
                Some(x) => Some(js::slice(&x, 10)),
                None => {
                    threw();
                    None
                }
            }
        }
        _ => {
            let t = s(v);
            Some(
                js::parse_date(&t)
                    .and_then(js::iso)
                    .map_or(t, |x| js::slice(&x, 10)),
            )
        }
    }
}
fn link(v: &Value) -> Option<String> {
    static HTTP: LazyLock<Regex> = LazyLock::new(|| re(r"^https?://"));
    static BARE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^[a-z0-9-]+(\.[a-z0-9-]+)+(/|$)"));
    let t = s(v);
    if t.is_empty() {
        None
    } else if HTTP.is_match(&t) {
        Some(t)
    } else if BARE.is_match(&t) {
        Some(format!("https://{t}"))
    } else {
        None
    }
}
fn stats(p: &[(&str, Value)]) -> Vec<(String, String)> {
    p.iter()
        .filter(|(_, v)| !v.is_null() && v.as_str() != Some(""))
        .map(|(k, v)| ((*k).into(), num(v)))
        .collect()
}
fn facts(p: &[(&str, Value)]) -> Vec<(String, String)> {
    p.iter()
        .filter(|(_, v)| !v.is_null() && !["", "None", "N/A"].contains(&s(v).as_str()))
        .map(|(k, v)| {
            let x = match v {
                Value::Array(a) => a
                    .iter()
                    .filter(|x| !matches!(x, Value::Null | Value::Object(_) | Value::Array(_)))
                    .map(js::string)
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => s(v),
            };
            ((*k).into(), x)
        })
        .collect()
}
fn clean(t: &Value) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| re("<[^>]+>"));
    static NL: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{WS}]+\n")));
    static SP: LazyLock<Regex> = LazyLock::new(|| re("[ \t]+"));
    let x = TAG
        .replace_all(&s(t), " ")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    let x = NL.replace_all(&x, "\n");
    js::trim(&SP.replace_all(&x, " ")).to_string()
}
fn tasks(b: &Value) -> Vec<Value> {
    arr(b, "tasks.0.result.0.items")
}
fn pct(v: &Value) -> String {
    match v {
        Value::Number(n) => format!(
            "{}%",
            js::num_str(js::round(n.as_f64().unwrap_or(f64::NAN) * 10.) / 10.)
        ),
        _ => s(v),
    }
}
/// `[a, b].filter(Boolean).join(sep)`.
fn join_set(vals: &[Value], sep: &str) -> String {
    vals.iter()
        .filter(|v| js::truthy(v))
        .map(js::string)
        .collect::<Vec<_>>()
        .join(sep)
}
/// `list.join(sep)`.
fn join(vals: &[Value], sep: &str) -> String {
    vals.iter()
        .map(|v| {
            if v.is_null() {
                String::new()
            } else {
                js::string(v)
            }
        })
        .collect::<Vec<_>>()
        .join(sep)
}
fn strip_scheme(t: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| re(r"^https?://(www\.)?"));
    RE.replace(t, "").into_owned()
}
fn first_line(t: &str) -> &str {
    t.split('\n').next().unwrap_or("")
}
/// `inc.find((i) => i.id === id)?.attributes`.
fn attributes_of(inc: &[Value], id: &Value) -> Value {
    for i in inc {
        let iid = dot(i, "id");
        if js::strict_eq(&iid, id) || (iid.is_null() && id.is_null()) {
            return get(i, "attributes");
        }
    }
    Value::Null
}
fn opt_dot(x: &Value, k: &str) -> Value {
    get(x, k)
}
fn yes(v: &Value) -> Value {
    if js::truthy(v) {
        sv("Yes")
    } else {
        Value::Null
    }
}
fn view(title: String) -> View {
    View {
        title,
        ..View::default()
    }
}

/// Brands an AI answer names: the bold names in its text, in the order named (what the answer itself highlights).
pub fn brands_in(md: &str) -> Vec<String> {
    static BOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\*\*([^*\n]{2,40})\*\*"));
    static END: LazyLock<Regex> = LazyLock::new(|| re(r"[:.]$"));
    static CAP: LazyLock<Regex> = LazyLock::new(|| re("^[A-Z]"));
    static DIGIT: LazyLock<Regex> = LazyLock::new(|| re("^[0-9]"));
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{WS}]+")));
    static SKIP: LazyLock<Regex> = LazyLock::new(|| {
        re("(?i)^(Quick|Best|Key|Note|Before|Choose|Pros|Cons|Summary|Bottom line|Recommendation)")
    });
    let mut out: Vec<String> = vec![];
    for m in BOLD.captures_iter(md) {
        let n = js::trim(&END.replace(&m[1], "")).to_string();
        if !CAP.is_match(&n)
            || DIGIT.is_match(&n)
            || SPLIT.split(&n).count() > 4
            || SKIP.is_match(&n)
        {
            continue;
        }
        if !out.iter().any(|x| x.to_lowercase() == n.to_lowercase()) {
            out.push(n);
        }
    }
    out.truncate(12);
    out
}
fn answer(name: &str, text: &str, sources: Vec<Source>, asked: &str) -> View {
    View {
        title: name.into(),
        by: (!asked.is_empty()).then(|| format!("Asked: {asked}")),
        text: Some(js::trim(text).to_string()),
        stats: stats(&[(
            "Sources",
            if sources.is_empty() {
                Value::Null
            } else {
                json!(sources.len())
            },
        )]),
        brands: Some(brands_in(text)),
        sources: Some(sources),
        ..View::default()
    }
}
fn platform(p: &Value) -> Value {
    let k = s(p);
    sv(match k.as_str() {
        "chat_gpt" => "ChatGPT",
        "google" => "Google AI",
        "perplexity" => "Perplexity",
        "gemini" => "Gemini",
        _ => &k,
    })
}
fn llm(b: &Value, name: &str) -> Vec<View> {
    let r = arr(b, "tasks.0.result")
        .into_iter()
        .next()
        .unwrap_or(Value::Null);
    if !js::truthy(&r) {
        return vec![];
    }
    let sec: Vec<Value> = arr(&r, "items")
        .iter()
        .flat_map(|it| arr(it, "sections"))
        .collect();
    let text = sec
        .iter()
        .map(|x| s(&dot(x, "text")))
        .collect::<Vec<_>>()
        .join("\n\n");
    let src: Vec<Source> = sec
        .iter()
        .flat_map(|x| arr(x, "annotations"))
        .map(|a| Source {
            title: s(&dot(&a, "title")),
            url: s(&dot(&a, "url")),
        })
        .filter(|a| !a.url.is_empty())
        .collect();
    let mut uniq: Vec<Source> = vec![];
    for x in src {
        if !uniq.iter().any(|y| y.url == x.url) {
            uniq.push(x);
        }
    }
    let last = arr(b, "tasks.0.data.message_chain")
        .last()
        .cloned()
        .unwrap_or(Value::Null);
    let asked = s(&or(
        get(b, "tasks.0.data.user_prompt"),
        get(&last, "message"),
    ));
    if text.is_empty() {
        vec![]
    } else {
        vec![answer(name, &text, uniq, &asked)]
    }
}
fn meta_ads(b: &Value) -> Vec<View> {
    arr(b, "rows")
        .iter()
        .map(|x| {
            let cards = arr(x, "cards");
            let active = dot(x, "is_active");
            View {
                title: either(s(&dot(x, "title")), || {
                    either(js::slice(&s(&dot(x, "body")), 90), || "Ad".into())
                }),
                by: Some(s(&dot(x, "page_name"))),
                text: Some(s(&dot(x, "body"))),
                url: link(&dot(x, "ad_url")),
                image: some(s(&or(
                    arr(x, "images").into_iter().next().unwrap_or(Value::Null),
                    get(cards.first().unwrap_or(&Value::Null), "image"),
                ))),
                date: date(&dot(x, "start_date")),
                stats: stats(&[(
                    "Cards",
                    if cards.is_empty() {
                        Value::Null
                    } else {
                        json!(cards.len())
                    },
                )]),
                facts: facts(&[
                    ("Button", dot(x, "cta")),
                    ("Landing page", dot(x, "link_url")),
                    ("Where", Value::Array(arr(x, "platforms"))),
                    (
                        "Still running",
                        if js::truthy(&active) {
                            sv("Yes")
                        } else if active == Value::Bool(false) {
                            sv("No")
                        } else {
                            Value::Null
                        },
                    ),
                ]),
                ..View::default()
            }
        })
        .collect()
}
fn company(x: &Value, name: &str, site: &str, more: Vec<(&str, Value)>) -> View {
    let mut f = vec![("Website", get(x, site))];
    f.extend(more);
    View {
        title: s(&get(x, name)),
        url: link(&get(x, site)),
        facts: facts(&f),
        ..View::default()
    }
}
fn each(b: &Value, path: &str, f: impl Fn(&Value) -> View) -> Vec<View> {
    arr(b, path).iter().map(f).collect()
}

// ---- one reader per tool ------------------------------------------------------------------------------------------------
fn reader(tool: &str) -> Option<Reader> {
    let r: Reader = match tool {
        // Outbound
        "companies-search" => |b, _| {
            each(b, "data", |x| {
                company(
                    x,
                    "name",
                    "website",
                    vec![
                        ("Category", dot(x, "product_category")),
                        ("Status", dot(x, "company_status")),
                    ],
                )
            })
        },
        "companies-similar" => |b, _| {
            each(b, "data", |x| {
                company(
                    x,
                    "name",
                    "website_url",
                    vec![("Industry", dot(x, "industries"))],
                )
            })
        },
        "companies-enrich" => |b, _| {
            let c = or(get(b, "company"), b.clone());
            if !js::truthy(&get(&c, "name")) {
                return vec![];
            }
            vec![View {
                title: s(&dot(&c, "name")),
                url: link(&or(dot(&c, "website"), dot(&c, "domain"))),
                text: Some(s(&dot(&c, "about"))),
                stats: stats(&[("On LinkedIn", dot(&c, "employees_on_linkedin"))]),
                facts: facts(&[
                    ("Founded", dot(&c, "founded_year")),
                    ("Industry", dot(&c, "industry")),
                    ("Size", dot(&c, "size")),
                    (
                        "HQ",
                        sv(join_set(
                            &[get(&c, "hq.city"), get(&c, "hq.country_code")],
                            ", ",
                        )),
                    ),
                    ("LinkedIn", dot(&c, "linkedin_url")),
                ]),
                ..View::default()
            }]
        },
        "companies-tech-stack" => |b, _| {
            each(b, "data", |x| View {
                title: s(&get(x, "technology.name")),
                by: Some(s(&get(x, "technology.category"))),
                stats: stats(&[
                    ("Jobs naming it", dot(x, "jobs")),
                    ("Last 30 days", dot(x, "jobs_last_30_days")),
                ]),
                facts: facts(&[
                    ("Confidence", dot(x, "confidence")),
                    ("First seen", ov(date(&dot(x, "first_date_found")))),
                    ("Last seen", ov(date(&dot(x, "last_date_found")))),
                ]),
                ..View::default()
            })
        },
        "companies-tech-stack-users" => |b, _| {
            let inc = arr(b, "included");
            each(b, "data", |x| {
                let c = attributes_of(&inc, &get(x, "relationships.company.data.id"));
                View {
                    title: s(&or(
                        or(opt_dot(&c, "company_name"), opt_dot(&c, "domain")),
                        sv("A company"),
                    )),
                    url: link(&opt_dot(&c, "domain")),
                    facts: facts(&[
                        ("Website", opt_dot(&c, "domain")),
                        ("First seen", ov(date(&get(x, "attributes.first_seen_at")))),
                        ("Last seen", ov(date(&get(x, "attributes.last_seen_at")))),
                    ]),
                    ..View::default()
                }
            })
        },
        "companies-funding" => |b, _| {
            each(b, "data", |x| View {
                title: format!(
                    "{} · {}",
                    super::things::upper_first(&either(
                        s(&get(x, "attributes.financing_type")),
                        || "funding".into()
                    )),
                    either(s(&get(x, "attributes.amount")), || "amount not given"
                        .into())
                ),
                date: date(&get(x, "attributes.effective_date")),
                url: link(
                    arr(x, "attributes.source_urls")
                        .first()
                        .unwrap_or(&Value::Null),
                ),
                facts: facts(&[("Kind", Value::Array(arr(x, "attributes.categories")))]),
                ..View::default()
            })
        },
        "companies-headcount-trend" => |b, _| {
            each(b, "history", |x| View {
                title: format!("{} people", num(&dot(x, "observed_employee_count"))),
                date: date(&dot(x, "date")),
                stats: stats(&[
                    ("Sales", get(x, "department_headcount.sales")),
                    ("Marketing", get(x, "department_headcount.marketing")),
                    ("Finance", get(x, "department_headcount.finance")),
                    (
                        "Engineering",
                        get(x, "department_headcount.engineering_technical"),
                    ),
                    ("Operations", get(x, "department_headcount.operations")),
                ]),
                facts: facts(&[("Size", dot(x, "employee_count_range"))]),
                ..View::default()
            })
        },
        "companies-jobs" => |b, _| {
            each(b, "jobs", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "company_name"))),
                url: link(&dot(x, "absolute_url")),
                date: date(&or(dot(x, "first_published"), dot(x, "updated_at"))),
                facts: facts(&[("Location", get(x, "location.name"))]),
                ..View::default()
            })
        },
        "companies-jobs-search" => |b, _| {
            each(b, "jobs", |x| {
                let min = get(x, "company_data.size_range.min");
                let size = if js::truthy(&min) {
                    sv(format!(
                        "{}–{}",
                        js::tpl(&min),
                        js::string(&or(get(x, "company_data.size_range.max"), sv("")))
                    ))
                } else {
                    Value::Null
                };
                let mut tools = arr(x, "technologies");
                tools.truncate(6);
                View {
                    title: s(&dot(x, "job_title")),
                    by: Some(s(&dot(x, "company_name"))),
                    url: link(&dot(x, "application_link")),
                    date: date(&dot(x, "date_posted")),
                    text: Some(js::slice(
                        &clean(&or(dot(x, "requirements_summary"), dot(x, "description"))),
                        1200,
                    )),
                    stats: stats(&[("Years", get(x, "yoe_range.min"))]),
                    facts: facts(&[
                        ("Location", dot(x, "location_raw")),
                        ("Type", dot(x, "location_type")),
                        ("Level", dot(x, "experience_level")),
                        ("Tools named", Value::Array(tools)),
                        ("Company size", size),
                        ("Funding", get(x, "company_data.funding_info.type")),
                    ]),
                    ..View::default()
                }
            })
        },
        "companies-buying-intents" => |b, _| {
            each(b, "data", |x| View {
                title: s(&get(x, "technology.name")),
                by: Some(s(&get(x, "technology.category"))),
                ..View::default()
            })
        },
        "companies-news" => |b, _| {
            each(b, "data", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "publisher"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "published_date")),
                text: Some(s(&dot(x, "ai_summary"))),
                stats: stats(&[("Words", dot(x, "word_count"))]),
                facts: facts(&[
                    ("Author", dot(x, "author")),
                    ("Sentiment", dot(x, "sentiment")),
                    ("Kind", dot(x, "article_type")),
                    (
                        "Companies named",
                        Value::Array(
                            arr(x, "company_mentions")
                                .iter()
                                .map(|c| dot(c, "name"))
                                .collect(),
                        ),
                    ),
                ]),
                ..View::default()
            })
        },
        "companies-founders" => |b, _| {
            each(b, "founders", |x| View {
                title: s(&dot(x, "fullName")),
                by: Some(s(&dot(x, "location"))),
                url: link(&get(x, "URLs.linkedin")),
                facts: facts(&[
                    ("LinkedIn", get(x, "URLs.linkedin")),
                    ("X", get(x, "URLs.twitter")),
                ]),
                ..View::default()
            })
        },
        "companies-products" => |b, _| {
            each(b, "products", |x| {
                let price = dot(x, "price");
                View {
                    title: s(&dot(x, "name")),
                    by: Some(s(&dot(x, "category"))),
                    text: Some(s(&dot(x, "description"))),
                    url: link(&dot(x, "url")),
                    stats: stats(&[(
                        "Price",
                        if price.is_null() {
                            Value::Null
                        } else {
                            sv(format!("{} {}", js::tpl(&price), s(&dot(x, "currency"))))
                        },
                    )]),
                    facts: facts(&[
                        ("Pricing", dot(x, "pricing_model")),
                        ("For", Value::Array(arr(x, "target_audience"))),
                        ("Features", Value::Array(arr(x, "features"))),
                    ]),
                    ..View::default()
                }
            })
        },
        "companies-connections" => |b, _| {
            let inc = arr(b, "included");
            each(b, "data", |x| {
                let c = or(
                    attributes_of(&inc, &get(x, "relationships.company2.data.id")),
                    attributes_of(&inc, &get(x, "relationships.company1.data.id")),
                );
                View {
                    title: s(&or(
                        or(opt_dot(&c, "company_name"), opt_dot(&c, "domain")),
                        sv("A company"),
                    )),
                    by: Some(s(&get(x, "attributes.category")).replace('_', " ")),
                    url: link(&opt_dot(&c, "domain")),
                    facts: facts(&[
                        ("Website", opt_dot(&c, "domain")),
                        ("Found on", get(x, "attributes.source_url")),
                        ("Seen", ov(date(&get(x, "attributes.last_seen_at")))),
                    ]),
                    ..View::default()
                }
            })
        },
        "companies-acquisitions" => |b, _| {
            each(b, "acquisitions", |x| View {
                title: format!(
                    "{} bought {}",
                    s(&dot(x, "acquirerName")),
                    s(&dot(x, "acquireeName"))
                ),
                date: date(&dot(x, "announcedOn")),
                text: Some(s(&get(x, "acquireeCompany.description"))),
                url: link(&get(x, "acquireeCompany.URLs.website")),
                facts: facts(&[
                    ("Website", get(x, "acquireeCompany.URLs.website")),
                    (
                        "Industries",
                        Value::Array(arr(x, "acquireeCompany.industryList")),
                    ),
                ]),
                ..View::default()
            })
        },
        "companies-website-evolution" => |b, _| {
            each(b, "data", |x| View {
                title: strip_scheme(&s(&get(x, "attributes.url"))),
                by: Some(s(&get(x, "attributes.category")).replace('_', " ")),
                url: link(&get(x, "attributes.url")),
                date: date(&get(x, "attributes.first_seen_at")),
                facts: facts(&[
                    ("First seen", ov(date(&get(x, "attributes.first_seen_at")))),
                    ("Last seen", ov(date(&get(x, "attributes.last_seen_at")))),
                ]),
                ..View::default()
            })
        },
        "companies-linkedin-find" => |b, _| {
            if !js::truthy(&get(b, "company_linkedin_url")) {
                return vec![];
            }
            vec![View {
                title: s(&dot(b, "company_name")),
                url: link(&dot(b, "company_linkedin_url")),
                facts: facts(&[("LinkedIn", dot(b, "company_linkedin_url"))]),
                ..View::default()
            }]
        },
        "companies-domain-find" => |b, _| {
            each(b, "data", |x| View {
                title: s(&dot(x, "company_name")),
                url: link(&dot(x, "domain")),
                image: some(s(&dot(x, "logo"))),
                stats: stats(&[("Emails found", dot(x, "email_count"))]),
                facts: facts(&[("Website", dot(x, "domain"))]),
                ..View::default()
            })
        },
        "companies-email-pattern" => |b, _| {
            each(b, "patterns", |x| View {
                title: s(&dot(x, "pattern"))
                    .replace("[F]", "{first}")
                    .replace("[L]", "{last}")
                    .replace("[FI]", "{f}")
                    .replace("[LI]", "{l}"),
                stats: stats(&[("Used by", sv(pct(&dot(x, "usagePercentage"))))]),
                ..View::default()
            })
        },
        "companies-emails-list" => |b, _| {
            each(b, "data.emails", |x| View {
                title: s(&or(dot(x, "email"), x.clone())),
                by: Some(s(&or(or(dot(x, "position"), dot(x, "full_name")), sv("")))),
                facts: facts(&[("Kind", dot(x, "type")), ("Name", dot(x, "full_name"))]),
                ..View::default()
            })
        },
        "companies-businesses-search" => |b, _| {
            each(b, "data", |x| {
                company(x, "name", "website", vec![("Country", dot(x, "country"))])
            })
        },
        "google-serp-maps" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "name")),
                by: Some(s(&dot(x, "category"))),
                url: link(&dot(x, "url")),
                stats: stats(&[
                    ("Rating", dot(x, "rating")),
                    ("Reviews", dot(x, "review_count")),
                ]),
                facts: facts(&[
                    ("Address", dot(x, "address")),
                    ("Website", dot(x, "website")),
                    ("Phone", dot(x, "phone")),
                ]),
                ..View::default()
            })
        },
        "people-search" => |b, _| {
            each(b, "data", |x| View {
                title: join_set(&[dot(x, "first_name"), dot(x, "last_name")], " "),
                by: Some(join_set(&[dot(x, "title"), dot(x, "company_name")], " at ")),
                url: link(&dot(x, "employee_linkedin")),
                facts: facts(&[
                    ("Company website", dot(x, "company_url")),
                    (
                        "Location",
                        sv(join_set(&[dot(x, "city"), dot(x, "region_code")], ", ")),
                    ),
                    ("Industry", dot(x, "industry")),
                ]),
                ..View::default()
            })
        },
        "people-enrich" => |b, _| {
            let p = or(get(b, "data"), b.clone());
            if !js::truthy(&get(&p, "name")) {
                return vec![];
            }
            vec![View {
                title: s(&dot(&p, "name")),
                by: Some(join_set(
                    &[dot(&p, "title"), get(&p, "company.name")],
                    " at ",
                )),
                url: link(&dot(&p, "linkedin_url")),
                facts: facts(&[
                    ("Email", get(&p, "email.value")),
                    ("Phone", get(&p, "phone.value")),
                    ("Seniority", get(&p, "insight.seniority")),
                    ("Department", get(&p, "insight.department")),
                    ("Location", get(&p, "insight.location")),
                    ("Company website", get(&p, "company.domain")),
                ]),
                ..View::default()
            }]
        },
        "linkedin-user-profile" => |b, _| {
            arr(b, "")
                .iter()
                .take(1)
                .map(|x| {
                    let roles: Vec<Value> = arr(x, "experience")
                        .iter()
                        .take(4)
                        .map(|e| {
                            let co = dot(e, "company");
                            sv(format!(
                                "{}{}",
                                s(&dot(e, "title")),
                                if js::truthy(&co) {
                                    format!(", {}", s(&co))
                                } else {
                                    String::new()
                                }
                            ))
                        })
                        .collect();
                    let posts: Vec<Value> = arr(x, "posts")
                        .iter()
                        .take(3)
                        .map(|p| sv(s(&dot(p, "title"))))
                        .collect();
                    View {
                        title: s(&dot(x, "name")),
                        by: Some(s(&dot(x, "position"))),
                        url: link(&dot(x, "url")),
                        image: some(s(&dot(x, "avatar"))),
                        text: Some(s(&dot(x, "about"))),
                        stats: stats(&[
                            ("Followers", dot(x, "followers")),
                            ("Connections", dot(x, "connections")),
                        ]),
                        facts: facts(&[
                            ("Company", get(x, "current_company.name")),
                            ("Location", dot(x, "city")),
                            ("Education", dot(x, "educations_details")),
                            ("Past roles", Value::Array(roles)),
                            ("Recent posts", Value::Array(posts)),
                        ]),
                        ..View::default()
                    }
                })
                .collect()
        },
        "people-email-find" => |b, _| {
            let p = or(get(b, "data"), b.clone());
            if !js::truthy(&get(&p, "email.value")) {
                return vec![];
            }
            vec![View {
                title: s(&get(&p, "email.value")),
                by: Some(s(&dot(&p, "name"))),
                facts: facts(&[
                    ("Checked", get(&p, "email.status")),
                    ("Kind", get(&p, "email.kind")),
                ]),
                ..View::default()
            }]
        },
        "people-email-verify" => |b, _| {
            vec![view(
                s(&or(get(b, "data.status"), get(b, "status"))).replace('_', " "),
            )]
        },
        "people-phone-find" => |b, _| {
            if js::truthy(&get(b, "phone")) {
                vec![view(s(&dot(b, "phone")))]
            } else {
                vec![]
            }
        },
        "people-signals" => |b, _| {
            vec![View {
                title: if js::truthy(&get(b, "job_change_detected")) {
                    format!(
                        "Moved to {}",
                        either(s(&dot(b, "current_company")), || "a new company".into())
                    )
                } else {
                    "No job change found".into()
                },
                text: Some(s(&get(b, "summary"))),
                facts: facts(&[
                    ("Now", get(b, "current_position.title")),
                    ("At", get(b, "current_position.company")),
                    ("Profile", get(b, "profile_url")),
                ]),
                ..View::default()
            }]
        },
        "people-profile-url" => |b, _| {
            if !js::truthy(&get(b, "result")) {
                return vec![];
            }
            vec![View {
                title: strip_scheme(&s(&dot(b, "result"))),
                url: link(&dot(b, "result")),
                ..View::default()
            }]
        },
        "linkedin-profile-from-email" => |b, _| {
            let u = get(b, "results.linkedin_url");
            if js::truthy(&u) {
                vec![View {
                    title: s(&u),
                    url: link(&u),
                    ..View::default()
                }]
            } else {
                vec![]
            }
        },
        "people-personality-analyze" => |b, _| {
            vec![View {
                title: either(s(&get(b, "assessments.archetype")), || {
                    "How to write to them".into()
                }),
                text: Some(join(&arr(b, "selling.communication.whatToSay"), "\n")),
                facts: facts(&[
                    ("Style", Value::Array(arr(b, "selling.communication.types"))),
                    ("Headline", get(b, "source.headline")),
                ]),
                ..View::default()
            }]
        },
        "hackernews-jobs-hiring" => |b, _| {
            each(b, "rows", |x| View {
                title: either(s(&dot(x, "company")), || {
                    js::trim(s(&dot(x, "text")).split('|').next().unwrap_or("")).to_string()
                }),
                by: Some(s(&dot(x, "author"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "posted")),
                text: Some(s(&dot(x, "text"))),
                facts: facts(&[
                    ("Role", dot(x, "role")),
                    ("Location", dot(x, "location")),
                    ("Salary", dot(x, "salary")),
                ]),
                ..View::default()
            })
        },
        // Search & AI
        "google-keywords-volume" => |b, _| {
            each(b, "tasks.0.result", |x| {
                let cpc = dot(x, "cpc");
                View {
                    title: s(&dot(x, "keyword")),
                    stats: stats(&[
                        ("SV", dot(x, "search_volume")),
                        (
                            "CPC",
                            if cpc.is_null() {
                                Value::Null
                            } else {
                                sv(format!("${}", js::tpl(&cpc)))
                            },
                        ),
                        ("Competition", dot(x, "competition")),
                    ]),
                    ..View::default()
                }
            })
        },
        "google-keywords-trends" => |b, _| {
            let it = tasks(b).into_iter().next().unwrap_or(Value::Null);
            let kws = arr(&it, "keywords");
            arr(&it, "data")
                .iter()
                .filter(|d| js::truthy(d) && js::truthy(&get(d, "date_from")))
                .map(|d| {
                    let vals = arr(d, "values");
                    View {
                        title: format!(
                            "{} to {}",
                            date(&dot(d, "date_from")).unwrap_or_else(|| "undefined".into()),
                            date(&dot(d, "date_to")).unwrap_or_else(|| "undefined".into())
                        ),
                        stats: kws
                            .iter()
                            .enumerate()
                            .map(|(i, k)| (js::tpl(k), s(vals.get(i).unwrap_or(&Value::Null))))
                            .collect(),
                        ..View::default()
                    }
                })
                .collect()
        },
        "google-serp-autocomplete" => |b, _| {
            each(b, "suggestions", |x| {
                view(s(&or(dot(x, "value"), x.clone())))
            })
        },
        "google-domain-overview" => |b, _| {
            let budget = get(b, "paid.estimated_ad_budget");
            vec![View {
                title: "Search traffic".into(),
                stats: stats(&[
                    ("Keywords", get(b, "organic.count")),
                    ("Monthly visits", get(b, "organic.estimated_traffic")),
                    ("At #1", get(b, "organic.pos_1")),
                    ("Paid keywords", get(b, "paid.count")),
                    (
                        "Ad budget",
                        if budget.is_null() {
                            Value::Null
                        } else {
                            sv(format!("${}", num(&budget)))
                        },
                    ),
                ]),
                facts: facts(&[
                    (
                        "New keywords",
                        sv(pct(&get(b, "organic_percentages.is_new"))),
                    ),
                    ("Moving up", sv(pct(&get(b, "organic_percentages.is_up")))),
                    (
                        "Moving down",
                        sv(pct(&get(b, "organic_percentages.is_down"))),
                    ),
                ]),
                ..View::default()
            }]
        },
        "google-domain-ranked-keywords" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: s(&get(x, "keyword_data.keyword")),
                    url: link(&get(x, "ranked_serp_element.serp_item.url")),
                    stats: stats(&[
                        (
                            "Position",
                            get(x, "ranked_serp_element.serp_item.rank_group"),
                        ),
                        ("SV", get(x, "keyword_data.keyword_info.search_volume")),
                        (
                            "KD",
                            get(x, "keyword_data.keyword_properties.keyword_difficulty"),
                        ),
                    ]),
                    facts: facts(&[("Page", get(x, "ranked_serp_element.serp_item.url"))]),
                    ..View::default()
                })
                .collect()
        },
        "google-domain-competitors" => |b, _| {
            each(b, "", |x| View {
                title: s(&dot(x, "domain")),
                url: link(&dot(x, "domain")),
                stats: stats(&[
                    ("Shared keywords", dot(x, "common_keywords")),
                    ("Their keywords", dot(x, "total_keywords")),
                    ("Ones you miss", dot(x, "missing_keywords")),
                    ("Traffic", dot(x, "traffic_sum")),
                ]),
                ..View::default()
            })
        },
        "google-domain-paid-keywords" => |b, _| {
            each(b, "results", |x| {
                let cpc = dot(x, "cpc");
                View {
                    title: s(&dot(x, "keyword")),
                    stats: stats(&[
                        ("SV", or(dot(x, "searchVolume"), dot(x, "search_volume"))),
                        (
                            "CPC",
                            if cpc.is_null() {
                                Value::Null
                            } else {
                                sv(format!("${}", js::tpl(&cpc)))
                            },
                        ),
                    ]),
                    facts: facts(&[("Ad", or(dot(x, "adTitle"), dot(x, "title")))]),
                    ..View::default()
                }
            })
        },
        "web-backlinks-summary" => |b, _| {
            each(b, "results", |x| View {
                title: s(&or(dot(x, "root_domain"), dot(x, "page"))),
                url: link(&dot(x, "page")),
                stats: stats(&[
                    ("Domain authority", dot(x, "domain_authority")),
                    ("Linking sites", dot(x, "root_domains_to_root_domain")),
                    ("Links", dot(x, "external_pages_to_root_domain")),
                    ("Spam score", dot(x, "spam_score")),
                ]),
                facts: facts(&[
                    ("Page title", dot(x, "title")),
                    ("Last crawled", dot(x, "last_crawled")),
                ]),
                ..View::default()
            })
        },
        "web-backlinks-list" => |b, _| {
            each(b, "backlinks", |x| View {
                title: either(s(&dot(x, "title")), || s(&dot(x, "url_from"))),
                by: Some(
                    strip_scheme(&s(&dot(x, "url_from")))
                        .split('/')
                        .next()
                        .unwrap_or("")
                        .to_string(),
                ),
                url: link(&dot(x, "url_from")),
                date: date(&dot(x, "first_seen")),
                stats: stats(&[("Site strength", dot(x, "domain_inlink_rank"))]),
                facts: facts(&[
                    ("Links to", dot(x, "url_to")),
                    ("Anchor", dot(x, "anchor")),
                    ("Nofollow", yes(&dot(x, "nofollow"))),
                ]),
                ..View::default()
            })
        },
        "web-linking-domains-list" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: s(&dot(x, "domain")),
                    url: link(&dot(x, "domain")),
                    date: date(&dot(x, "first_seen")),
                    stats: stats(&[
                        ("Rank", dot(x, "rank")),
                        ("Links", dot(x, "backlinks")),
                        ("Spam score", dot(x, "backlinks_spam_score")),
                    ]),
                    ..View::default()
                })
                .collect()
        },
        "web-backlinks-intersect" => |b, _| {
            each(b, "results", |x| View {
                title: either(s(&dot(x, "title")), || s(&dot(x, "page"))),
                url: link(&dot(x, "page")),
                stats: stats(&[
                    ("Domain authority", dot(x, "domain_authority")),
                    ("Spam score", dot(x, "spam_score")),
                ]),
                ..View::default()
            })
        },
        "web-anchors-list" => |b, _| {
            each(b, "anchors", |x| View {
                title: either(s(&dot(x, "anchor")), || {
                    "(no words, an image or a bare link)".into()
                }),
                stats: stats(&[
                    ("Links", dot(x, "backlinks")),
                    ("Sites", dot(x, "refdomains")),
                ]),
                ..View::default()
            })
        },
        "web-url-metrics" => |b, _| {
            each(b, "pages", |x| View {
                title: s(&dot(x, "url")),
                url: link(&dot(x, "url")),
                stats: stats(&[
                    ("Page strength", dot(x, "inlink_rank")),
                    ("Site strength", dot(x, "domain_inlink_rank")),
                ]),
                ..View::default()
            })
        },
        "web-site-top-pages" => |b, _| {
            each(b, "results", |x| View {
                title: either(s(&dot(x, "title")), || s(&dot(x, "page"))),
                url: link(&dot(x, "page")),
                stats: stats(&[
                    ("Page authority", dot(x, "page_authority")),
                    ("Linking sites", dot(x, "root_domains_to_page")),
                ]),
                facts: facts(&[("Address", dot(x, "page"))]),
                ..View::default()
            })
        },
        "web-page-audit" => |b, _| {
            let it = or(
                tasks(b).into_iter().next().unwrap_or(Value::Null),
                json!({}),
            );
            let errs = arr(&it, "resource_errors.errors");
            vec![View {
                title: either(s(&dot(&it, "url")), || "The page".into()),
                url: link(&dot(&it, "url")),
                stats: stats(&[
                    ("Score", dot(&it, "onpage_score")),
                    ("Errors", json!(errs.len())),
                    (
                        "Warnings",
                        json!(arr(&it, "resource_errors.warnings").len()),
                    ),
                ]),
                facts: facts(&[
                    ("Title", get(&it, "meta.title")),
                    ("Words", get(&it, "meta.content.plain_text_word_count")),
                ]),
                text: Some(
                    errs.iter()
                        .take(8)
                        .map(|e| {
                            format!(
                                "Line {}: {}",
                                js::tpl(&dot(e, "line")),
                                s(&dot(e, "message"))
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                ..View::default()
            }]
        },
        "web-map" => |b, _| {
            each(b, "links", |u| View {
                title: strip_scheme(&s(u)),
                url: link(u),
                ..View::default()
            })
        },
        "web-extract" => |b, _| {
            each(b, "results", |x| View {
                title: either(s(&dot(x, "title")), || s(&dot(x, "url"))),
                url: link(&or(dot(x, "final_url"), dot(x, "url"))),
                text: Some(s(&dot(x, "text"))),
                date: date(&dot(x, "published_date")),
                by: Some(s(&dot(x, "author"))),
                ..View::default()
            })
        },
        "web-screenshot" => |b, _| {
            each(b, "output.data.items", |x| View {
                title: s(&dot(x, "url")),
                url: link(&dot(x, "url")),
                image: some(s(&dot(x, "image"))),
                ..View::default()
            })
        },
        "google-serp-ai-overview" => |b, i| {
            static TAB: LazyLock<Regex> = LazyLock::new(|| re(r"\.? Opens in new tab\.?"));
            let d = or(get(b, "output.data"), json!({}));
            if !js::truthy(&dot(&d, "answer")) && !js::truthy(&dot(&d, "answerMarkdown")) {
                return vec![];
            }
            let src = arr(&d, "citations")
                .iter()
                .map(|c| Source {
                    title: TAB.replace(&s(&dot(c, "title")), "").into_owned(),
                    url: s(&dot(c, "url")),
                })
                .collect();
            vec![answer(
                "Google AI Overview",
                &s(&or(dot(&d, "answerMarkdown"), dot(&d, "answer"))),
                src,
                &s(&or(dot(&d, "prompt"), get(i, "prompt"))),
            )]
        },
        "google-serp-ai-mode" => |b, _| {
            if !js::truthy(&get(b, "answer.text")) {
                return vec![];
            }
            vec![answer(
                "Google AI Mode",
                &s(&get(b, "answer.text")),
                vec![],
                &s(&dot(b, "query")),
            )]
        },
        "ai-search-chatgpt-scrape" => |b, i| {
            let r = or(get(b, "result"), json!({}));
            if !js::truthy(&dot(&r, "text")) && !js::truthy(&dot(&r, "markdown")) {
                return vec![];
            }
            let src = arr(&r, "sources")
                .iter()
                .map(|x| Source {
                    title: s(&dot(x, "label")),
                    url: s(&dot(x, "url")),
                })
                .collect();
            vec![answer(
                "ChatGPT",
                &s(&or(dot(&r, "markdown"), dot(&r, "text"))),
                src,
                &s(&or(get(i, "q"), get(i, "prompt"))),
            )]
        },
        "ai-search-perplexity-answer" => |b, _| llm(b, "Perplexity"),
        "ai-search-gemini-answer" => |b, _| llm(b, "Gemini"),
        "ai-search-mentions-summary" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: "Mentions in AI answers".into(),
                    stats: stats(&[
                        ("Times named", get(x, "metrics.mentions")),
                        ("How often asked", get(x, "metrics.ai_search_volume")),
                    ]),
                    facts: facts(&[("Assistant", platform(&dot(x, "platform")))]),
                    ..View::default()
                })
                .collect()
        },
        "ai-search-mentions-top-brands" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: s(&dot(x, "brand")),
                    stats: stats(&[
                        ("Times named", get(x, "metrics.mentions")),
                        ("How often asked", get(x, "metrics.ai_search_volume")),
                    ]),
                    facts: facts(&[("Assistant", platform(&dot(x, "platform")))]),
                    ..View::default()
                })
                .collect()
        },
        "ai-search-mentions-top-pages" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: strip_scheme(&s(&dot(x, "page"))),
                    url: link(&dot(x, "page")),
                    stats: stats(&[
                        ("Times cited", get(x, "metrics.mentions")),
                        ("How often asked", get(x, "metrics.ai_search_volume")),
                    ]),
                    facts: facts(&[("Assistant", platform(&dot(x, "platform")))]),
                    ..View::default()
                })
                .collect()
        },
        "ai-search-keywords-volume" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: s(&dot(x, "keyword")),
                    stats: stats(&[("Asked in AI a month", dot(x, "ai_search_volume"))]),
                    ..View::default()
                })
                .collect()
        },
        "google-serp-videos" => |b, _| {
            each(b, "videos", |x| View {
                title: s(&dot(x, "title")),
                by: Some(join_set(&[dot(x, "channel"), dot(x, "source")], " · ")),
                url: link(&dot(x, "link")),
                image: some(s(&dot(x, "imageUrl"))),
                date: some(s(&dot(x, "date"))),
                text: Some(s(&dot(x, "snippet"))),
                stats: stats(&[("Length", dot(x, "duration"))]),
                ..View::default()
            })
        },
        "google-serp-local" => |b, _| {
            tasks(b)
                .iter()
                .map(|x| View {
                    title: s(&dot(x, "title")),
                    by: Some(s(&dot(x, "category"))),
                    url: link(&dot(x, "url")),
                    stats: stats(&[
                        ("Rating", get(x, "rating.value")),
                        ("Reviews", get(x, "rating.votes_count")),
                    ]),
                    facts: facts(&[("Address", dot(x, "address"))]),
                    ..View::default()
                })
                .collect()
        },
        "youtube-search-suggestions" => |b, _| each(b, "data.suggestions", |x| view(s(x))),
        // Creatives
        "meta-ads-library-search" | "meta-ads-library-advertiser" => |b, _| meta_ads(b),
        "linkedin-search-ads" => |b, _| {
            each(b, "ads", |x| View {
                title: either(js::slice(&s(&get(x, "commentary.text")), 90), || {
                    "LinkedIn ad".into()
                }),
                by: Some(s(&get(x, "advertiser.name"))),
                text: Some(s(&get(x, "commentary.text"))),
                url: link(&dot(x, "view_details_link")),
                image: some(s(&get(x, "advertiser.logo_url"))),
                facts: facts(&[(
                    "Format",
                    sv(s(&dot(x, "creative_type")).replace('_', " ").to_lowercase()),
                )]),
                ..View::default()
            })
        },
        "linkedin-ad-detail" => |b, _| {
            each(b, "element.variants", |x| View {
                title: either(s(&get(x, "content.headline")), || "LinkedIn ad".into()),
                by: Some(s(&get(x, "advertiser.name"))),
                text: Some(s(&get(x, "content.description"))),
                url: link(&get(x, "content.targetUrl")),
                image: some(s(&or(
                    get(x, "content.imageUrl"),
                    get(x, "content.videoThumbnailUrl"),
                ))),
                facts: facts(&[
                    (
                        "Format",
                        sv(s(&dot(x, "creativeType")).replace('_', " ").to_lowercase()),
                    ),
                    ("Button", get(x, "content.ctaLabel")),
                ]),
                ..View::default()
            })
        },
        "google-ads-transparency" => |b, _| {
            each(b, "ad_creatives", |x| View {
                title: s(&dot(x, "advertiser")),
                url: link(&dot(x, "details_link")),
                image: some(s(&dot(x, "image"))),
                date: date(&dot(x, "first_shown")),
                stats: stats(&[("Days shown", dot(x, "total_days_shown"))]),
                facts: facts(&[("Format", dot(x, "format"))]),
                ..View::default()
            })
        },
        "tiktok-search-videos" => |b, _| {
            each(b, "data.search_item_list", |x| {
                let v = or(dot(x, "aweme_info"), json!({}));
                let uid = get(&v, "author.unique_id");
                View {
                    title: either(s(&dot(&v, "desc")), || "TikTok video".into()),
                    by: Some(format!("@{}", s(&uid))),
                    url: link(&dot(&v, "share_url")).or_else(|| {
                        js::truthy(&uid).then(|| {
                            format!(
                                "https://www.tiktok.com/@{}/video/{}",
                                js::tpl(&uid),
                                js::tpl(&dot(&v, "aweme_id"))
                            )
                        })
                    }),
                    image: some(s(arr(&v, "video.cover.url_list")
                        .first()
                        .unwrap_or(&Value::Null))),
                    date: date(&dot(&v, "create_time")),
                    stats: stats(&[
                        ("Views", get(&v, "statistics.play_count")),
                        ("Likes", get(&v, "statistics.digg_count")),
                        ("Comments", get(&v, "statistics.comment_count")),
                    ]),
                    ..View::default()
                }
            })
        },
        "tiktok-trends-hashtags" => |b, _| {
            each(b, "output.data.items", |x| View {
                title: format!("#{}", s(&dot(x, "hashtag"))),
                stats: stats(&[
                    ("Rank", dot(x, "rank")),
                    ("Posts", dot(x, "posts")),
                    ("Views", dot(x, "views")),
                ]),
                ..View::default()
            })
        },
        "tiktok-trends-searches" => |b, _| {
            each(b, "data.trending_search_words", |x| {
                view(s(&dot(x, "trendingSearchWord")))
            })
        },
        "tiktok-video-comments" => |b, _| {
            each(b, "data.comments", |x| View {
                title: s(&dot(x, "text")),
                by: Some(s(&get(x, "user.nickname"))),
                stats: stats(&[("Likes", dot(x, "digg_count"))]),
                ..View::default()
            })
        },
        "instagram-search-reels" => |b, _| {
            each(b, "output.data.reels", |x| View {
                title: either(js::slice(first_line(&s(&dot(x, "caption"))), 100), || {
                    "Reel".into()
                }),
                by: Some(format!("@{}", s(&dot(x, "username")))),
                text: Some(s(&dot(x, "caption"))),
                url: link(&dot(x, "url")),
                image: some(s(&dot(x, "thumbnail"))),
                date: date(&dot(x, "createdUtc")),
                stats: stats(&[
                    ("Views", dot(x, "views")),
                    ("Likes", dot(x, "likes")),
                    ("Comments", dot(x, "comments")),
                ]),
                facts: facts(&[("Paid partnership", yes(&dot(x, "paidPartnership")))]),
                ..View::default()
            })
        },
        "instagram-user-reels" => |b, _| {
            each(b, "rows", |x| View {
                title: either(s(&dot(x, "caption")), || "Reel".into()),
                url: link(&dot(x, "url")),
                image: some(s(&dot(x, "thumbnail"))),
                stats: stats(&[
                    ("Plays", dot(x, "plays")),
                    ("Likes", dot(x, "likes")),
                    ("Comments", dot(x, "comments")),
                ]),
                ..View::default()
            })
        },
        "youtube-search-videos" => |b, _| {
            each(b, "data.videos", |x| {
                let vid = dot(x, "video_id");
                let fallback = if js::truthy(&vid) {
                    sv(format!("https://www.youtube.com/watch?v={}", js::tpl(&vid)))
                } else {
                    sv("")
                };
                View {
                    title: s(&dot(x, "title")),
                    by: Some(s(&or(dot(x, "author"), dot(x, "channel_name")))),
                    url: link(&or(dot(x, "video_url"), fallback)),
                    image: some(s(&or(
                        get(arr(x, "thumbnails").first().unwrap_or(&Value::Null), "url"),
                        dot(x, "thumbnail"),
                    ))),
                    stats: stats(&[
                        ("Views", or(dot(x, "number_of_views"), dot(x, "views"))),
                        ("Length", dot(x, "video_length")),
                    ]),
                    facts: facts(&[("Published", dot(x, "published_time"))]),
                    ..View::default()
                }
            })
        },
        "youtube-video-comments" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "text")),
                by: Some(s(&dot(x, "author"))),
                url: link(&dot(x, "url")),
                date: some(s(&dot(x, "published"))),
                stats: stats(&[("Likes", dot(x, "likes")), ("Replies", dot(x, "replies"))]),
                facts: facts(&[
                    ("Pinned", yes(&dot(x, "pinned"))),
                    ("Hearted by the creator", yes(&dot(x, "hearted_by_creator"))),
                ]),
                ..View::default()
            })
        },
        "ugc-clips-search" => |b, _| {
            each(b, "videos", |x| {
                let price = dot(x, "price");
                View {
                    title: s(&dot(x, "title")),
                    by: Some(s(&dot(x, "model_name"))),
                    text: Some(s(&dot(x, "description"))),
                    url: link(&dot(x, "preview_url")),
                    image: some(s(&dot(x, "thumbnail_url"))),
                    stats: stats(&[
                        ("Seconds", dot(x, "duration_seconds")),
                        (
                            "Price",
                            if price.is_null() {
                                Value::Null
                            } else {
                                sv(format!("${}", js::tpl(&price)))
                            },
                        ),
                    ]),
                    facts: facts(&[
                        ("Emotion", dot(x, "emotion")),
                        ("Setting", dot(x, "location")),
                        ("Age", dot(x, "age_range")),
                        ("Outfit", dot(x, "outfit")),
                    ]),
                    ..View::default()
                }
            })
        },
        "creators-search" => |b, _| {
            each(b, "results", |x| {
                let t = s(&dot(x, "title"));
                View {
                    title: either(t.split(" on ").next().unwrap_or("").to_string(), || {
                        t.clone()
                    }),
                    text: Some(t.clone()),
                    url: link(&dot(x, "url")),
                    ..View::default()
                }
            })
        },
        "creators-profile" => |b, _| {
            let r = or(get(b, "result"), json!({}));
            let ig = or(dot(&r, "instagram"), json!({}));
            let user = dot(&ig, "username");
            let eng = dot(&ig, "engagement_percent");
            vec![View {
                title: s(&or(
                    or(dot(&ig, "full_name"), dot(&r, "first_name")),
                    sv("Creator"),
                )),
                by: js::truthy(&user).then(|| format!("@{}", js::tpl(&user))),
                text: Some(s(&dot(&ig, "biography"))),
                url: link(&or(dot(&r, "instagram_link"), dot(&r, "youtube_link"))),
                image: some(s(&dot(&ig, "profile_picture"))),
                stats: stats(&[
                    ("Followers", dot(&ig, "follower_count")),
                    (
                        "Engagement",
                        if eng.is_null() {
                            Value::Null
                        } else {
                            sv(format!("{}%", js::tpl(&eng)))
                        },
                    ),
                    ("Avg likes", dot(&ig, "avg_likes")),
                ]),
                facts: facts(&[
                    ("Email", dot(&r, "email")),
                    ("Location", dot(&r, "location")),
                    ("Brand deals", yes(&dot(&r, "has_brand_deals"))),
                ]),
                ..View::default()
            }]
        },
        "companies-brand-assets" => |b, _| {
            let mut out = each(b, "brand.logos", |x| View {
                title: format!("Logo · {}", s(&dot(x, "mode"))),
                image: some(s(&dot(x, "url"))),
                url: link(&dot(x, "url")),
                facts: facts(&[("Type", dot(x, "type"))]),
                ..View::default()
            });
            out.extend(each(b, "brand.colors", |x| View {
                title: s(&dot(x, "hex")),
                by: Some(s(&dot(x, "name"))),
                ..View::default()
            }));
            out
        },
        "companies-brand-fonts" => |b, _| {
            each(b, "fonts", |x| {
                let pw = dot(x, "percent_words");
                let mut uses = arr(x, "uses");
                uses.truncate(6);
                View {
                    title: s(&dot(x, "font")),
                    stats: stats(&[(
                        "Of the words",
                        if pw.is_null() {
                            Value::Null
                        } else {
                            sv(format!("{}%", js::tpl(&pw)))
                        },
                    )]),
                    facts: facts(&[
                        ("Used for", Value::Array(uses)),
                        ("Fallbacks", Value::Array(arr(x, "fallbacks"))),
                    ]),
                    ..View::default()
                }
            })
        },
        "companies-brand-styleguide" => |b, _| {
            let g = or(get(b, "styleguide"), json!({}));
            vec![View {
                title: format!("{} style guide", s(&get(b, "domain"))),
                facts: facts(&[
                    ("Accent", get(&g, "colors.accent")),
                    ("Background", get(&g, "colors.background")),
                    ("Text", get(&g, "colors.text")),
                    ("Heading font", get(&g, "typography.headings.h1.fontFamily")),
                    ("Body font", get(&g, "typography.p.fontFamily")),
                    (
                        "Button",
                        get(&g, "components.button.primary.backgroundColor"),
                    ),
                ]),
                ..View::default()
            }]
        },
        "web-search-images" => |b, _| {
            each(b, "results", |x| View {
                title: s(&dot(x, "title")),
                url: link(&dot(x, "url")),
                image: some(s(&or(get(x, "thumbnail.src"), dot(x, "url")))),
                ..View::default()
            })
        },
        // LinkedIn and social
        "linkedin-search-posts" => |b, _| {
            each(b, "elements", |x| View {
                title: js::slice(first_line(&s(&dot(x, "content"))), 120),
                by: Some(join_set(
                    &[get(x, "author.name"), get(x, "author.info")],
                    " · ",
                )),
                text: Some(s(&dot(x, "content"))),
                url: link(&dot(x, "linkedinUrl")),
                date: date(&get(x, "postedAt.date")),
                stats: stats(&[
                    ("Likes", get(x, "engagement.likes")),
                    ("Comments", get(x, "engagement.comments")),
                    ("Shares", get(x, "engagement.shares")),
                ]),
                ..View::default()
            })
        },
        "linkedin-user-posts" => |b, _| {
            each(b, "posts", |x| View {
                title: js::slice(first_line(&s(&dot(x, "content"))), 120),
                by: Some(join_set(
                    &[get(x, "profile.name"), get(x, "profile.headline")],
                    " · ",
                )),
                text: Some(s(&dot(x, "content"))),
                url: link(&dot(x, "shareUrl")),
                image: some(s(&dot(x, "imageUrl"))),
                date: date(&dot(x, "date")),
                stats: stats(&[
                    ("Reactions", dot(x, "reactionCount")),
                    ("Comments", dot(x, "commentCount")),
                    ("Reposts", dot(x, "sharesCount")),
                ]),
                facts: facts(&[("Kind", dot(x, "postType"))]),
                ..View::default()
            })
        },
        "linkedin-company-posts" => |b, _| {
            let mut all = arr(b, "data.posts");
            all.extend(arr(b, "posts"));
            all.extend(arr(b, "data.data"));
            all.iter()
                .map(|x| {
                    let text = s(&or(dot(x, "text"), dot(x, "content")));
                    View {
                        title: js::slice(first_line(&text), 120),
                        text: Some(text.clone()),
                        url: link(&or(dot(x, "url"), dot(x, "post_url"))),
                        date: date(&or(dot(x, "posted_at"), dot(x, "date"))),
                        stats: stats(&[
                            (
                                "Reactions",
                                or(dot(x, "num_reactions"), dot(x, "reactionCount")),
                            ),
                            (
                                "Comments",
                                or(dot(x, "num_comments"), dot(x, "commentCount")),
                            ),
                        ]),
                        ..View::default()
                    }
                })
                .collect()
        },
        "x-search-posts" => |b, _| {
            each(b, "output.data.items", |x| View {
                title: js::slice(&s(&dot(x, "text")), 140),
                by: Some(format!(
                    "{} @{}",
                    s(&dot(x, "authorName")),
                    s(&dot(x, "authorUsername"))
                )),
                text: Some(s(&dot(x, "text"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "createdUtc")),
                stats: stats(&[
                    ("Views", dot(x, "viewCount")),
                    ("Likes", dot(x, "likeCount")),
                    ("Replies", dot(x, "replyCount")),
                    ("Reposts", dot(x, "retweetCount")),
                ]),
                facts: facts(&[("A reply", yes(&dot(x, "isReply")))]),
                ..View::default()
            })
        },
        "x-user-posts" => |b, _| {
            each(b, "output.data.tweets", |x| View {
                title: js::slice(&s(&dot(x, "text")), 140),
                text: Some(s(&dot(x, "text"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "createdUtc")),
                stats: stats(&[
                    ("Views", dot(x, "views")),
                    ("Likes", dot(x, "likes")),
                    ("Replies", dot(x, "replies")),
                    ("Reposts", dot(x, "retweets")),
                ]),
                facts: facts(&[("A reply", yes(&dot(x, "isReply")))]),
                ..View::default()
            })
        },
        "x-trending-topics" => |b, _| {
            each(b, "data.trends", |x| View {
                title: s(&dot(x, "name")),
                by: Some(s(&dot(x, "context"))),
                ..View::default()
            })
        },
        // Reddit's search: posts sit in its page components.
        "reddit-search-posts" => |b, _| {
            arr(b, "data.search.dynamic.components.main.edges")
                .iter()
                .flat_map(|e| arr(e, "node.children"))
                .map(|c| get(&c, "post"))
                .filter(js::truthy)
                .map(|x| {
                    let perma = dot(&x, "permalink");
                    let fallback = if js::truthy(&perma) {
                        sv(format!("https://www.reddit.com{}", js::tpl(&perma)))
                    } else {
                        sv("")
                    };
                    View {
                        title: s(&or(dot(&x, "postTitle"), dot(&x, "title"))),
                        by: some(s(&get(&x, "subreddit.prefixedName"))),
                        url: link(&or(dot(&x, "url"), fallback)),
                        date: some(js::slice(&s(&dot(&x, "createdAt")), 10)),
                        stats: stats(&[
                            ("Score", dot(&x, "score")),
                            ("Comments", dot(&x, "commentCount")),
                        ]),
                        ..View::default()
                    }
                })
                .collect()
        },
        "reddit-subreddit-posts" => |b, _| {
            each(b, "data.subredditV3.elements.edges", |e| {
                let x = or(dot(e, "node"), json!({}));
                let perma = dot(&x, "permalink");
                View {
                    title: s(&or(dot(&x, "postTitle"), dot(&x, "title"))),
                    by: Some(s(&get(&x, "authorInfo.name"))),
                    url: link(&if js::truthy(&perma) {
                        sv(format!("https://www.reddit.com{}", js::tpl(&perma)))
                    } else {
                        dot(&x, "url")
                    }),
                    stats: stats(&[
                        ("Score", dot(&x, "score")),
                        ("Comments", dot(&x, "commentCount")),
                    ]),
                    ..View::default()
                }
            })
        },
        "hackernews-search-stories" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "author"))),
                url: link(&or(dot(x, "hn_url"), dot(x, "url"))),
                date: date(&dot(x, "created")),
                text: Some(s(&dot(x, "text"))),
                stats: stats(&[
                    ("Points", dot(x, "points")),
                    ("Comments", dot(x, "comments")),
                ]),
                facts: facts(&[("Links to", dot(x, "url"))]),
                ..View::default()
            })
        },
        "producthunt-launches-today" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "name")),
                by: Some(s(&dot(x, "topic"))),
                text: Some(s(&dot(x, "tagline"))),
                url: link(&dot(x, "url")),
                stats: stats(&[("Votes", dot(x, "votes"))]),
                ..View::default()
            })
        },
        "medium-posts-list" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "author"))),
                url: link(&or(dot(x, "url"), dot(x, "link"))),
                date: date(&or(dot(x, "published"), dot(x, "date"))),
                text: Some(clean(&dot(x, "summary"))),
                ..View::default()
            })
        },
        "substack-publication-posts" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "author"))),
                text: Some(s(&dot(x, "subtitle"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "date")),
                stats: stats(&[
                    ("Likes", dot(x, "likes")),
                    ("Comments", dot(x, "comments")),
                    ("Words", dot(x, "words")),
                ]),
                facts: facts(&[("Paid subscribers only", yes(&dot(x, "paywalled")))]),
                ..View::default()
            })
        },
        // Threads and Instagram: the account's own posts (an Instagram list can hold posts it is only tagged in, so who
        // posted it is kept).
        "threads-user-posts" => |b, _| {
            each(b, "rows", |x| View {
                title: js::slice(&s(&dot(x, "text")), 140),
                by: Some(s(&dot(x, "username"))),
                text: Some(s(&dot(x, "text"))),
                url: link(&dot(x, "url")),
                date: date(&dot(x, "posted")),
                stats: stats(&[
                    ("Likes", dot(x, "likes")),
                    ("Replies", dot(x, "replies")),
                    ("Reposts", dot(x, "reposts")),
                ]),
                ..View::default()
            })
        },
        "instagram-user-posts" => |b, _| {
            each(b, "rows", |x| View {
                title: js::slice(&either(s(&dot(x, "caption")), || "Post".into()), 140),
                by: Some(s(&dot(x, "owner"))),
                text: Some(s(&dot(x, "caption"))),
                url: link(&dot(x, "url")),
                image: some(s(&dot(x, "image"))),
                date: date(&dot(x, "taken_at")),
                stats: stats(&[("Likes", dot(x, "likes")), ("Comments", dot(x, "comments"))]),
                facts: facts(&[("Kind", dot(x, "kind"))]),
                ..View::default()
            })
        },
        // PR & Media
        "web-search-news" => |b, _| {
            each(b, "results", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&or(dot(x, "publisher"), dot(x, "site_name")))),
                url: link(&dot(x, "url")),
                date: some(s(&dot(x, "date"))),
                text: Some(s(&dot(x, "snippet"))),
                ..View::default()
            })
        },
        "google-serp-news" => |b, _| {
            each(b, "news_results", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "source"))),
                url: link(&dot(x, "link")),
                date: Some(date(&dot(x, "published_at")).unwrap_or_else(|| s(&dot(x, "date")))),
                text: Some(s(&dot(x, "snippet"))),
                ..View::default()
            })
        },
        "companies-news-feed" => |b, _| {
            let inc = arr(b, "included");
            each(b, "data", |x| {
                let c = attributes_of(&inc, &get(x, "relationships.company1.data.id"));
                View {
                    title: s(&get(x, "attributes.summary")),
                    by: Some(s(&or(opt_dot(&c, "company_name"), opt_dot(&c, "domain")))),
                    date: date(&or(
                        get(x, "attributes.effective_date"),
                        get(x, "attributes.found_at"),
                    )),
                    text: Some(s(&get(x, "attributes.article_sentence"))),
                    url: link(&opt_dot(&c, "domain")),
                    facts: facts(&[
                        (
                            "Kind",
                            sv(s(&get(x, "attributes.category")).replace('_', " ")),
                        ),
                        ("Event", get(x, "attributes.event")),
                    ]),
                    ..View::default()
                }
            })
        },
        "research-papers-search" => |b, _| {
            each(b, "results", |x| {
                let authors: Vec<Value> = arr(x, "authors").into_iter().take(4).collect();
                View {
                    title: s(&dot(x, "title")),
                    by: Some(either(join(&authors, ", "), || s(&dot(x, "authors")))),
                    url: link(&dot(x, "url")),
                    date: Some(
                        date(&dot(x, "publication_date")).unwrap_or_else(|| s(&dot(x, "year"))),
                    ),
                    text: Some(js::slice(
                        &s(&or(dot(x, "content"), dot(x, "abstract"))),
                        1500,
                    )),
                    stats: stats(&[("Cited by", dot(x, "citation_count"))]),
                    ..View::default()
                }
            })
        },
        "web-search-publications" => |b, _| {
            each(b, "results", |x| View {
                title: s(&dot(x, "title")),
                by: Some(join(&arr(x, "authors"), ", ")),
                url: link(&dot(x, "url")),
                date: some(s(&dot(x, "year"))),
                text: Some(s(&dot(x, "snippet"))),
                stats: stats(&[("Cited by", dot(x, "cited_by_count"))]),
                facts: facts(&[
                    ("Published in", dot(x, "venue")),
                    ("PDF", dot(x, "pdf_url")),
                ]),
                ..View::default()
            })
        },
        "web-search-podcasts" => |b, _| {
            each(b, "results", |x| View {
                title: s(&dot(x, "title")),
                url: link(&dot(x, "url")),
                image: some(s(&dot(x, "image"))),
                date: date(&dot(x, "publishedDate")),
                text: Some(join(&arr(x, "highlights"), " … ")),
                ..View::default()
            })
        },
        "spotify-search" => |b, _| {
            let mut all = arr(b, "shows.items");
            all.extend(arr(b, "podcasts"));
            all.iter()
                .map(|x| View {
                    title: s(&dot(x, "name")),
                    by: Some(s(&dot(x, "publisher"))),
                    url: link(&or(get(x, "external_urls.spotify"), dot(x, "url"))),
                    image: some(s(&get(
                        arr(x, "images").first().unwrap_or(&Value::Null),
                        "url",
                    ))),
                    text: Some(s(&dot(x, "description"))),
                    stats: stats(&[("Episodes", dot(x, "total_episodes"))]),
                    ..View::default()
                })
                .collect()
        },
        "spotify-podcast-episodes" => |b, _| {
            let mut all = arr(b, "episodes");
            all.extend(arr(b, "items"));
            all.iter()
                .map(|x| {
                    let d = dot(x, "duration_ms");
                    View {
                        title: s(&or(dot(x, "name"), dot(x, "title"))),
                        url: link(&or(get(x, "external_urls.spotify"), dot(x, "url"))),
                        date: date(&dot(x, "release_date")),
                        text: Some(s(&dot(x, "description"))),
                        stats: stats(&[(
                            "Minutes",
                            if js::truthy(&d) {
                                js::jnum(js::round(js::to_number(&d) / 60000.))
                            } else {
                                Value::Null
                            },
                        )]),
                        ..View::default()
                    }
                })
                .collect()
        },
        "web-answer" => |b, i| {
            if !js::truthy(&get(b, "answer")) {
                return vec![];
            }
            let src = arr(b, "citations")
                .iter()
                .map(|c| Source {
                    title: s(&dot(c, "title")),
                    url: s(&dot(c, "url")),
                })
                .collect();
            vec![answer(
                "Answer",
                &s(&dot(b, "answer")),
                src,
                &s(&get(i, "query")),
            )]
        },
        "glassdoor-company-reviews" => |b, _| {
            each(b, "rows", |x| {
                let part = |k: &str, label: &str| {
                    let v = dot(x, k);
                    js::truthy(&v).then(|| format!("{label}: {}", s(&v)))
                };
                let rec = dot(x, "recommends");
                View {
                    title: s(&dot(x, "title")),
                    by: Some(s(&dot(x, "job_title"))),
                    url: link(&dot(x, "url")),
                    date: date(&dot(x, "date")),
                    text: Some(
                        [
                            part("pros", "Pros"),
                            part("cons", "Cons"),
                            part("advice", "Advice"),
                        ]
                        .into_iter()
                        .flatten()
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n"),
                    ),
                    stats: stats(&[("Rating", dot(x, "rating"))]),
                    facts: facts(&[
                        (
                            "Recommends",
                            match rec {
                                Value::Bool(true) => sv("Yes"),
                                Value::Bool(false) => sv("No"),
                                _ => Value::Null,
                            },
                        ),
                        ("Still there", yes(&dot(x, "current"))),
                    ]),
                    ..View::default()
                }
            })
        },
        "web-feed-read" => |b, _| {
            each(b, "rows", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "author"))),
                url: link(&or(dot(x, "link"), dot(x, "id"))),
                date: date(&dot(x, "published")),
                text: Some(clean(&dot(x, "summary"))),
                ..View::default()
            })
        },
        "web-search" => |b, _| {
            each(b, "results", |x| View {
                title: s(&dot(x, "title")),
                by: Some(s(&dot(x, "site_name"))),
                url: link(&dot(x, "url")),
                text: Some(s(&dot(x, "snippet"))),
                ..View::default()
            })
        },
        _ => return None,
    };
    Some(r)
}

/// Does this tool have a reader for its real response?
pub fn reads(tool: &str) -> bool {
    reader(tool).is_some()
}
fn shown(v: &View) -> bool {
    static BAD: LazyLock<Regex> = LazyLock::new(|| re(r"(?-u:\b)undefined(?-u:\b)|\[object "));
    !v.title.is_empty() && !BAD.is_match(&v.title)
}
/// The tool's own reader only (None when it has none; empty when it threw).
pub fn read_own(tool: &str, body: &Value, input: &Value) -> Option<Vec<View>> {
    let r = reader(tool)?;
    THREW.with(|t| t.set(false));
    let rows = r(body, input);
    if THREW.with(Cell::take) {
        return Some(vec![]);
    }
    Some(rows.into_iter().filter(shown).map(unbrand).collect())
}
/// The data service's standard shapes, read for the screen (no tool-specific reader needed).
pub fn read_standard(body: &Value) -> Vec<View> {
    from_standard(body)
        .into_iter()
        .filter(shown)
        .map(unbrand)
        .collect()
}
/// The tool's reader, else the standard shapes (routed tools answer in those whichever provider served them).
pub fn read_rows(tool: &str, body: &Value, input: &Value) -> Option<Vec<View>> {
    let own = read_own(tool, body, input);
    if own.as_ref().is_some_and(|o| !o.is_empty()) {
        return own;
    }
    let std = read_standard(body);
    if std.is_empty() { own } else { Some(std) }
}

// ---- the standard shapes (routed tools) -----------------------------------------------------------------------------
const LISTS: [&str; 18] = [
    "companies",
    "jobs",
    "people",
    "articles",
    "places",
    "results",
    "rows",
    "keywords",
    "backlinks",
    "anchors",
    "pages",
    "sources",
    "ads",
    "videos",
    "comments",
    "reels",
    "posts",
    "series",
];
fn first(o: &Value, ps: &[&str]) -> Value {
    for p in ps {
        let v = get(o, p);
        if !v.is_null() && !s(&v).is_empty() && !v.is_object() && !v.is_array() {
            return v;
        }
    }
    Value::Null
}
/// One item, whatever it is: a title, who or where it's from, a link, a date, the numbers that matter.
fn std_item(x0: &Value) -> View {
    let mut x = or(or(get(x0, "node"), get(x0, "aweme_info")), x0.clone());
    // Reddit's feed cells: the title cell, the author line; the post's address from its id (t3_<id>).
    if let Some(cells) = x.get("cells").and_then(Value::as_array) {
        let mut c = Map::new();
        for cell in cells {
            if let Some(o) = cell.as_object() {
                for (k, v) in o {
                    c.insert(k.clone(), v.clone());
                }
            }
        }
        let c = Value::Object(c);
        let url = x
            .get("groupId")
            .and_then(Value::as_str)
            .and_then(|g| g.strip_prefix("t3_"))
            .map(|id| format!("https://www.reddit.com/comments/{id}"));
        x = json!({ "title": get(&c, "titleCell.title"), "author": get(&c, "authorName"), "date": get(&c, "createdAt"), "url": url });
    }
    let name = first(
        &x,
        &[
            "full_name",
            "name",
            "title",
            "attributes.title",
            "postTitle",
            "headline",
            "keyword",
            "value",
            "anchor",
            "caption",
            "desc",
            "content",
            "text",
            "body",
            "snippet",
            "label",
            "date",
            "email",
            "phone",
        ],
    );
    let name = if name.is_null() {
        sv(join_set(
            &[get(&x, "first_name"), get(&x, "last_name")],
            " ",
        ))
    } else {
        name
    };
    let by = first(
        &x,
        &[
            "company",
            "company_name",
            "relationships.company.data.attributes.company_name",
            "author.nickname",
            "author.displayName",
            "author.name",
            "authorName",
            "authorHandle",
            "author",
            "displayName",
            "username",
            "channel",
            "publisher",
            "site_name",
            "domain",
            "page_name",
            "username",
            "ownerUsername",
            "industry",
            "industries",
            "location",
        ],
    );
    let title = js::slice(
        first_line(&either(s(&name), || {
            strip_scheme(&s(&first(&x, &["url", "link"])))
        })),
        160,
    );
    let text = s(&first(
        &x,
        &[
            "about",
            "summary",
            "description",
            "snippet",
            "content",
            "text",
            "body",
            "desc",
        ],
    ));
    let backlinks = get(&x, "backlinks");
    let mut st = stats(&[
        ("Searches", or(get(&x, "volume"), get(&x, "search_volume"))),
        ("Difficulty", get(&x, "difficulty")),
        ("CPC", get(&x, "cpc")),
        (
            "Views",
            or(
                or(
                    or(get(&x, "number_of_views"), get(&x, "plays")),
                    get(&x, "views"),
                ),
                get(&x, "statistics.play_count"),
            ),
        ),
        (
            "Likes",
            [
                get(&x, "likes"),
                get(&x, "likeCount"),
                get(&x, "digg_count"),
                get(&x, "reactionCount"),
                get(&x, "engagement.likes"),
                get(&x, "statistics.digg_count"),
            ]
            .into_iter()
            .find(|v| !v.is_null())
            .unwrap_or(Value::Null),
        ),
        (
            "Comments",
            or(
                or(get(&x, "comments"), get(&x, "replyCount")),
                get(&x, "statistics.comment_count"),
            ),
        ),
        ("Position", or(get(&x, "position"), get(&x, "rank_group"))),
        ("Employees", get(&x, "employees")),
        ("Rating", or(get(&x, "rating.value"), get(&x, "rating"))),
        (
            "Backlinks",
            if backlinks.is_number() {
                backlinks
            } else {
                Value::Null
            },
        ),
        ("Cited by", get(&x, "cited_by_count")),
    ]);
    st.truncate(4);
    let by = s(&by);
    View {
        by: (!by.is_empty() && by != title).then_some(by),
        url: link(&first(
            &x,
            &[
                "url",
                "link",
                "ad_url",
                "post_url",
                "linkedin_url",
                "profile_url",
                "website_url",
                "website",
                "permalink",
                "url_from",
                "pdf_url",
                "attributes.url",
                "share_url",
            ],
        )),
        image: link(&first(&x, &["thumbnail", "image", "avatarUrl", "logo"])),
        date: some(s(&first(
            &x,
            &[
                "date",
                "published",
                "published_at",
                "publishedTime",
                "createdUtc",
                "create_time",
                "first_seen",
                "attributes.first_seen_at",
            ],
        ))),
        text: (!text.is_empty() && text != title).then(|| js::slice(&text, 600)),
        stats: st,
        title,
        ..View::default()
    }
}
/// The standard shapes: an AI's answer, a list under a known name, or one record.
pub fn from_standard(body: &Value) -> Vec<View> {
    let Some(o) = body.as_object() else {
        return vec![];
    };
    if let Some(a) = o
        .get("answer")
        .and_then(Value::as_str)
        .filter(|a| !js::trim(a).is_empty())
    {
        let src = o
            .get("sources")
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .map(|x| Source {
                        title: either(s(&or(get(x, "label"), get(x, "title"))), || {
                            strip_scheme(&s(&get(x, "url")))
                        }),
                        url: s(&get(x, "url")),
                    })
                    .filter(|x| !x.url.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        return vec![answer("The answer", a, src, "")];
    }
    for k in LISTS {
        if let Some(list) = o.get(k).and_then(Value::as_array)
            && list
                .first()
                .is_some_and(|x| x.is_object() || x.is_array() || x.is_null())
        {
            return list.iter().map(std_item).collect();
        }
    }
    if let Some(list) = o
        .get("keywords")
        .and_then(Value::as_array)
        .filter(|l| !l.is_empty())
    {
        return list
            .iter()
            .map(|k| {
                std_item(&if k.is_string() {
                    json!({ "value": k })
                } else {
                    k.clone()
                })
            })
            .collect();
    }
    // One record (an enriched company or person, an email, a phone, a page's numbers).
    let spread = |m: &Value, title: Value| {
        let mut out = match m {
            Value::Object(x) => x.clone(),
            Value::Array(a) => a
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect(),
            _ => Map::new(),
        };
        out.insert("title".into(), title);
        Value::Object(out)
    };
    let metrics = get(body, "metrics");
    let summary = get(body, "summary");
    let one = if js::truthy(&metrics) && (metrics.is_object() || metrics.is_array()) {
        spread(&metrics, or(get(body, "url"), sv("Page metrics")))
    } else if js::truthy(&summary) && (summary.is_object() || summary.is_array()) {
        spread(&summary, sv("Backlinks"))
    } else {
        body.clone()
    };
    let mut v = std_item(&one);
    if v.title.is_empty() {
        return vec![];
    }
    v.facts = one
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(_, x)| {
                    !x.is_null() && x.as_str() != Some("") && !x.is_object() && !x.is_array()
                })
                .take(10)
                .map(|(k, x)| (k.replace('_', " "), s(x)))
                .collect()
        })
        .unwrap_or_default();
    vec![v]
}

/// Customers never see who supplies the data: links to a data supplier's own site are dropped.
fn supplier_link(u: Option<&str>) -> bool {
    static HOSTS: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)(^|\.)(exa\.ai|brand\.dev|hunter\.io|apify\.com|hirebase\.org|tikhub\.io|serpapi\.com|dataforseo\.com|dansugcmodels\.com|crawl4ai\.com|scrapecreators\.com|predictleads\.com|theirstack\.com|aviato\.co|moz\.com/api|openmart\.ai|fetchin\.io|harvestapi\.ai|influencers\.club|blitzapi\.ai|leadmagic\.io|icypeas\.com|tomba\.io|valyu\.network|bravesearch\.com|seranking\.com/api|spyfu\.com/api|justoneapi\.com|adyntel\.com|jobspipe\.com|companyenrich\.com|moltsets\.com|aiark\.com|thecompaniesapi\.com|fundable\.com|anyapi\.io|treg\.dev|tinyfish\.ai)$",
        )
    });
    let Some(u) = u.filter(|u| !u.is_empty()) else {
        return false;
    };
    let Ok(url) = reqwest::Url::parse(u) else {
        return false;
    };
    let host = url.host_str().unwrap_or("");
    let h = host.strip_prefix("www.").unwrap_or(host);
    HOSTS.is_match(h) || HOSTS.is_match(&format!("{h}{}", url.path()))
}
fn unbrand(v: View) -> View {
    View {
        url: v.url.filter(|u| !supplier_link(Some(u))),
        facts: v
            .facts
            .into_iter()
            .filter(|(_, x)| !supplier_link(Some(x)))
            .collect(),
        sources: v.sources.map(|s| {
            s.into_iter()
                .filter(|x| !supplier_link(Some(&x.url)))
                .collect()
        }),
        ..v
    }
}

#[derive(Deserialize)]
struct Example {
    asked: Option<String>,
    body: Value,
}
static EXAMPLES: LazyLock<HashMap<String, Example>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/toolkit/examples.json"))
        .expect("checked-in examples")
});
/// A sample that names one of our data suppliers isn't shown: customers never see who supplies the data.
pub static SUPPLIER_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?-u:\b)(adyntel|aiark|anyapi|aviato|blitz ?api|brand\.?dev|brave ?search|companyenrich|crawl4ai|dansugc|dataforseo|exa\.ai|fetchin|fundable|harvest ?api|hunter\.io|icypeas|influencers ?club|jobspipe|justoneapi|lead ?magic|moltsets|moz|openmart|predict ?leads|scrape ?creators|se ?ranking|serp ?api|serper|spyfu|the ?companies ?api|their ?stack|tikhub|tomba|valyu|treg|contactout|tinyfish)(?-u:\b)",
    )
});
fn usable(v: &View) -> bool {
    static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)synthetic example|redacted|nested object truncated|^example (company|person|founder|coffee|image)$|^alex example$|^a company$|^tiktok video$|example\.(com|invalid)",
        )
    });
    let visible = json!([
        v.title,
        v.by,
        v.text,
        v.facts,
        v.stats,
        v.sources
            .as_ref()
            .map(|s| s.iter().map(|x| x.title.clone()).collect::<Vec<_>>()),
        v.brands
    ]);
    ![
        v.title.as_str(),
        v.by.as_deref().unwrap_or(""),
        v.url.as_deref().unwrap_or(""),
    ]
    .iter()
    .any(|x| PLACEHOLDER.is_match(x))
        && !SUPPLIER_WORDS.is_match(&serde_json::to_string(&visible).unwrap_or_default())
}
/// A tool's sample: the catalog's real example response, read like a live one, and what it was asked.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sample {
    pub rows: Vec<View>,
    pub asked: Option<String>,
}
pub fn sample(tool: &str) -> Option<Sample> {
    static DIGITS: LazyLock<Regex> = LazyLock::new(|| re("^[0-9]+$"));
    static TEST: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)nonexistent|example\."));
    let e = EXAMPLES.get(tool)?;
    if !reads(tool) {
        return None;
    }
    let rows: Vec<View> = read_rows(tool, &e.body, &Value::Null)
        .unwrap_or_default()
        .into_iter()
        .filter(usable)
        .collect();
    if rows.is_empty() {
        return None;
    }
    // An AI answer says what it was asked; ids and test words aren't worth showing.
    let from_answer = rows[0]
        .by
        .as_deref()
        .and_then(|b| b.strip_prefix("Asked: "))
        .map(str::to_owned);
    let asked = from_answer.or_else(|| {
        e.asked.clone().filter(|a| {
            !a.is_empty() && !DIGITS.is_match(a) && !TEST.is_match(a) && !SUPPLIER_WORDS.is_match(a)
        })
    });
    Some(Sample { rows, asked })
}

/// Made-up rows as readable rows, for tools whose catalog example can't be shown.
pub fn from_flat(r: &Map<String, Value>, names: &Map<String, Value>) -> View {
    let is_url = |v: &Value| {
        v.as_str()
            .is_some_and(|x| x.starts_with("http://") || x.starts_with("https://"))
    };
    let keys: Vec<&String> = r.keys().collect();
    let t = keys.first().map_or("", |k| k.as_str());
    let name = |k: &str| names.get(k).map_or_else(|| k.to_string(), js::tpl);
    View {
        title: s(r.get(t).unwrap_or(&Value::Null)),
        url: r.values().find(|v| is_url(v)).map(js::string),
        text: match (r.get("text"), r.get("said")) {
            (Some(Value::String(x)), _) if t != "text" => Some(x.clone()),
            (_, Some(Value::String(x))) => Some(x.clone()),
            _ => None,
        },
        stats: keys
            .iter()
            .skip(1)
            .filter(|k| r[k.as_str()].is_number())
            .map(|k| (name(k), num(&r[k.as_str()])))
            .collect(),
        facts: keys
            .iter()
            .skip(1)
            .filter(|k| {
                let v = &r[k.as_str()];
                v.as_str().is_some_and(|x| !x.is_empty())
                    && !is_url(v)
                    && k.as_str() != "text"
                    && k.as_str() != "said"
            })
            .map(|k| (name(k), s(&r[k.as_str()])))
            .collect(),
        ..View::default()
    }
}

/// A row as plain columns (CSV, Open as a table).
pub fn flat_row(v: &View) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("Title".into(), sv(v.title.clone()));
    if let Some(b) = v.by.as_ref().filter(|b| !b.is_empty()) {
        m.insert("From".into(), sv(b.clone()));
    }
    if let Some(d) = v.date.as_ref().filter(|d| !d.is_empty()) {
        m.insert("Date".into(), sv(d.clone()));
    }
    for (k, x) in v.stats.iter().chain(v.facts.iter()) {
        m.insert(k.clone(), sv(x.clone()));
    }
    if let Some(b) = v.brands.as_ref().filter(|b| !b.is_empty()) {
        m.insert("Brands named".into(), sv(b.join(", ")));
    }
    if let Some(t) = v.text.as_ref().filter(|t| !t.is_empty()) {
        m.insert("Text".into(), sv(js::slice(t, 2000)));
    }
    if let Some(u) = v.url.as_ref().filter(|u| !u.is_empty()) {
        m.insert("Link".into(), sv(u.clone()));
    }
    m
}
/// Readable rows → the plain columns that go with them.
pub fn plain(items: &[View]) -> (Vec<Map<String, Value>>, Vec<String>) {
    let rows: Vec<_> = items.iter().map(flat_row).collect();
    let mut cols: Vec<String> = vec![];
    for r in &rows {
        for k in r.keys() {
            if !cols.contains(k) {
                cols.push(k.clone());
            }
        }
    }
    (rows, cols)
}
