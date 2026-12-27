//! More-tools operations used by both source runs and cell workers (Node toolOperation).
//! Catalog validation/flattening mirrors toolkit; pure JS and thing helpers share their source.
#[path = "../../areas/src/toolkit/js.rs"]
pub mod js;
#[path = "../../areas/src/toolkit/things.rs"]
pub mod things;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;
type ToolError = crate::Error;
impl ToolError {
    fn bad(message: impl Into<String>) -> Self {
        crate::bad(message)
    }
}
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

pub static TOOLS: LazyLock<Vec<ToolDef>> = LazyLock::new(|| {
    let all: Vec<ToolDef> =
        serde_json::from_str(include_str!("../../areas/data/toolkit/catalog.json"))
            .expect("tool catalog");
    all.into_iter()
        .filter(|t| !things::TABLES.dropped.contains(&t.id))
        .collect()
});
pub fn job(id: &str) -> Option<&'static Value> {
    things::TABLES.jobs.get(id)
}
pub fn get(id: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.id == id)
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

/// A tool operation uses the catalog's raw rows, unlike the readable standalone run.
pub async fn run(
    providers: Option<&gtm_providers::Providers>,
    tool: &ToolDef,
    input: &Value,
    workspace: &str,
    cache_key: &str,
) -> crate::Result<crate::OpResult> {
    let live = providers.is_some_and(|p| p.data_connected_for(workspace));
    let (rows, cost) = if live {
        let req = match request(tool, input) {
            Ok(r) => r,
            Err(e) => return Ok(crate::OpResult::error(e.to_string())),
        };
        let mut opts = gtm_providers::CallOptions::new(
            workspace,
            js::slice(&format!("tool:{cache_key}"), 250),
        );
        opts.method = tool.method.parse().unwrap_or(reqwest::Method::GET);
        opts.max_cost_usd = Some(tool.max_usd);
        let body = if tool.method == "GET" {
            Value::Object(req.query.clone())
        } else {
            opts.query = req
                .query
                .iter()
                .map(|(k, v)| (k.clone(), js::string(v)))
                .collect();
            req.body
        };
        let r = providers
            .expect("live provider")
            .call(
                &tool.endpoint,
                &body,
                &opts,
                &mut gtm_providers::Attempts::default(),
                chrono::Utc::now().timestamp_millis(),
            )
            .await
            .map_err(|e| crate::bad(e.to_string()))?;
        if r.treg_error || r.pending || r.status >= 400 {
            let mut e = crate::OpResult::error("The source didn't answer");
            e.cost_usd = r.cost_usd;
            e.retryable = Some(r.status >= 500 || r.pending);
            return Ok(e);
        }
        (rows_of(tool, &r.body), r.cost_usd)
    } else if gtm_providers::app_live() {
        // A live app never fills a table with made-up rows.
        return Ok(crate::OpResult::error(gtm_providers::NEED_DATA_KEY));
    } else {
        // Node deliberately uses made-up rows here, rather than the standalone tool's readable example.
        (things::mock_rows(&tool.id, input), 0.)
    };
    if rows.is_empty() {
        return Ok(crate::OpResult::new("miss", None, cost, ""));
    }
    // deeperTool picks the first definition; user-posts first appears without spawn.
    let spawn = matches!(
        tool.id.as_str(),
        "linkedin-post-engagement" | "people-search"
    );
    let data = if spawn || js::truthy(&input["__list"]) {
        Some(json!(rows))
    } else {
        things::cell_of(&tool.id, input, &rows).or_else(|| live.then(|| json!({"display": format!("{} {}", rows.len(), things::noun(things::kind_of(&tool.id), rows.len())), "rows": rows})))
    };
    Ok(crate::OpResult::new(
        if data.is_some() { "hit" } else { "miss" },
        data,
        cost,
        "treg",
    ))
}
