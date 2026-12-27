//! What competitor work needs from outside, in one place so tests swap it for a fake and never call anything:
//! plain fetches of public pages (robots.txt honoured, Node `lib/bot-ua.ts` + `lib/readiness.ts`), paid data through
//! the data gateway (Node `tregCall`), the company's AI (writing and looking at pictures). Plus the shared context
//! [`Comp`] (database, credits, file storage) and the ledger shorthands every competitor job uses.

use gtm_engine::ledger::{self, Credits, Reserve};
use serde_json::Value;
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// The browser the app says it is when reading a competitor's site (Node `competitors/watch.ts`, `structure.ts`,
/// `people.ts`, `ads.ts`).
pub const CHROME_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
pub const BOT_TOKEN: &str = "GTMEngineersBot";

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// One plain fetch: the final address after redirects, its status, type and bytes.
#[derive(Debug, Clone, Default)]
pub struct Fetched {
    pub status: u16,
    pub body: Vec<u8>,
    pub content_type: String,
    pub url: String,
}
impl Fetched {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// One paid data call (Node `tregCall(endpoint, body, opts)`).
#[derive(Debug, Clone)]
pub struct DataCall {
    pub endpoint: String,
    pub body: Value,
    pub company: String,
    pub key: String,
    pub max_usd: f64,
    pub get: bool,
    pub query: BTreeMap<String, String>,
    pub timeout_ms: u64,
}
impl DataCall {
    pub fn post(
        endpoint: &str,
        body: Value,
        company: &str,
        key: impl Into<String>,
        max_usd: f64,
    ) -> Self {
        Self {
            endpoint: endpoint.into(),
            body,
            company: company.into(),
            key: key.into(),
            max_usd,
            get: false,
            query: BTreeMap::new(),
            timeout_ms: 60_000,
        }
    }
    pub fn get(
        endpoint: &str,
        query: BTreeMap<String, String>,
        company: &str,
        key: impl Into<String>,
        max_usd: f64,
    ) -> Self {
        Self {
            get: true,
            query,
            ..Self::post(
                endpoint,
                Value::Object(Default::default()),
                company,
                key,
                max_usd,
            )
        }
    }
    pub fn timeout(mut self, ms: u64) -> Self {
        self.timeout_ms = ms;
        self
    }
}

/// The paid data answer, as Node's `TregResponse` (status, body, cost, call id, error flags).
pub type DataResponse = gtm_providers::Response;

/// Everything outside the database. `Live` is the real one; tests pass a fake.
pub trait Net: Send + Sync {
    /// A GET following redirects (no robots check here: see [`get_public`]). None when it couldn't connect.
    fn fetch<'a>(
        &'a self,
        url: &'a str,
        accept: &'a str,
        timeout_ms: u64,
    ) -> BoxFut<'a, Option<Fetched>>;
    /// Node `dataConnected()`, asked about the company being served: its own data key or the server's is set.
    fn data_connected(&self, company: &str) -> bool;
    /// One paid data call. Err when it couldn't be made at all (Node: the call threw).
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>>;
    /// The company's AI writes (Node `writeFor`). `not_connected` errors mean "waiting for the AI".
    fn write<'a>(
        &'a self,
        user: &'a str,
        company: &'a str,
        prompt: &'a str,
        system: Option<&'a str>,
        timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>>;
    /// The company's AI looks at pictures (Node `eyesFor(...).see`): the text and who looked ("your-ai" | "backup").
    fn see<'a>(
        &'a self,
        user: &'a str,
        company: &'a str,
        prompt: &'a str,
        images: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>>;
}

// ---- robots.txt ----------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RobotsGroup {
    pub agents: Vec<String>,
    pub rules: Vec<(bool, String)>,
}

/// Node `parseRobots`.
pub fn parse_robots(text: &str) -> Vec<RobotsGroup> {
    static LINE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^([A-Za-z-]+)\s*:\s*(.*)$").expect("regex"));
    let mut groups: Vec<RobotsGroup> = vec![];
    let mut last_was_agent = false;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some(m) = LINE.captures(line) else {
            continue;
        };
        let key = m[1].to_lowercase();
        let val = m[2].trim().to_owned();
        if key == "user-agent" {
            if groups.is_empty() || !last_was_agent {
                groups.push(RobotsGroup::default());
            }
            groups
                .last_mut()
                .expect("a group")
                .agents
                .push(val.to_lowercase());
            last_was_agent = true;
            continue;
        }
        last_was_agent = false;
        let Some(cur) = groups.last_mut() else {
            continue;
        };
        if key == "allow" || key == "disallow" {
            if key == "disallow" && val.is_empty() {
                continue;
            }
            cur.rules.push((key == "allow", val));
        }
    }
    groups
}

fn rule_matches(pattern: &str, path: &str) -> bool {
    let end = pattern.ends_with('$');
    let body = if end {
        &pattern[..pattern.len() - 1]
    } else {
        pattern
    };
    let re = format!(
        "^{}{}",
        body.split('*')
            .map(regex::escape)
            .collect::<Vec<_>>()
            .join(".*"),
        if end { "$" } else { "" }
    );
    regex::Regex::new(&re).is_ok_and(|r| r.is_match(path))
}

/// Node `allowed`: the most specific group (exact token, else `*`), then the longest matching rule; Allow wins a tie.
pub fn robots_allowed(groups: &[RobotsGroup], bot: &str, path: &str) -> bool {
    let b = bot.to_lowercase();
    let mut mine: Vec<&RobotsGroup> = groups.iter().filter(|g| g.agents.contains(&b)).collect();
    if mine.is_empty() {
        mine = groups
            .iter()
            .filter(|g| g.agents.iter().any(|a| a == "*"))
            .collect();
    }
    let mut best: Option<&(bool, String)> = None;
    for r in mine.iter().flat_map(|g| g.rules.iter()) {
        if !rule_matches(&r.1, path) {
            continue;
        }
        let len = r.1.replace('*', "").chars().count() as i64;
        let bl = best.map_or(-1, |b| b.1.replace('*', "").chars().count() as i64);
        if len > bl || (len == bl && r.0 && !best.is_some_and(|b| b.0)) {
            best = Some(r);
        }
    }
    best.is_none_or(|b| b.0)
}

type RobotsCache = Mutex<HashMap<String, (Instant, Option<Vec<RobotsGroup>>)>>;
static ROBOTS: LazyLock<RobotsCache> = LazyLock::new(|| Mutex::new(HashMap::new()));
const ROBOTS_TTL: Duration = Duration::from_secs(6 * 3600);

/// Node `robotsAllows`: may our bot fetch this address? robots.txt read once per origin (cached 6 hours); a missing
/// or unreadable one allows everything.
pub async fn robots_allows(net: &dyn Net, url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let origin = u.origin().ascii_serialization();
    let hit = ROBOTS
        .lock()
        .expect("lock")
        .get(&origin)
        .filter(|(at, _)| at.elapsed() < ROBOTS_TTL)
        .map(|(_, g)| g.clone());
    let groups = match hit {
        Some(g) => g,
        None => {
            let r = net
                .fetch(&format!("{origin}/robots.txt"), "text/plain", 8_000)
                .await;
            let g = r.filter(Fetched::ok).map(|r| {
                let t = r.text();
                parse_robots(&t.chars().take(500_000).collect::<String>())
            });
            ROBOTS
                .lock()
                .expect("lock")
                .insert(origin, (Instant::now(), g.clone()));
            g
        }
    };
    let path = format!(
        "{}{}",
        u.path(),
        u.query().map(|q| format!("?{q}")).unwrap_or_default()
    );
    groups.is_none_or(|g| robots_allowed(&g, BOT_TOKEN, &path))
}

/// A public page another site owns: robots.txt checked first (not for robots.txt itself), a 2xx answer only, at most
/// `max` bytes (bigger → None, as Node's size checks).
pub async fn get_public(
    net: &dyn Net,
    url: &str,
    accept: &str,
    max: usize,
    timeout_ms: u64,
) -> Option<Fetched> {
    let is_robots = url::Url::parse(url).is_ok_and(|u| u.path().ends_with("/robots.txt"));
    if !is_robots && !robots_allows(net, url).await {
        return None;
    }
    let r = net.fetch(url, accept, timeout_ms).await?;
    (r.ok() && r.body.len() <= max).then_some(r)
}

/// Text of a public page, cut at `cut` characters (Node `(await r.text()).slice(0, cut)`).
pub async fn get_text(
    net: &dyn Net,
    url: &str,
    accept: &str,
    cut: usize,
    timeout_ms: u64,
) -> Option<String> {
    let r = get_public(net, url, accept, usize::MAX, timeout_ms).await?;
    let t = r.text();
    Some(if t.chars().count() > cut {
        t.chars().take(cut).collect()
    } else {
        t
    })
}

/// Node `hostOf` (search/tracking.ts): the host of an address or bare domain, lower case, without `www.`; "" when not
/// an address.
pub fn host_of(u: &str) -> String {
    let s = if u.starts_with("http://") || u.starts_with("https://") {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    match url::Url::parse(&s) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("").to_lowercase();
            h.strip_prefix("www.").map(str::to_owned).unwrap_or(h)
        }
        Err(_) => String::new(),
    }
}

// ---- the real one --------------------------------------------------------------------------------------------------

pub struct Live {
    http: reqwest::Client,
    providers: Option<gtm_providers::Providers>,
    ai: Option<gtm_ai::Client>,
    writer_mock: bool,
}
impl Live {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let providers =
            if get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live() {
                None
            } else {
                gtm_providers::Providers::new(
                    gtm_providers::Mode::Live,
                    get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                    get("TREG_TOKEN"),
                    Default::default(),
                )
                .ok()
            };
        // A live app (the Mac app: its AI bridge is the writer) never writes with the stand-in.
        let writer_mock = matches!(get("WRITER").as_deref(), None | Some("mock" | "demo"))
            && !gtm_providers::app_live();
        let ai =
            gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok())).ok();
        Self {
            http: gtm_providers::http_builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(gtm_providers::safe_fetch::public_resolver())
                .user_agent(CHROME_UA)
                .build()
                .unwrap_or_default(),
            providers,
            ai,
            writer_mock,
        }
    }
}
impl Net for Live {
    fn fetch<'a>(
        &'a self,
        url: &'a str,
        accept: &'a str,
        timeout_ms: u64,
    ) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async move {
            // The app fetches these through safeFetch (security sweep): links come from outside data
            // (ad pictures, competitor pages), so every hop is checked and private addresses are refused.
            let mut at = url.to_owned();
            let mut hops = 0;
            let r = loop {
                gtm_providers::safe_fetch::precheck(&at, &[]).ok()?;
                let r = self
                    .http
                    .get(&at)
                    .header("accept", accept)
                    .timeout(Duration::from_millis(timeout_ms))
                    .send()
                    .await
                    .ok()?;
                let loc = r
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                match loc {
                    Some(loc) if r.status().is_redirection() && hops < 10 => {
                        at = r.url().join(&loc).ok()?.to_string();
                        hops += 1;
                    }
                    _ => break r,
                }
            };
            let status = r.status().as_u16();
            let content_type = r
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_owned();
            let final_url = r.url().to_string();
            let body = r.bytes().await.ok()?.to_vec();
            Some(Fetched {
                status,
                body,
                content_type,
                url: final_url,
            })
        })
    }
    fn data_connected(&self, company: &str) -> bool {
        self.providers
            .as_ref()
            .is_some_and(|p| p.data_connected_for(company))
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async move {
            let p = self
                .providers
                .as_ref()
                .filter(|p| p.data_connected_for_endpoint(&c.company, &c.endpoint))
                .ok_or("Live data isn't connected yet.")?;
            let mut o = gtm_providers::CallOptions::new(&c.company, &c.key);
            if c.get {
                o.method = reqwest::Method::GET;
            }
            o.query = c.query;
            o.max_cost_usd = Some(c.max_usd);
            o.timeout = Duration::from_millis(c.timeout_ms);
            let mut attempts = gtm_providers::Attempts::default();
            p.call(
                &c.endpoint,
                &c.body,
                &o,
                &mut attempts,
                chrono::Utc::now().timestamp_millis(),
            )
            .await
            .map_err(|e| e.0)
        })
    }
    fn write<'a>(
        &'a self,
        _user: &'a str,
        company: &'a str,
        prompt: &'a str,
        system: Option<&'a str>,
        timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async move {
            let ai = self
                .ai
                .as_ref()
                .filter(|a| !self.writer_mock && a.config.configured())
                .ok_or_else(|| gtm_ai::Error {
                    message: "Your AI isn't connected · connect it in Settings".into(),
                    not_connected: true,
                })?;
            let o = gtm_ai::ChatOptions {
                timeout_ms: Some(timeout_ms),
                company: Some(company.to_owned()),
                ..Default::default()
            };
            ai.complete(prompt, system, false, &o).await
        })
    }
    fn see<'a>(
        &'a self,
        _user: &'a str,
        company: &'a str,
        prompt: &'a str,
        images: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async move {
            let mut last = "No AI is connected to check the picture".to_owned();
            if let Some(ai) = self
                .ai
                .as_ref()
                .filter(|a| !self.writer_mock && a.config.configured())
            {
                let o = gtm_ai::ChatOptions {
                    company: Some(company.to_owned()),
                    ..Default::default()
                };
                match ai.see(prompt, &images, &o).await {
                    Ok(t) => return Ok((t, "your-ai".into())),
                    Err(e) => last = e.message,
                }
            }
            if self.data_connected(company) {
                use base64::Engine;
                let parts: Vec<Value> = std::iter::once(serde_json::json!({ "text": prompt }))
                    .chain(images.iter().map(|b| {
                        serde_json::json!({ "inlineData": { "mimeType": "image/jpeg", "data": base64::engine::general_purpose::STANDARD.encode(b) } })
                    }))
                    .collect();
                let mut q = BTreeMap::new();
                q.insert("model".into(), "gemini-3.1-flash-image".into());
                q.insert(
                    "fields".into(),
                    "candidates(content(parts(text)),finishReason),usageMetadata,modelVersion"
                        .into(),
                );
                let mut c = DataCall::post(
                    "google-ai.image-gen.gemini-3-1-flash-image",
                    serde_json::json!({ "contents": [{ "parts": parts }], "generationConfig": { "responseModalities": ["TEXT"] } }),
                    company,
                    format!(
                        "ig-see:{company}:{}:{}",
                        chrono::Utc::now().timestamp_millis(),
                        uuid::Uuid::new_v4().simple()
                    ),
                    0.02,
                );
                c.query = q;
                match self.data(c).await {
                    Ok(r) => {
                        let text: String = r.body["candidates"][0]["content"]["parts"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|p| p["text"].as_str()).collect())
                            .unwrap_or_default();
                        let text = text.trim().to_owned();
                        if r.status < 400 && !text.is_empty() {
                            return Ok((text, "backup".into()));
                        }
                        last = "The backup checker didn't answer".into();
                    }
                    Err(e) => last = e,
                }
            }
            Err(last)
        })
    }
}

// ---- the context ---------------------------------------------------------------------------------------------------

/// What every competitor job runs with.
#[derive(Clone)]
pub struct Comp {
    pub db: PgPool,
    pub net: Arc<dyn Net>,
    pub credits: Credits,
    pub files: gtm_files::Store,
    pub app_url: String,
}
impl Comp {
    pub fn from_env(db: PgPool) -> Self {
        let credits = std::env::var("CREDIT_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Self {
            db,
            net: Arc::new(Live::from_env()),
            credits,
            files: gtm_files::Store::from_env(),
            app_url: std::env::var("APP_URL")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "http://localhost:3300".into())
                .trim_end_matches('/')
                .to_owned(),
        }
    }
    pub fn net(&self) -> &dyn Net {
        self.net.as_ref()
    }

    /// Node `reserve(companyId, userId, agent, action, units, ref, undefined, why)`: the hold's id.
    #[allow(clippy::too_many_arguments)]
    pub async fn reserve(
        &self,
        company: &str,
        user: &str,
        agent: &str,
        action: &str,
        units: f64,
        reference: &str,
        why: &str,
    ) -> Result<String, gtm_engine::Error> {
        let r = ledger::reserve(
            &self.db,
            Reserve {
                company,
                user,
                agent,
                action_key: action,
                units,
                reference,
                credits: None,
                why,
            },
            self.credits,
        )
        .await?;
        Ok(r.id.to_string())
    }
    /// Node `settle(id, usd, actualCredits?, note?)`.
    pub async fn settle(
        &self,
        id: &str,
        usd: f64,
        actual: Option<f64>,
        note: Option<&str>,
    ) -> Result<(), gtm_engine::Error> {
        ledger::settle(&self.db, id, usd, actual, note, None, self.credits).await
    }
    /// Node `refund(id)`; errors ignored as Node's `.catch(() => {})`.
    pub async fn refund(&self, id: &str) {
        let _ = ledger::refund(&self.db, id).await;
    }
    /// The company's Search document (`company_state` key `search`), `{}`-less: None when there is none.
    pub async fn search_doc(&self, company: &str) -> Result<Option<Value>, sqlx::Error> {
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'search'")
            .bind(company)
            .fetch_optional(&self.db)
            .await
    }
}

/// JavaScript truthiness for JSON values.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// The doc's competitors that are on (`c?.domain && c.on !== false`), as hosts.
pub fn competitors_on(doc: &Value) -> Vec<String> {
    doc["competitors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| truthy(&c["domain"]) && c["on"] != Value::Bool(false))
                .map(|c| host_of(&js_str(&c["domain"])))
                .collect()
        })
        .unwrap_or_default()
}

/// JavaScript `String(v)` for the values that matter here.
pub fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e21 => format!("{}", f as i128),
            _ => n.to_string(),
        },
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_str(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Today in UTC, `YYYY-MM-DD` (Node `new Date().toISOString().slice(0, 10)`).
pub fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}
/// This month, `YYYY-MM` (Node `period()`).
pub fn period() -> String {
    chrono::Utc::now().format("%Y-%m").to_string()
}
/// The month before `p` (`YYYY-MM`).
pub fn prev_period(p: &str) -> String {
    let (y, m) = p.split_once('-').unwrap_or(("1970", "01"));
    let (y, m): (i32, i32) = (y.parse().unwrap_or(1970), m.parse().unwrap_or(1));
    let (y, m) = if m <= 1 { (y - 1, 12) } else { (y, m - 1) };
    format!("{y:04}-{m:02}")
}
/// Node `n.toISOString()` for a timestamp.
pub fn iso(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// Whole numbers written as JavaScript writes them (`400`, not `400.0`), all through a JSON value.
pub fn js_numbers(v: &mut Value) {
    match v {
        Value::Number(n) => {
            if let Some(f) = n
                .as_f64()
                .filter(|f| n.is_f64() && f.fract() == 0.0 && f.abs() < 9.0e15)
            {
                *v = Value::from(f as i64);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(js_numbers),
        Value::Object(o) => o.values_mut().for_each(js_numbers),
        _ => {}
    }
}
