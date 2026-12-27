//! Tools by job (Node `pipeline/tools/catalog.ts`): about 100 data tools, each named by what it does and kept in the
//! agent where that work happens. The AI finds them with `tools_find` and runs them with `tool_run`. `catalog.json`
//! holds each tool's endpoint, inputs and price; the endpoint never leaves the server and no supplier is named on
//! screen. A run holds the usual cost, settles at the real cost, refunds on a miss or error; without live data it
//! shows sample rows, marked as samples, and costs nothing.
pub mod js;
pub mod providers;
mod runs;
pub mod shapes;
pub mod things;
pub mod to_table;

pub use providers::{Choice, Pref, Route, choices_now, cost_for, job_of, route_for};
pub use runs::{RunOpts, RunResult, list_for, recent_runs, run_charged, sample_run, saved_run};
pub use shapes::View;
pub use things::{cell_of, fold_engagers, kind_of, mock_rows};

use gtm_engine::ledger::Credits;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{fmt, sync::LazyLock};

/// A refused or failed run, with the HTTP status Node used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolError {
    pub status: u16,
    pub message: String,
}
impl ToolError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
    fn bad(message: impl Into<String>) -> Self {
        Self::new(400, message)
    }
}
impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message.fmt(f)
    }
}
impl std::error::Error for ToolError {}

#[derive(Clone, Debug, Deserialize)]
pub struct Field {
    pub key: String,
    #[serde(rename = "where")]
    pub place: String,
    /// "string" | "integer" | "number" | "array" | "boolean" | "enum", or a list of them.
    #[serde(rename = "type")]
    pub kind: Value,
    pub required: bool,
    pub label: String,
    pub placeholder: Option<String>,
    pub options: Option<Vec<String>>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub default: Value,
}
impl Field {
    fn is(&self, kind: &str) -> bool {
        self.kind.as_str() == Some(kind)
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDef {
    pub id: String,
    pub agent: String,
    pub name: String,
    pub about: String,
    pub endpoint: String,
    pub method: String,
    pub fields: Vec<Field>,
    /// Fixed inputs: key → { where, value }, in order.
    pub consts: Map<String, Value>,
    pub any_of: Option<Vec<Vec<String>>>,
    pub est_usd: f64,
    pub max_usd: f64,
    pub per_row: bool,
    pub rows_key: Option<String>,
    pub routed: bool,
    pub free: bool,
}

/// Tools in the catalog, less the ones dropped as having no B2B job.
pub static TOOLS: LazyLock<Vec<ToolDef>> = LazyLock::new(|| {
    let all: Vec<ToolDef> = serde_json::from_str(include_str!("../../data/toolkit/catalog.json"))
        .expect("checked-in tool catalog");
    all.into_iter()
        .filter(|t| !things::TABLES.dropped.contains(&t.id))
        .collect()
});
pub const AGENTS: [(&str, &str); 5] = [
    ("outbound", "Outbound"),
    ("search", "Search & AI"),
    ("creatives", "Creatives"),
    ("social", "LinkedIn"),
    ("pr", "PR & Media"),
];
pub const TOOLS_HREF: [(&str, &str); 5] = [
    ("outbound", "/outbound/tools"),
    ("search", "/tools/more"),
    ("creatives", "/creatives/tools"),
    ("social", "/social/tools"),
    ("pr", "/pr/tools"),
];
fn agent_name(a: &str) -> &'static str {
    AGENTS
        .iter()
        .find(|(k, _)| *k == a)
        .map_or("undefined", |(_, n)| n)
}

/// What a tool is for in its agent (jobs.ts), or Null.
pub fn job(id: &str) -> Value {
    things::TABLES.jobs.get(id).cloned().unwrap_or(Value::Null)
}
fn later(id: &str) -> bool {
    things::TABLES
        .jobs
        .get(id)
        .and_then(|j| j.get("later"))
        .is_some_and(js::truthy)
}

/// The group a tool sits in on its agent's Tools page (the rail).
pub fn group_of(t: &ToolDef) -> &'static str {
    type Groups = Vec<(&'static str, Vec<(&'static str, Regex)>)>;
    static GROUPS: LazyLock<Groups> = LazyLock::new(|| {
        let g = |list: &[(&'static str, &str)]| {
            list.iter()
                .map(|(n, p)| (*n, Regex::new(p).expect("re")))
                .collect::<Vec<_>>()
        };
        vec![
            (
                "outbound",
                g(&[
                    ("Emails and phones", "email|phone"),
                    ("People", "^people-|^linkedin-"),
                    ("Hiring", "jobs|hiring|salary"),
                    ("Local businesses", "businesses|maps"),
                    ("Companies", "."),
                ]),
            ),
            (
                "search",
                g(&[
                    ("AI answers", "^ai-search|ai-overview|ai-mode"),
                    ("Keywords", "keywords|autocomplete|suggestions"),
                    ("Backlinks", "backlinks|linking|anchors|url-metrics"),
                    ("Google results", "^google-serp"),
                    ("Sites", "."),
                ]),
            ),
            (
                "creatives",
                g(&[
                    ("Ad libraries", "ads|ad-detail|ad-history"),
                    ("Short videos", "tiktok|instagram|youtube"),
                    ("UGC and creators", "ugc|creators"),
                    ("Brand", "."),
                ]),
            ),
            (
                "social",
                g(&[
                    ("LinkedIn", "^linkedin"),
                    ("X", "^x-"),
                    ("Reddit", "^reddit"),
                    ("Communities", "."),
                ]),
            ),
            (
                "pr",
                g(&[
                    ("News", "news"),
                    ("Podcasts", "podcast|spotify"),
                    ("Reviews", "reviews"),
                    ("Research", "."),
                ]),
            ),
        ]
    });
    if later(&t.id) {
        return "Less used";
    }
    GROUPS
        .iter()
        .find(|(a, _)| *a == t.agent)
        .and_then(|(_, gs)| gs.iter().find(|(_, re)| re.is_match(&t.id)))
        .map_or("Less used", |(n, _)| n)
}
/// The platform logo a tool shows (None = a glyph).
pub fn logo_of(id: &str) -> Option<&'static str> {
    static LOGO: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            ("chatgpt", "ChatGPT"),
            ("perplexity", "Perplexity"),
            ("gemini", "Gemini"),
            ("^linkedin|linkedin-find", "LinkedIn"),
            ("^meta-ads", "Meta Ads"),
            ("^google-ads|ad-history", "Google Ads"),
            ("^google|^ai-search|youtube-search-suggestions", "Google"),
            ("^tiktok", "TikTok"),
            ("^instagram", "Instagram"),
            ("^x-", "X"),
            ("^substack", "Substack"),
        ]
        .iter()
        .map(|(p, n)| (Regex::new(p).expect("re"), *n))
        .collect()
    });
    LOGO.iter().find(|(re, _)| re.is_match(id)).map(|(_, n)| *n)
}

/// What a customer sees: no endpoint, the usual cost, and the providers to pick from when there's a choice.
pub fn public_tool(t: &ToolDef, credits: Credits, pref: Option<&Pref>) -> Value {
    let choices = choices_now(&t.endpoint);
    let kind = kind_of(&t.id);
    let usd = if t.free { 0. } else { t.est_usd.max(0.001) };
    let fix = |key: &str| -> Option<&'static str> {
        (t.id == "ugc-clips-search" && key == "location").then_some("Setting")
    };
    let fields: Vec<Value> = t
        .fields
        .iter()
        .map(|f| {
            if f.key == "country" {
                json!({ "key": f.key, "type": "country", "required": f.required, "label": f.label, "placeholder": null, "options": null,
                    "choices": things::TABLES.countries, "min": f.min.map(js::jnum), "max": f.max.map(js::jnum) })
            } else {
                let placeholder = if f.key == "location" && fix(&f.key).is_none() { Some(f.placeholder.clone().unwrap_or_else(|| "Austin, TX".into())) } else { f.placeholder.clone() };
                json!({ "key": f.key, "type": f.kind, "required": f.required, "label": fix(&f.key).map_or_else(|| f.label.clone(), str::to_owned), "placeholder": placeholder,
                    "options": f.options, "min": f.min.map(js::jnum), "max": f.max.map(js::jnum) })
            }
        })
        .collect();
    let one_of = t
        .any_of
        .as_ref()
        .filter(|_| !t.fields.iter().any(|f| f.required))
        .map(|groups| {
            t.fields
                .iter()
                .filter(|f| groups.iter().any(|g| g.contains(&f.key)))
                .map(|f| f.key.clone())
                .collect::<Vec<_>>()
        });
    json!({
        "providerJob": if choices.is_empty() { None } else { job_of(&t.endpoint) },
        "providers": choices, "pref": pref.map(providers::pref_json), "id": t.id, "agent": t.agent, "name": t.name, "about": t.about,
        "group": group_of(t), "logo": logo_of(&t.id), "kind": kind, "home": things::home_of(kind), "job": job(&t.id),
        "credits": js::jnum(if t.free { 0. } else { credits.credits_for_usd(usd) }), "usd": js::jnum(usd), "perRow": t.per_row,
        "fields": fields, "oneOf": one_of,
    })
}

/// Tools whose name, purpose or agent has every word of the query, in an agent or across all.
pub fn find(agent: Option<&str>, query: Option<&str>) -> Vec<&'static ToolDef> {
    let words: Vec<String> = query
        .unwrap_or("")
        .to_lowercase()
        .split(js::is_ws)
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    TOOLS
        .iter()
        .filter(|t| agent.is_none_or(|a| a.is_empty() || t.agent == a))
        .filter(|t| {
            let hay = format!("{} {} {}", t.name, t.about, agent_name(&t.agent)).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}
pub fn get(id: &str) -> Result<&'static ToolDef, ToolError> {
    TOOLS
        .iter()
        .find(|t| t.id == id)
        .ok_or_else(|| ToolError::new(404, "No such tool"))
}

/// A run's inputs, checked and put where the endpoint takes them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Request {
    /// The JSON body (a one-task list for DataForSEO's POST tools).
    pub body: Value,
    /// Query or path inputs, as text, in order.
    pub query: Map<String, Value>,
}

/// A code or a typed name ("USA", "United States", "us") as the two-letter code.
pub fn country_code(v: &Value) -> Option<&'static str> {
    let t = if v.is_null() {
        String::new()
    } else {
        js::trim(&js::string(v)).to_lowercase()
    };
    if t.is_empty() {
        return None;
    }
    if [
        "usa",
        "u.s.",
        "u.s.a.",
        "america",
        "united states of america",
    ]
    .contains(&t.as_str())
    {
        return Some("us");
    }
    if ["uk", "great britain", "england", "britain"].contains(&t.as_str()) {
        return Some("gb");
    }
    things::TABLES
        .countries
        .iter()
        .find(|(c, n)| *c == t || n.to_lowercase() == t)
        .map(|(c, _)| c.as_str())
}
pub fn country_name(code: &str) -> String {
    things::TABLES
        .countries
        .iter()
        .find(|(c, _)| *c == code.to_lowercase())
        .map_or_else(|| code.to_uppercase(), |(_, n)| n.clone())
}

/// Check the inputs and put each where the endpoint takes it.
pub fn request(t: &ToolDef, input: &Value) -> Result<Request, ToolError> {
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\n,]").expect("re"));
    static WS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(&format!("[{}]+", js::WS)).expect("re"));
    let mut body = Map::new();
    let mut query = Map::new();
    let put = |body: &mut Map<String, Value>,
               query: &mut Map<String, Value>,
               place: &str,
               k: &str,
               v: Value| {
        if place == "body" {
            body.insert(k.into(), v);
        } else {
            let text = match &v {
                Value::Array(a) => a
                    .iter()
                    .map(|x| {
                        if x.is_null() {
                            String::new()
                        } else {
                            js::string(x)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(","),
                _ => js::string(&v),
            };
            query.insert(k.into(), Value::String(text));
        }
    };
    let mut given = 0;
    for f in &t.fields {
        let mut v = input.get(&f.key).cloned().unwrap_or(Value::Null);
        if let Value::String(s) = &v {
            v = Value::String(js::trim(s).to_string());
        }
        if v.is_null() || v.as_str() == Some("") {
            if !f.default.is_null() {
                v = f.default.clone();
            } else if f.required {
                return Err(ToolError::bad(format!("Fill in {}", f.label)));
            } else {
                continue;
            }
        }
        let v = if f.is("integer") || f.is("number") {
            let n = js::to_number(&v);
            if !n.is_finite() {
                return Err(ToolError::bad(format!("{} must be a number", f.label)));
            }
            let mut x = f.min.unwrap_or(f64::NEG_INFINITY).max(
                f.max
                    .unwrap_or(f64::INFINITY)
                    .min(if f.is("integer") { js::round(n) } else { n }),
            );
            if f.key == "limit" {
                x = x.min(100.);
            }
            js::jnum(x)
        } else if f.is("array") {
            let items: Vec<String> = match &v {
                Value::Array(a) => a.iter().map(js::string).collect(),
                _ => SPLIT.split(&js::string(&v)).map(str::to_owned).collect(),
            };
            Value::Array(
                items
                    .iter()
                    .map(|x| js::trim(x).to_string())
                    .filter(|x| !x.is_empty())
                    .take(100)
                    .map(Value::String)
                    .collect(),
            )
        } else if f.is("boolean") {
            Value::Bool(v == Value::Bool(true) || v.as_str() == Some("true"))
        } else if f.key == "country" {
            let c = country_code(&v)
                .ok_or_else(|| ToolError::bad(format!("Pick {} from the list", f.label)))?;
            Value::String(if t.id == "x-trending-topics" {
                WS.replace_all(&country_name(c), "").into_owned()
            } else {
                c.to_uppercase()
            })
        } else if f.is("enum")
            && f.options
                .as_ref()
                .is_some_and(|o| !o.contains(&js::string(&v)))
        {
            return Err(ToolError::bad(format!("Pick {} from the list", f.label)));
        } else {
            Value::String(js::slice(&js::string(&v), 2000))
        };
        put(&mut body, &mut query, &f.place, &f.key, v);
        given += 1;
    }
    if t.any_of.is_some()
        && !t.fields.iter().any(|f| f.required)
        && !t.fields.is_empty()
        && given == 0
    {
        return Err(ToolError::bad(format!(
            "Fill in one of: {}",
            t.fields
                .iter()
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    for (k, c) in &t.consts {
        put(
            &mut body,
            &mut query,
            c.get("where").and_then(Value::as_str).unwrap_or(""),
            k,
            c.get("value").cloned().unwrap_or(Value::Null),
        );
    }
    // The email list only takes 10, 20 or 50; post comments want the post's id, people paste its link.
    if t.id == "companies-emails-list"
        && let Some(l) = query
            .get("limit")
            .and_then(Value::as_str)
            .filter(|l| !l.is_empty())
    {
        let n = js::to_number(&Value::String(l.into()));
        let pick = [10, 20, 50]
            .into_iter()
            .find(|x| f64::from(*x) >= n)
            .unwrap_or(50);
        query.insert("limit".into(), Value::String(pick.to_string()));
    }
    if let Some(urn) = body
        .get("post_urn")
        .and_then(Value::as_str)
        .filter(|u| !u.starts_with("urn:li:"))
    {
        static ACTIVITY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new("activity[-:]([0-9]{10,})").expect("re"));
        static LONG: LazyLock<Regex> = LazyLock::new(|| Regex::new("([0-9]{15,})").expect("re"));
        let id = ACTIVITY
            .captures(urn)
            .or_else(|| LONG.captures(urn))
            .map(|c| c[1].to_string());
        let id = id.ok_or_else(|| {
            ToolError::bad("Paste the post's link (it has activity- and a long number in it)")
        })?;
        body.insert(
            "post_urn".into(),
            Value::String(format!("urn:li:activity:{id}")),
        );
    }
    let shaped = shape(&t.id, body);
    let body = if t.endpoint.starts_with("dataforseo.") && t.method == "POST" {
        json!([shaped])
    } else {
        Value::Object(shaped)
    };
    Ok(Request { body, query })
}

/// Inputs people type that the source takes in another shape.
fn shape(id: &str, mut b: Map<String, Value>) -> Map<String, Value> {
    static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://(www\.)?").expect("re"));
    let with_defaults = |defaults: Value, b: Map<String, Value>| {
        let mut out = match defaults {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        out.extend(b);
        out
    };
    let topic_target = |b: &mut Map<String, Value>| {
        let topic = b.shift_remove("topic");
        let mut target = Map::new();
        if let Some(t) = topic {
            target.insert("keyword".into(), t);
        }
        target.insert("search_scope".into(), json!(["answer"]));
        json!([target])
    };
    match id {
        "ai-search-mentions-summary" => {
            let d = b
                .shift_remove("brand_domain")
                .filter(|v| !v.is_null())
                .map(|v| js::string(&v))
                .unwrap_or_default();
            b.insert("target".into(), json!([{ "domain": WWW.replace(&d, "") }]));
            b
        }
        "ai-search-mentions-top-brands" => {
            let target = topic_target(&mut b);
            b.insert("target".into(), target);
            b
        }
        "ai-search-mentions-top-pages" => {
            let target = topic_target(&mut b);
            b.insert("target".into(), target);
            b.insert("links_scope".into(), json!("sources"));
            b
        }
        "ai-search-perplexity-answer" => with_defaults(
            json!({ "model_name": "sonar", "web_search_country_iso_code": "US" }),
            b,
        ),
        "ai-search-gemini-answer" => with_defaults(
            json!({ "model_name": "gemini-2.5-flash", "web_search": true }),
            b,
        ),
        "ai-search-keywords-volume" => {
            with_defaults(json!({ "location_code": 2840, "language_code": "en" }), b)
        }
        "web-backlinks-intersect" => {
            let competitors = b.shift_remove("competitors").unwrap_or(Value::Null);
            let yours = b.shift_remove("yours").unwrap_or(Value::Null);
            let list = match competitors {
                Value::Array(a) => a,
                v => vec![v],
            };
            let targets: Vec<Value> = list
                .into_iter()
                .filter(js::truthy)
                .take(5)
                .map(|x| json!({ "target": x, "scope": "root_domain" }))
                .collect();
            b.insert("positive_targets".into(), Value::Array(targets));
            if js::truthy(&yours) {
                b.insert(
                    "negative_targets".into(),
                    json!([{ "target": yours, "scope": "root_domain" }]),
                );
            }
            b
        }
        _ => b,
    }
}

/// The input as one stable string: same keys, trimmed, lower case, sorted, empties dropped.
pub fn input_key(input: &Value) -> String {
    let mut pairs: Vec<(String, String)> = input
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(_, v)| !v.is_null() && !js::trim(&js::string(v)).is_empty())
                .map(|(k, v)| (k.clone(), js::trim(&js::string(v)).to_lowercase()))
                .collect()
        })
        .unwrap_or_default();
    pairs.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    serde_json::to_string(&pairs).unwrap_or_default()
}

/// The answer's payload: `output` when the data service wrapped it.
pub(crate) fn payload_of(raw: &Value) -> &Value {
    match raw {
        Value::Object(m) if m.contains_key("output") && m.contains_key("_treg") => &m["output"],
        _ => raw,
    }
}
/// The rows in an answer: the named list for routed jobs, else the biggest list of objects within three levels.
pub fn rows_of(t: &ToolDef, raw: &Value) -> Vec<Map<String, Value>> {
    fn walk<'a>(x: &'a Value, depth: usize, best: &mut Option<&'a Vec<Value>>) {
        if depth > 3 {
            return;
        }
        match x {
            Value::Array(a) => {
                if a.first()
                    .is_some_and(|f| matches!(f, Value::Object(_) | Value::Array(_) | Value::Null))
                    && best.is_none_or(|b| a.len() > b.len())
                {
                    *best = Some(a);
                }
                for y in a.iter().take(3) {
                    walk(y, depth + 1, best);
                }
            }
            Value::Object(m) => {
                for v in m.values() {
                    walk(v, depth + 1, best);
                }
            }
            _ => {}
        }
    }
    let payload = payload_of(raw);
    let mut best = t
        .rows_key
        .as_ref()
        .and_then(|k| payload.get(k))
        .and_then(Value::as_array);
    if best.is_none() {
        walk(payload, 0, &mut best);
    }
    match best {
        Some(b) => b.iter().take(200).map(flat).collect(),
        None => match payload {
            Value::Null => vec![],
            Value::Object(_) | Value::Array(_) => vec![flat(payload)],
            v => {
                let mut m = Map::new();
                m.insert("result".into(), Value::String(js::string(v)));
                vec![m]
            }
        },
    }
}
fn flat(o: &Value) -> Map<String, Value> {
    static SKIP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?i)^_|token|cursor|thumbnail_base64").expect("re"));
    fn go(x: &Value, pre: &str, depth: usize, out: &mut Map<String, Value>) {
        let entries: Vec<(String, &Value)> = match x {
            Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v)).collect(),
            Value::Array(a) => a
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v))
                .collect(),
            _ => vec![],
        };
        for (k, v) in entries {
            let key = if pre.is_empty() {
                k.clone()
            } else {
                format!("{pre}.{k}")
            };
            if SKIP.is_match(&k) {
                continue;
            }
            match v {
                Value::Object(_) if depth < 1 => go(v, &key, depth + 1, out),
                Value::Array(a) => {
                    let text = if a
                        .iter()
                        .all(|y| !matches!(y, Value::Object(_) | Value::Array(_) | Value::Null))
                    {
                        a.iter()
                            .take(10)
                            .map(js::string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    } else {
                        format!("{} items", a.len())
                    };
                    out.insert(key, Value::String(text));
                }
                Value::String(s) => {
                    out.insert(key, Value::String(js::slice(s, 500)));
                }
                Value::Number(_) | Value::Bool(_) => {
                    out.insert(key, v.clone());
                }
                _ => {}
            }
        }
    }
    let mut out = Map::new();
    match o {
        Value::Object(_) | Value::Array(_) => go(o, "", 0, &mut out),
        v => {
            out.insert("value".into(), v.clone());
        }
    }
    out
}
/// Up to 12 columns: the ones most rows fill, names and links first.
pub fn columns_of(rows: &[Map<String, Value>]) -> Vec<String> {
    static FIRST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new("(?i)^(name|title|full_name|company|domain|keyword|url|link|email|headline)$")
            .expect("re")
    });
    let mut count: Vec<(String, usize)> = vec![];
    for r in rows {
        for (k, v) in r {
            if v.as_str() == Some("") || v.is_null() {
                continue;
            }
            match count.iter_mut().find(|(x, _)| x == k) {
                Some((_, n)) => *n += 1,
                None => count.push((k.clone(), 1)),
            }
        }
    }
    count.sort_by(|a, b| {
        FIRST
            .is_match(&b.0)
            .cmp(&FIRST.is_match(&a.0))
            .then(b.1.cmp(&a.1))
    });
    count.into_iter().take(12).map(|(k, _)| k).collect()
}
