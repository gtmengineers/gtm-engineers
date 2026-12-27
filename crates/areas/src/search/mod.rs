//! Search & AI answers (Node `pipeline/search/`): research, page checks, keyword research, the content audit, the
//! plan, Search Console and Bing reports, AI readiness, the weekly rank tracker and AI answers. Everything outside
//! the database goes through [`Search`]: the data gateway ([`gtm_providers::Providers`]), the company's AI
//! ([`gtm_ai::Client`]), its connected tools (Composio's proxy) and plain fetches of public files.
//! Customer-facing errors never name a supplier.

pub mod article;
pub mod ask;
pub(crate) mod ask_facts;
pub mod bing;
pub mod gsc;
pub mod gsc_report;
pub mod jobs;
pub mod keywords;
pub mod markdown;
pub mod meaning;
pub mod page_check;
pub mod page_header;
pub mod plan_import;
pub mod probe;
pub mod publish;
pub mod publish_detect;
pub mod quality;
pub mod readiness;
pub mod review_gate;
pub mod routes;
pub mod score;
pub mod white_paper;
pub mod write;

pub mod serp;
pub mod sitemap;
pub mod stage;
pub mod suggest;
pub mod text;
pub mod tracking;
pub mod weekly;
pub mod wordpress;

use gtm_engine::ledger::Credits;
use gtm_providers::{Attempt, CallOptions, Providers, Response};
use serde_json::Value;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// JavaScript numbers in JSON: whole numbers without `.0`, everywhere in a value (Node has one number type).
pub fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) => crate::toolkit::js::jnum(f),
            None => Value::Number(n),
        },
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, norm(v))).collect()),
        other => other,
    }
}
/// A struct as Node would write it.
pub fn to_json<T: serde::Serialize>(t: &T) -> Value {
    norm(serde_json::to_value(t).unwrap_or(Value::Null))
}
pub fn round6(n: f64) -> f64 {
    crate::toolkit::js::round(n * 1e6) / 1e6
}

/// Who a piece of work is for, and the paid calls it made (shown with the result and on the charge).
#[derive(Clone, Default)]
pub struct Ctx {
    pub company: String,
    pub user: String,
    pub attempts: Arc<Mutex<Vec<Attempt>>>,
}
impl Ctx {
    pub fn new(company: &str, user: &str) -> Self {
        Self {
            company: company.into(),
            user: user.into(),
            attempts: Arc::default(),
        }
    }
    pub fn taken(&self) -> Vec<Attempt> {
        self.attempts.lock().map(|a| a.clone()).unwrap_or_default()
    }
}

/// An error the screens can show as is (no supplier names), with what was already spent.
#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// Our data modules' own words (Node `SearchDataError`).
    Data { message: String, cost: f64 },
    /// A page read but not scored, with the reason (Node `NotScored`).
    NotScored { message: String, cost: f64 },
    /// Every keyword source refused (Node `KeywordDataBusy`).
    Busy(String),
    /// The company's own tool (Node `ToolError`).
    Tool(gsc::ToolError),
    /// The company's AI isn't set up (Node `WriterNotConnected`).
    WriterOff(String),
    /// Anything else (logged, shown generically).
    Other(String),
}
impl Fail {
    pub fn data(m: &str, cost: f64) -> Self {
        Fail::Data {
            message: m.into(),
            cost,
        }
    }
    pub fn message(&self) -> String {
        match self {
            Fail::Data { message, .. } | Fail::NotScored { message, .. } => message.clone(),
            Fail::Busy(m) | Fail::WriterOff(m) | Fail::Other(m) => m.clone(),
            Fail::Tool(t) => t.message.clone(),
        }
    }
}
impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        Fail::Other(format!("Database: {e}"))
    }
}
impl From<gtm_engine::Error> for Fail {
    fn from(e: gtm_engine::Error) -> Self {
        Fail::Other(e.to_string())
    }
}
impl From<gsc::ToolError> for Fail {
    fn from(e: gsc::ToolError) -> Self {
        Fail::Tool(e)
    }
}

/// The search area's doorways. Cheap to clone.
#[derive(Clone)]
pub struct Search {
    pub db: PgPool,
    /// The data gateway; `None` (or no token) = live search data isn't connected.
    pub data: Option<Providers>,
    /// The company's AI (the server's key); `None` = writing is off.
    pub ai: Option<Arc<gtm_ai::Client>>,
    /// Composio's address, for the company's own tools.
    pub composio_base: String,
    /// Bing Webmaster's JSON API address.
    pub bing_api: String,
    pub credits: Credits,
    /// Plain fetches of public files (sitemaps, robots.txt, pages for AI readiness).
    pub http: reqwest::Client,
    /// How long a job waits when every keyword source refused (Node `SEARCH_RETRY_MS`).
    pub retry_ms: i64,
    /// Rank and AI checks run at once per company (Node `WEEKLY_PARALLEL`).
    pub parallel: usize,
    /// Run queued work in this process (Node `QUEUE_MODE=inline`), else on the worker.
    pub inline: bool,
    /// Tests: read every site's public files from this origin instead of `https://<domain>`.
    pub test_origin: Option<String>,
}

/// The app reads these through `safeFetch` (security review): no proxy, redirects by hand, and a name
/// that resolves to this server or a private network is refused. Every hop also passes [`Search::public_ok`].
pub fn public_http() -> reqwest::Client {
    gtm_providers::safe_fetch::public_client(Duration::from_secs(10))
}

impl Search {
    /// May this address be fetched (http/https, ports 80/443, no login, no internal name or private address)? The
    /// resolver of [`public_http`] checks what a name resolves to. Tests reading from `test_origin` skip it.
    pub fn public_ok(&self, url: &str) -> bool {
        self.test_origin.is_some() || gtm_providers::safe_fetch::precheck(url, &[]).is_ok()
    }
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let data = if get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live()
        {
            None
        } else {
            Providers::new(
                gtm_providers::Mode::Live,
                get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                get("TREG_TOKEN"),
                Default::default(),
            )
            .ok()
        };
        let ai = gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok()))
            .ok()
            .map(Arc::new);
        let credits = get("CREDIT_USD")
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Self {
            db,
            data,
            ai,
            composio_base: gtm_connections::composio::Client::base_from_env(),
            bing_api: get("BING_WEBMASTER_API").unwrap_or_else(|| bing::API.into()),
            credits,
            http: public_http(),
            retry_ms: get("SEARCH_RETRY_MS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(3_600_000),
            parallel: get("WEEKLY_PARALLEL")
                .and_then(|v| v.parse().ok())
                .unwrap_or(4),
            inline: get("QUEUE_MODE").as_deref() == Some("inline"),
            test_origin: None,
        }
    }

    /// Live search data is connected for this company (Node `dataConnected()`, asked per company).
    pub fn data_connected(&self, company: &str) -> bool {
        self.data
            .as_ref()
            .is_some_and(|p| p.data_connected_for(company))
    }

    /// One paid call through the gateway, tagged with the company. Errors are for logs only.
    pub async fn call(
        &self,
        ctx: &Ctx,
        endpoint: &str,
        input: &Value,
        get: bool,
        key: &str,
        max_cost_usd: Option<f64>,
    ) -> Result<Response, String> {
        let p = self
            .data
            .as_ref()
            .filter(|p| p.data_connected_for_endpoint(&ctx.company, endpoint))
            .ok_or("Live data isn't connected yet.")?;
        let mut o = CallOptions::new(&ctx.company, key);
        if get {
            o.method = reqwest::Method::GET;
        }
        o.max_cost_usd = max_cost_usd;
        let mut a = gtm_providers::Attempts::default();
        let r = p
            .call(
                endpoint,
                input,
                &o,
                &mut a,
                chrono::Utc::now().timestamp_millis(),
            )
            .await;
        if let Ok(mut all) = ctx.attempts.lock() {
            all.extend(a.all());
        }
        r.map_err(|e| e.0)
    }

    /// One turn on the company's AI (Node `writeFor`). `WriterOff` when no AI is set up.
    pub async fn write(
        &self,
        prompt: &str,
        system: Option<&str>,
        timeout_ms: u64,
    ) -> Result<String, Fail> {
        let ai = self
            .ai
            .as_ref()
            .ok_or_else(|| Fail::WriterOff(writer_off()))?;
        if !ai.config.configured() {
            return Err(Fail::WriterOff(writer_off()));
        }
        let o = gtm_ai::ChatOptions {
            timeout_ms: Some(timeout_ms),
            ..Default::default()
        };
        ai.complete(prompt, system, false, &o).await.map_err(|e| {
            if e.not_connected {
                Fail::WriterOff(e.message)
            } else {
                Fail::Other(e.message)
            }
        })
    }

    /// The company's Search workspace document (`company_state`, key `search`).
    pub async fn doc(&self, company: &str) -> Result<Value, sqlx::Error> {
        Ok(sqlx::query_scalar::<_, Value>(
            "select doc from company_state where company_id = $1 and key = 'search'",
        )
        .bind(company)
        .fetch_optional(&self.db)
        .await?
        .unwrap_or(Value::Null))
    }
}
fn writer_off() -> String {
    "Writing is off: connect your AI in Settings › Your AI".into()
}

/// `String(v ?? "")` for a JSON field.
pub fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        other => crate::toolkit::js::string(other),
    }
}
/// `String(v ?? d)`.
pub fn s_or(v: &Value, d: &str) -> String {
    match v {
        Value::Null => d.into(),
        other => crate::toolkit::js::string(other),
    }
}
/// `typeof v === "string" ? v.trim().slice(0, max) : ""`.
pub fn str_max(v: &Value, max: usize) -> String {
    v.as_str()
        .map(|x| crate::toolkit::js::slice(crate::toolkit::js::trim(x), max))
        .unwrap_or_default()
}
/// Strings of a JSON array (`(x ?? []).map(String)`).
pub fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(crate::toolkit::js::string).collect())
        .unwrap_or_default()
}
/// The domain from a typed address: lower case, no scheme, no www., no path.
pub fn clean_domain(d: &str) -> String {
    let d = d.to_lowercase();
    let d = d
        .strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(&d);
    let d = d.strip_prefix("www.").unwrap_or(d);
    d.split('/').next().unwrap_or("").to_owned()
}
/// `/^[a-z0-9.-]+\.[a-z]{2,}$/`.
pub fn domain_ok(d: &str) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[a-z0-9.-]+\.[a-z]{2,}$").expect("re"));
    RE.is_match(d)
}

/// A JavaScript regex source as a Rust one with the same meaning: `\b`/`\w`/`\d` ASCII, `\s` JavaScript's spaces.
pub fn jre_src(src: &str) -> String {
    let mut out = String::new();
    let mut it = src.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('b') => out.push_str("(?-u:\\b)"),
            Some('B') => out.push_str("(?-u:\\B)"),
            Some('w') => out.push_str("[0-9A-Za-z_]"),
            Some('W') => out.push_str("[^0-9A-Za-z_]"),
            Some('d') => out.push_str("[0-9]"),
            Some('D') => out.push_str("[^0-9]"),
            Some('s') => out.push_str(&format!("[{}]", crate::toolkit::js::WS)),
            Some('S') => out.push_str(&format!("[^{}]", crate::toolkit::js::WS)),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}
/// Compile a JavaScript regex (flags: `i`, `m`, `s`).
pub fn jre(src: &str, flags: &str) -> regex::Regex {
    let f: String = flags.chars().filter(|c| "ims".contains(*c)).collect();
    let pre = if f.is_empty() {
        String::new()
    } else {
        format!("(?{f})")
    };
    regex::Regex::new(&format!("{pre}{}", jre_src(src)))
        .unwrap_or_else(|e| panic!("bad regex {src}: {e}"))
}
#[cfg(test)]
mod jre_tests {
    #[test]
    fn ascii_boundaries() {
        let r = super::jre(r"\bmanaged\b", "i");
        assert!(r.is_match("Managed SOC"));
        assert!(r.is_match("émanaged")); // JS: é is not a word character
        assert!(super::jre(r"^\s+$", "").is_match("\u{a0} "));
    }
}
