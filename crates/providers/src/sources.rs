//! Where each kind of data comes from, per company. Settings › Where data comes from saves a source per kind in the
//! company's secrets (`source:<kind>`, nothing saved = treg) and each tool's key (`key:<tool>`).
//!
//! treg answers everything. The others answer only what their APIs cover:
//!   pages  · read a web page        Firecrawl /v2/scrape · Composio Instant FIRECRAWL_SCRAPE · Cloudflare Browser Run
//!                                    /markdown · the company's own Crawl4AI server /md
//!   search · Google-style results    Firecrawl /v2/search · DataForSEO
//!   seo    · rankings, keywords, backlinks     DataForSEO
//!   ai     · AI answers (ChatGPT, Gemini, Perplexity)   DataForSEO
//! A picked source's answer comes back in the shape the app already reads from treg, so no caller changes. Every call
//! is on the company's own key; a picked source without its key says where to add it ([`NeedSourceKey`] words).
use crate::Error;
use reqwest::Method;
use serde_json::{Map, Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

/// A kind of data a company can point somewhere else.
pub const KINDS: [&str; 4] = ["pages", "search", "seo", "ai"];
/// Which sources cover which kind (the screen's choices, in order).
pub const SUPPORTS: [(&str, &[&str]); 4] = [
    (
        "pages",
        &["treg", "firecrawl", "crawl4ai", "composio", "cloudflare"],
    ),
    ("search", &["treg", "firecrawl", "dataforseo"]),
    ("seo", &["treg", "dataforseo"]),
    ("ai", &["treg", "dataforseo"]),
];
/// The sources that may answer `kind` (None: not a kind).
pub fn supports(kind: &str) -> Option<&'static [&'static str]> {
    SUPPORTS.iter().find(|(k, _)| *k == kind).map(|(_, s)| *s)
}
/// SUPPORTS as the screen gets it.
pub fn supports_json() -> Value {
    let mut m = Map::new();
    for (k, s) in SUPPORTS {
        m.insert(k.into(), json!(s));
    }
    Value::Object(m)
}

/// The words when a source was picked but its key isn't in (the app's `NeedSourceKey`).
pub fn need_source_key(name: &str) -> String {
    format!("Add your {name} key first: Settings › Where data comes from.")
}
/// A source can't be picked for a kind it doesn't cover.
pub const DOESNT_COVER: &str = "That source doesn't cover this kind of data";
/// Ports a Crawl4AI server may use besides 80/443 when it isn't the install admin's own.
pub const CRAWL4AI_PORTS: [u16; 1] = [11235];

/// treg endpoint id → DataForSEO path, for the ids the app calls directly.
pub const DFS_PATHS: [(&str, &str); 8] = [
    (
        "dataforseo.google.serp.organic",
        "/serp/google/organic/live/regular",
    ),
    (
        "dataforseo.x.serp-google-organic-live-advanced",
        "/serp/google/organic/live/advanced",
    ),
    (
        "dataforseo.google.keywords.volume",
        "/keywords_data/google_ads/search_volume/live",
    ),
    (
        "dataforseo.google.keywords.ideas",
        "/dataforseo_labs/google/related_keywords/live",
    ),
    (
        "dataforseo.google.domain.ranked_keywords",
        "/dataforseo_labs/google/ranked_keywords/live",
    ),
    (
        "dataforseo.x.ai-optimization-claude-llm-responses-live",
        "/ai_optimization/claude/llm_responses/live",
    ),
    (
        "dataforseo.x.ai-optimization-chat-gpt-llm-responses-live",
        "/ai_optimization/chat_gpt/llm_responses/live",
    ),
    (
        "dataforseo.x.ai-optimization-gemini-llm-responses-live",
        "/ai_optimization/gemini/llm_responses/live",
    ),
];
const DFS_SEO_MORE: [&str; 4] = [
    "cloro.google.serp.organic",
    "crawl4ai.google.serp.organic",
    "treg.web.backlinks.summary",
    "serpstat.google.domain.ranked_keywords",
];
const DFS_AI: [&str; 8] = [
    "dataforseo.x.ai-optimization-claude-llm-responses-live",
    "dataforseo.x.ai-optimization-chat-gpt-llm-responses-live",
    "dataforseo.x.ai-optimization-gemini-llm-responses-live",
    "cloro.ai-search.chatgpt.scrape",
    "cloro.ai-search.gemini.scrape",
    "treg.ai-search.chatgpt.scrape",
    "treg.ai-search.gemini.scrape",
    "perplexity.web.answer.fast",
];
/// The kind of data an endpoint gives (None: it always goes to treg).
pub fn kind_of(endpoint: &str) -> Option<&'static str> {
    match endpoint {
        "treg.web.extract" => return Some("pages"),
        "treg.google.serp.organic" => return Some("search"),
        _ => {}
    }
    if DFS_AI.contains(&endpoint) {
        return Some("ai");
    }
    let seo = DFS_PATHS
        .iter()
        .any(|(k, _)| *k == endpoint && !k.contains("llm-responses"))
        || DFS_SEO_MORE.contains(&endpoint);
    seo.then_some("seo")
}

// ---- the company's saved secrets ------------------------------------------------------------------------------------

/// Reads one of a company's saved secrets (company id, name) → the value as they gave it, or None.
pub type SecretLookup = Arc<
    dyn Fn(String, String) -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync,
>;
static LOOKUP: LazyLock<RwLock<Option<SecretLookup>>> = LazyLock::new(Default::default);
/// Where this process reads companies' secrets (the server sets it to the database at start). Without one, no
/// company has a source picked and only the saved data keys (`set_saved_keys`) are known.
pub fn set_secret_lookup(f: Option<SecretLookup>) {
    if let Ok(mut l) = LOOKUP.write() {
        *l = f;
    }
}
pub(crate) fn has_lookup() -> bool {
    LOOKUP.read().is_ok_and(|l| l.is_some())
}
pub(crate) async fn secret(company: &str, name: &str) -> Option<String> {
    let f = LOOKUP.read().ok()?.clone()?;
    f(company.to_owned(), name.to_owned())
        .await
        .filter(|s| !s.is_empty())
}

/// The company's source for a kind (treg unless another that covers it was saved).
pub async fn source_for(company: &str, kind: &str) -> &'static str {
    let saved = secret(company, &format!("source:{kind}")).await;
    supports(kind)
        .and_then(|s| s.iter().find(|x| Some(**x) == saved.as_deref()).copied())
        .unwrap_or("treg")
}

// ---- which companies have a source ready -----------------------------------------------------------------------------

/// The secrets that make a source usable (all of them must be saved).
fn needs(source: &str) -> &'static [&'static str] {
    match source {
        "firecrawl" => &["key:firecrawl"],
        "composio" => &["key:composio"],
        "cloudflare" => &["key:cloudflare", "key:cloudflare-account"],
        "dataforseo" => &["key:dataforseo"],
        "crawl4ai" => &["key:crawl4ai-url"],
        _ => &[],
    }
}
/// The secret names readiness is worked out from.
pub const READINESS_NAMES: [&str; 6] = [
    "key:firecrawl",
    "key:composio",
    "key:cloudflare",
    "key:cloudflare-account",
    "key:dataforseo",
    "key:crawl4ai-url",
];
/// The kinds a company can get without treg: a source other than treg picked for it, and that source's key (or
/// address) saved. `saved`: the company's secrets by name (`source:<kind>`, `key:<tool>`; empty values left out).
pub fn ready_kinds(saved: &std::collections::BTreeMap<String, String>) -> Vec<&'static str> {
    KINDS
        .into_iter()
        .filter(|k| {
            let Some(src) = saved.get(&format!("source:{k}")) else {
                return false;
            };
            let covered = supports(k).is_some_and(|s| s.contains(&src.as_str()));
            covered
                && src != "treg"
                && needs(src)
                    .iter()
                    .all(|n| saved.get(*n).is_some_and(|v| !v.is_empty()))
        })
        .collect()
}
static READY: LazyLock<RwLock<std::collections::BTreeMap<String, Vec<&'static str>>>> =
    LazyLock::new(Default::default);
/// Every company's ready kinds (the server's periodic load).
pub fn set_all_ready_kinds(all: std::collections::BTreeMap<String, Vec<&'static str>>) {
    if let Ok(mut r) = READY.write() {
        *r = all;
    }
}
/// One company's ready kinds changed.
pub fn set_ready_kinds(company: &str, kinds: Vec<&'static str>) {
    if let Ok(mut r) = READY.write() {
        if kinds.is_empty() {
            r.remove(company);
        } else {
            r.insert(company.to_owned(), kinds);
        }
    }
}
/// This company can get `kind` (None: any kind) from a source it picked, on its own key. Never for no company.
pub fn source_ready(company: &str, kind: Option<&str>) -> bool {
    !company.is_empty()
        && READY.read().is_ok_and(|r| {
            r.get(company)
                .is_some_and(|ks| kind.is_none_or(|k| ks.contains(&k)))
        })
}

// ---- where the sources live (tests point them at a local stub) ----------------------------------------------------

/// The sources' addresses. Tests set them to a local stub with [`set_source_bases`]; then a Crawl4AI server is
/// fetched without the public-address check too (the app's stubbed fetch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bases {
    pub firecrawl: String,
    pub cloudflare: String,
    pub composio: String,
    pub dataforseo: String,
}
impl Default for Bases {
    fn default() -> Self {
        Self {
            firecrawl: "https://api.firecrawl.dev".into(),
            cloudflare: "https://api.cloudflare.com/client/v4".into(),
            composio: "https://backend.composio.dev/api/v3.1".into(),
            dataforseo: "https://api.dataforseo.com/v3".into(),
        }
    }
}
static BASES: LazyLock<RwLock<Option<Bases>>> = LazyLock::new(Default::default);
/// Tests only: every source at these addresses (None: the real ones).
pub fn set_source_bases(b: Option<Bases>) {
    if let Ok(mut x) = BASES.write() {
        *x = b;
    }
}
fn bases() -> (Bases, bool) {
    match BASES.read().ok().and_then(|b| b.clone()) {
        Some(b) => (b, true),
        None => (Bases::default(), false),
    }
}
static HTTP: LazyLock<reqwest::Client> =
    LazyLock::new(|| crate::http_builder().no_proxy().build().unwrap_or_default());

// ---- JavaScript's ways with values ----------------------------------------------------------------------------------

fn js_str(v: &Value) -> String {
    crate::client::js_string(v)
}
/// `Number(v)`.
fn js_num(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.
            } else {
                t.parse().unwrap_or(f64::NAN)
            }
        }
        Value::Array(a) if a.is_empty() => 0.,
        Value::Array(a) if a.len() == 1 => js_num(&Value::String(js_str(&a[0]))),
        _ => f64::NAN,
    }
}
/// A number as JSON.stringify writes it (NaN and infinities as null).
fn num(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0. && x.abs() < 9e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0. && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
/// `a ?? b ?? …`: the first that is there and not null.
fn first<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| v.get(*k).filter(|x| !x.is_null()))
}
/// `s.slice(0, n)` in UTF-16 units.
fn slice(s: &str, n: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}
fn put(m: &mut Map<String, Value>, k: &str, v: Option<&Value>) {
    if let Some(v) = v {
        m.insert(k.into(), v.clone());
    }
}
fn host_of(u: &str) -> String {
    reqwest::Url::parse(u)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").map(str::to_owned).unwrap_or(h))
        .unwrap_or_default()
}
/// `encodeURIComponent(s)`.
fn uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// `u.trim().replace(/\/+$/, "")`.
pub fn trim_slash(u: &str) -> String {
    u.trim().trim_end_matches('/').to_owned()
}

// ---- answers --------------------------------------------------------------------------------------------------------

/// A picked source's answer, in the shape the endpoint gives through treg.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
    pub cost_usd: f64,
    pub served_by: String,
}
fn answer(status: u16, body: Value, cost_usd: f64, by: &str) -> Answer {
    Answer {
        status,
        body,
        cost_usd,
        served_by: by.into(),
    }
}

/// The company's picked source for this endpoint, when it isn't treg: its answer in treg's shape. Ok(None) = use treg.
/// Err: the source was picked but its key isn't in, or the source couldn't be reached at all.
pub async fn via_own_source(
    company: &str,
    endpoint: &str,
    input: &Value,
) -> Result<Option<Answer>, Error> {
    let Some(kind) = kind_of(endpoint) else {
        return Ok(None);
    };
    if company.is_empty() {
        return Ok(None);
    }
    let src = source_for(company, kind).await;
    let key = |tool: &'static str| async move { secret(company, &format!("key:{tool}")).await };
    match src {
        "treg" => Ok(None),
        "dataforseo" => {
            let k = key("dataforseo")
                .await
                .ok_or_else(|| Error(need_source_key("DataForSEO")))?;
            if kind == "search" {
                let mut i = Map::new();
                put(&mut i, "q", first(input, &["q", "query", "keyword"]));
                put(&mut i, "country", first(input, &["country", "gl"]));
                i.insert(
                    "num".into(),
                    first(input, &["limit"]).cloned().unwrap_or(json!(10)),
                );
                return via_dataforseo(&k, "crawl4ai.google.serp.organic", &Value::Object(i))
                    .await
                    .map(Some);
            }
            via_dataforseo(&k, endpoint, input).await.map(Some)
        }
        "crawl4ai" => {
            let base = key("crawl4ai-url")
                .await
                .ok_or_else(|| Error(need_source_key("Crawl4AI")))?;
            let token = key("crawl4ai").await;
            let private_ok = key("crawl4ai-private").await.as_deref() == Some("1");
            let url = first(input, &["url"]).map(js_str).unwrap_or_default();
            Ok(Some(
                via_crawl4ai(&base, token.as_deref(), &url, private_ok).await,
            ))
        }
        _ if kind == "pages" => {
            let url = first(input, &["url"]).map(js_str).unwrap_or_default();
            read_page(company, src, &url).await.map(Some)
        }
        _ => {
            let q = first(input, &["q", "query", "keyword"])
                .map(js_str)
                .unwrap_or_default();
            let limit = first(input, &["limit"]).map_or(10., js_num);
            let country = first(input, &["country", "gl"])
                .map(js_str)
                .unwrap_or_else(|| "us".into());
            search(company, &q, limit, &country).await.map(Some)
        }
    }
}

/// A source's JSON answer (status, body; a body that isn't JSON as `{text}`). Err when it couldn't be reached.
async fn post_json(
    url: &str,
    headers: &[(&str, String)],
    body: &Value,
    timeout: Duration,
) -> Result<(u16, Value), Error> {
    let mut rq = HTTP.post(url).timeout(timeout).json(body);
    for (k, v) in headers {
        rq = rq.header(*k, v.as_str());
    }
    let r = rq.send().await?;
    let status = r.status().as_u16();
    let text = r.text().await?;
    let body = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "text": text }))
    };
    Ok((status, body))
}
/// The plain words for a source's refusal.
fn plain(name: &str, status: u16, body: &Value) -> String {
    match status {
        401 | 403 => {
            format!("{name} didn't accept your key. Check it in Settings › Where data comes from.")
        }
        402 => format!("Your {name} balance is used up. Top it up on {name}'s site."),
        429 => format!("{name} says slow down. Try again in a minute."),
        _ => {
            let e = &body["error"];
            let said = e
                .get("message")
                .filter(|v| !v.is_null())
                .or_else(|| (!e.is_null()).then_some(e))
                .or_else(|| body.pointer("/errors/0/message").filter(|v| !v.is_null()));
            slice(
                &said
                    .map(js_str)
                    .unwrap_or_else(|| format!("{name} couldn't do that ({status})")),
                200,
            )
        }
    }
}
fn refused(name: &str, by: &str, status: u16, body: &Value) -> Answer {
    answer(
        if status >= 400 { status } else { 502 },
        json!({ "error": plain(name, status, body) }),
        0.,
        by,
    )
}
/// `{ output: { pages: [...], count } }`, treg's page shape.
fn page_shape(url: &str, markdown: Option<&Value>, md: Option<&Value>) -> Value {
    let md = md.cloned().unwrap_or_else(|| json!({}));
    let pages = if truthy(markdown) {
        let mut p = Map::new();
        p.insert("url".into(), json!(url));
        put(&mut p, "markdown", markdown);
        put(&mut p, "title", md.get("title"));
        put(&mut p, "description", md.get("description"));
        p.insert("metadata".into(), md.clone());
        vec![Value::Object(p)]
    } else {
        vec![]
    };
    let n = pages.len();
    json!({ "output": { "pages": pages, "count": n } })
}

async fn read_page(company: &str, src: &str, url: &str) -> Result<Answer, Error> {
    let (b, _) = bases();
    let key = |tool: &'static str| async move { secret(company, &format!("key:{tool}")).await };
    let long = Duration::from_secs(90);
    if src == "firecrawl" {
        let k = key("firecrawl")
            .await
            .ok_or_else(|| Error(need_source_key("Firecrawl")))?;
        let (s, j) = post_json(
            &format!("{}/v2/scrape", b.firecrawl),
            &[("authorization", format!("Bearer {k}"))],
            &json!({ "url": url, "formats": ["markdown"], "onlyMainContent": true }),
            long,
        )
        .await?;
        if s >= 400 || j.get("success") == Some(&Value::Bool(false)) {
            return Ok(refused("Firecrawl", "firecrawl", s, &j));
        }
        return Ok(answer(
            200,
            page_shape(
                url,
                j.pointer("/data/markdown"),
                j.pointer("/data/metadata").filter(|v| !v.is_null()),
            ),
            0.,
            "firecrawl",
        ));
    }
    if src == "cloudflare" {
        let (k, acct) = (key("cloudflare").await, key("cloudflare-account").await);
        let (Some(k), Some(acct)) = (k, acct) else {
            return Err(Error(need_source_key("Cloudflare")));
        };
        let acct = uri_component(&acct);
        let (s, j) = post_json(
            &format!("{}/accounts/{acct}/browser-run/markdown", b.cloudflare),
            &[("authorization", format!("Bearer {k}"))],
            &json!({ "url": url }),
            long,
        )
        .await?;
        if s >= 400 || j.get("success") == Some(&Value::Bool(false)) {
            return Ok(refused("Cloudflare", "cloudflare", s, &j));
        }
        let md = j.get("result").filter(|v| v.is_string());
        return Ok(answer(200, page_shape(url, md, None), 0., "cloudflare"));
    }
    // Composio Instant: a tool-router session, then the tool on Composio's own account, billed to their balance.
    let k = key("composio")
        .await
        .ok_or_else(|| Error(need_source_key("Composio")))?;
    let h = [("x-api-key", k)];
    let (s, j) = post_json(
        &format!("{}/tool_router/session", b.composio),
        &h,
        &json!({ "user_id": format!("company-{company}"), "toolkits": { "enable": ["firecrawl"] } }),
        Duration::from_secs(30),
    )
    .await?;
    let sid = first(&j, &["session_id", "id"]).map(js_str);
    let sid = match sid {
        Some(sid) if s < 400 && truthy(first(&j, &["session_id", "id"])) => sid,
        _ => return Ok(refused("Composio", "composio", s, &j)),
    };
    let sid = uri_component(&sid);
    let (s, r) = post_json(
        &format!("{}/tool_router/session/{sid}/execute", b.composio),
        &h,
        &json!({ "tool_slug": "FIRECRAWL_SCRAPE", "arguments": { "url": url, "formats": ["markdown"] }, "account": "instant_account" }),
        long,
    )
    .await?;
    if s >= 400 || truthy(r.get("error")) {
        return Ok(refused("Composio", "composio", s, &r));
    }
    let d = r
        .pointer("/data/data")
        .filter(|v| !v.is_null())
        .or_else(|| r.get("data").filter(|v| !v.is_null()))
        .cloned()
        .unwrap_or_else(|| json!({}));
    Ok(answer(
        200,
        page_shape(
            url,
            first(&d, &["markdown", "content"]),
            d.get("metadata").filter(|v| !v.is_null()),
        ),
        0.,
        "composio",
    ))
}

async fn search(company: &str, query: &str, limit: f64, country: &str) -> Result<Answer, Error> {
    let (b, _) = bases();
    let k = secret(company, "key:firecrawl")
        .await
        .ok_or_else(|| Error(need_source_key("Firecrawl")))?;
    let limit = if limit.is_nan() || limit == 0. {
        10.
    } else {
        limit
    };
    let (s, j) = post_json(
        &format!("{}/v2/search", b.firecrawl),
        &[("authorization", format!("Bearer {k}"))],
        &json!({ "query": slice(query, 500), "limit": num(limit.clamp(1., 100.)), "country": slice(&country.to_uppercase(), 2), "sources": ["web"] }),
        Duration::from_secs(90),
    )
    .await?;
    if s >= 400 || j.get("success") == Some(&Value::Bool(false)) {
        return Ok(refused("Firecrawl", "firecrawl", s, &j));
    }
    let web = j
        .pointer("/data/web")
        .filter(|v| !v.is_null())
        .or_else(|| j.get("data").filter(|v| !v.is_null()))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    // The organic-results shape the app reads from treg's Google results (result.organicResults; output.results too).
    let rows: Vec<Value> = web
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let s = |k: &str| first(w, &[k]).map(js_str).unwrap_or_default();
            json!({
                "position": num(first(w, &["position"]).map_or((i + 1) as f64, js_num)),
                "title": s("title"), "link": s("url"), "url": s("url"), "snippet": s("description"), "page": 1,
            })
        })
        .collect();
    Ok(answer(
        200,
        json!({ "success": true, "result": { "organicResults": rows }, "output": { "results": rows } }),
        0.,
        "firecrawl",
    ))
}

// ---- DataForSEO -----------------------------------------------------------------------------------------------------

const LOC: [(&str, i64); 20] = [
    ("us", 2840),
    ("gb", 2826),
    ("uk", 2826),
    ("ca", 2124),
    ("au", 2036),
    ("ie", 2372),
    ("in", 2356),
    ("de", 2276),
    ("fr", 2250),
    ("nl", 2528),
    ("es", 2724),
    ("it", 2380),
    ("sg", 2702),
    ("ae", 2784),
    ("nz", 2554),
    ("br", 2076),
    ("mx", 2484),
    ("jp", 2392),
    ("za", 2710),
    ("se", 2752),
];
fn loc_of(gl: Option<&Value>) -> i64 {
    let g = slice(
        &gl.map(js_str).unwrap_or_else(|| "us".into()).to_lowercase(),
        2,
    );
    LOC.iter().find(|(k, _)| *k == g).map_or(2840, |(_, v)| *v)
}
fn basic(key: &str) -> String {
    use base64::Engine;
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(key)
    )
}

struct Dfs {
    status: u16,
    body: Value,
    cost: f64,
    why: String,
}
async fn dfs_post(key: &str, path: &str, body: &Value) -> Result<Dfs, Error> {
    let (b, _) = bases();
    let auth = basic(&if key.contains(':') {
        key.to_owned()
    } else {
        format!("{key}:")
    });
    let body = if body.is_array() {
        body.clone()
    } else {
        json!([body])
    };
    let r = HTTP
        .post(format!("{}{path}", b.dataforseo))
        .header("authorization", auth)
        .json(&body)
        .timeout(Duration::from_secs(120))
        .send()
        .await?;
    let http = r.status().as_u16();
    let text = r.text().await?;
    let j: Value = serde_json::from_str(&text)
        .unwrap_or_else(|_| json!({ "status_message": slice(&text, 200) }));
    let task = j.pointer("/tasks/0").cloned().unwrap_or(Value::Null);
    let code = |v: &Value| v.get("status_code").filter(|c| truthy(Some(c))).cloned();
    let status = if http >= 400 {
        http
    } else if let Some(c) = code(&j).filter(|c| c != &json!(20000)) {
        match c.as_i64() {
            Some(40100) => 401,
            Some(40200) => 402,
            _ => 502,
        }
    } else if code(&task).is_some_and(|c| c != json!(20000)) {
        502
    } else {
        200
    };
    let cost = js_num(
        first(&j, &["cost"])
            .or_else(|| first(&task, &["cost"]))
            .unwrap_or(&json!(0)),
    );
    let why = first(&task, &["status_message"])
        .or_else(|| first(&j, &["status_message"]))
        .map(js_str)
        .unwrap_or_default();
    Ok(Dfs {
        status,
        body: j,
        cost: if cost.is_nan() { 0. } else { cost },
        why,
    })
}
fn dfs_fail(status: u16, why: &str) -> Answer {
    let error = match status {
        401 => "DataForSEO didn't accept your login. Check it in Settings › Where data comes from."
            .to_owned(),
        402 => "Your DataForSEO balance is used up. Top it up on DataForSEO's site.".to_owned(),
        _ if why.is_empty() => "DataForSEO couldn't do that".to_owned(),
        _ => format!("DataForSEO couldn't do that ({})", slice(why, 120)),
    };
    answer(status, json!({ "error": error }), 0., "dataforseo")
}
fn items(b: &Value) -> Vec<Value> {
    b.pointer("/tasks/0/result/0/items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}
fn arr(v: Option<&Value>) -> &[Value] {
    v.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}
static AO_CITE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\[\[\d+\]\]\([^)]*\)").expect("re"));
static AO_LINK: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").expect("re"));

/// One DataForSEO answer, on the company's own login, in the shape `endpoint` gives through treg.
pub async fn via_dataforseo(key: &str, endpoint: &str, input: &Value) -> Result<Answer, Error> {
    // 1. DataForSEO's own endpoints: straight through.
    if let Some((_, path)) = DFS_PATHS.iter().find(|(k, _)| *k == endpoint) {
        let r = dfs_post(key, path, input).await?;
        return Ok(if r.status == 200 {
            answer(200, r.body, r.cost, "dataforseo")
        } else {
            dfs_fail(r.status, &r.why)
        });
    }
    let ok = |body: Value, cost: f64| Ok(answer(200, body, cost, "dataforseo"));

    // 2. Google results with the AI Overview, in cloro's shape (and crawl4ai's `results`).
    if endpoint == "cloro.google.serp.organic" || endpoint == "crawl4ai.google.serp.organic" {
        let keyword = slice(
            &first(input, &["query", "q"])
                .map(js_str)
                .unwrap_or_default(),
            700,
        );
        let lang = slice(
            &first(input, &["hl", "language"])
                .map(js_str)
                .unwrap_or_else(|| "en".into()),
            2,
        );
        let depth = js_num(first(input, &["num"]).unwrap_or(&json!(10)));
        let depth = if depth.is_nan() || depth == 0. {
            10.
        } else {
            depth
        };
        let r = dfs_post(
            key,
            "/serp/google/organic/live/advanced",
            &json!({ "keyword": keyword, "location_code": loc_of(first(input, &["gl", "country"])), "language_code": lang,
                "depth": num(depth.min(100.)), "device": "desktop", "load_async_ai_overview": true, "people_also_ask_click_depth": 1 }),
        )
        .await?;
        if r.status != 200 {
            return Ok(dfs_fail(r.status, &r.why));
        }
        let all = items(&r.body);
        let s = |v: &Value, keys: &[&str]| first(v, keys).map(js_str).unwrap_or_default();
        let organic: Vec<Value> = all
            .iter()
            .filter(|i| i["type"] == "organic")
            .map(|o| {
                let pos = js_num(o.get("rank_group").unwrap_or(&Value::Null));
                json!({ "position": num(if pos.is_nan() { 0. } else { pos }), "title": s(o, &["title"]), "link": s(o, &["url"]),
                    "url": s(o, &["url"]), "displayedLink": s(o, &["breadcrumb", "domain"]), "snippet": s(o, &["description"]) })
            })
            .collect();
        let mut result = Map::new();
        result.insert("organicResults".into(), json!(organic));
        if let Some(ao) = all.iter().find(|i| i["type"] == "ai_overview") {
            let md = s(ao, &["markdown"]);
            let text = AO_CITE.replace_all(&md, "");
            let text = AO_LINK.replace_all(&text, "$1").replace("**", "");
            let sources: Vec<Value> = arr(ao.get("references"))
                .iter()
                .map(|x| {
                    let url = s(x, &["url"]);
                    let mut m = Map::new();
                    m.insert("url".into(), json!(url));
                    m.insert(
                        "domain".into(),
                        json!(first(x, &["domain"]).map_or_else(|| host_of(&url), js_str)),
                    );
                    put(&mut m, "title", x.get("title"));
                    Value::Object(m)
                })
                .collect();
            let mut a = Map::new();
            a.insert("text".into(), json!(text));
            put(&mut a, "markdown", ao.get("markdown"));
            a.insert("sources".into(), json!(sources));
            result.insert("aioverview".into(), Value::Object(a));
        }
        let paa: Vec<Value> = all
            .iter()
            .filter(|i| i["type"] == "people_also_ask")
            .flat_map(|i| arr(i.get("items")).to_vec())
            .map(|x| json!({ "question": s(&x, &["title"]) }))
            .collect();
        result.insert("peopleAlsoAsk".into(), json!(paa));
        let results: Vec<Value> = organic
            .iter()
            .map(|o| json!({ "position": o["position"], "url": o["url"], "title": o["title"], "snippet": o["snippet"] }))
            .collect();
        return ok(
            json!({ "success": true, "result": result, "results": results, "output": { "results": results } }),
            r.cost,
        );
    }

    // 3. AI answers.
    let engine = if endpoint.contains("chatgpt") || endpoint.contains("chat-gpt") {
        Some("chat_gpt")
    } else if endpoint.contains("gemini") {
        Some("gemini")
    } else if endpoint.contains("perplexity") {
        Some("perplexity")
    } else {
        None
    };
    if let Some(engine) = engine {
        let prompt = slice(
            &first(input, &["prompt", "input", "query"])
                .map(js_str)
                .unwrap_or_default(),
            500,
        );
        let model = match engine {
            "chat_gpt" => "gpt-4.1-mini",
            "gemini" => "gemini-2.5-flash",
            _ => "sonar",
        };
        let mut b = Map::new();
        b.insert("user_prompt".into(), json!(prompt));
        b.insert("model_name".into(), json!(model));
        b.insert("web_search".into(), json!(true));
        if engine == "chat_gpt" && truthy(input.get("country")) {
            b.insert(
                "web_search_country_iso_code".into(),
                json!(slice(&js_str(&input["country"]).to_uppercase(), 2)),
            );
        }
        b.insert("max_output_tokens".into(), json!(1200));
        let r = dfs_post(
            key,
            &format!("/ai_optimization/{engine}/llm_responses/live"),
            &Value::Object(b),
        )
        .await?;
        if r.status != 200 {
            return Ok(dfs_fail(r.status, &r.why));
        }
        let res = r
            .body
            .pointer("/tasks/0/result/0")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let parts: Vec<Value> = arr(res.get("items"))
            .iter()
            .flat_map(|it| arr(it.get("sections")).to_vec())
            .collect();
        let text = parts
            .iter()
            .map(|s| first(s, &["text"]).map(js_str).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_owned();
        let sources: Vec<Value> = parts
            .iter()
            .flat_map(|s| arr(s.get("annotations")).to_vec())
            .filter_map(|a| {
                let url = first(&a, &["url"]).map(js_str).unwrap_or_default();
                if url.is_empty() {
                    return None;
                }
                let mut m = Map::new();
                m.insert("url".into(), json!(url));
                put(&mut m, "title", a.get("title"));
                m.insert("domain".into(), json!(host_of(&url)));
                Some(Value::Object(m))
            })
            .collect();
        let searches = first(&res, &["fan_out_queries"])
            .cloned()
            .unwrap_or_else(|| json!([]));
        if engine == "perplexity" {
            let cites: Vec<Value> = sources
                .iter()
                .map(|s| json!({ "type": "url_citation", "url": s["url"] }))
                .collect();
            return ok(
                json!({ "output": [{ "type": "search_results", "queries": searches, "results": sources },
                    { "type": "message", "content": [{ "type": "output_text", "text": text, "annotations": cites }] }] }),
                r.cost,
            );
        }
        return ok(
            json!({ "success": true, "result": { "text": text, "markdown": text, "sources": sources, "searchQueries": searches } }),
            r.cost,
        );
    }

    // 4. Backlinks summary, in the shape competitor reads take.
    if endpoint == "treg.web.backlinks.summary" {
        let target = first(input, &["target", "domain"])
            .map(js_str)
            .unwrap_or_default();
        let r = dfs_post(
            key,
            "/backlinks/summary/live",
            &json!({ "target": target, "include_subdomains": true }),
        )
        .await?;
        if r.status != 200 {
            return Ok(dfs_fail(r.status, &r.why));
        }
        let s = r
            .body
            .pointer("/tasks/0/result/0")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let mut summary = Map::new();
        put(
            &mut summary,
            "referring_domains",
            s.get("referring_domains"),
        );
        put(&mut summary, "domain_rank", s.get("rank"));
        return ok(
            json!({ "output": { "referring_domains": first(&s, &["referring_domains"]), "backlinks": first(&s, &["backlinks"]), "summary": summary } }),
            r.cost,
        );
    }

    // 5. A competitor's ranked keywords, in Serpstat's shape (keyword, position, traffic).
    if endpoint == "serpstat.google.domain.ranked_keywords" {
        let p = first(input, &["params"]).unwrap_or(input);
        let se = first(p, &["se"])
            .map(js_str)
            .unwrap_or_else(|| "g_us".into());
        let se = se.strip_prefix("g_").unwrap_or(&se).to_owned();
        let size = js_num(first(p, &["size"]).unwrap_or(&json!(100)));
        let size = if size.is_nan() || size == 0. {
            100.
        } else {
            size
        };
        let r = dfs_post(
            key,
            "/dataforseo_labs/google/ranked_keywords/live",
            &json!({ "target": first(p, &["domain", "target"]).map(js_str).unwrap_or_default(), "location_code": loc_of(Some(&json!(se))),
                "language_code": "en", "limit": num(size.min(1000.)), "order_by": ["ranked_serp_element.serp_item.etv,desc"] }),
        )
        .await?;
        if r.status != 200 {
            return Ok(dfs_fail(r.status, &r.why));
        }
        let res = r
            .body
            .pointer("/tasks/0/result/0")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let data: Vec<Value> = arr(res.get("items"))
            .iter()
            .map(|it| {
                let mut m = Map::new();
                put(&mut m, "keyword", it.pointer("/keyword_data/keyword"));
                put(
                    &mut m,
                    "position",
                    it.pointer("/ranked_serp_element/serp_item/rank_group"),
                );
                put(
                    &mut m,
                    "traff",
                    it.pointer("/ranked_serp_element/serp_item/etv"),
                );
                put(
                    &mut m,
                    "region_queries_count",
                    it.pointer("/keyword_data/keyword_info/search_volume"),
                );
                put(
                    &mut m,
                    "url",
                    it.pointer("/ranked_serp_element/serp_item/url"),
                );
                Value::Object(m)
            })
            .collect();
        let total = first(&res, &["total_count"])
            .cloned()
            .unwrap_or_else(|| json!(data.len()));
        return ok(
            json!({ "result": { "data": data, "summary_info": { "total": total } } }),
            r.cost,
        );
    }
    Ok(answer(
        400,
        json!({ "error": "DataForSEO doesn't cover that" }),
        0.,
        "dataforseo",
    ))
}

/// A Crawl4AI request: plain when the install admin saved the address (or tests stubbed the sources), else only to
/// a public address on port 80, 443 or 11235, every redirect re-checked. (status, JSON body); status 0 = not reached.
async fn crawl4ai_send(
    method: Method,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&Value>,
    private_ok: bool,
    timeout: Duration,
) -> (u16, Option<Value>) {
    let (_, stubbed) = bases();
    if stubbed || private_ok {
        let mut rq = HTTP.request(method, url).timeout(timeout);
        for (k, v) in headers {
            rq = rq.header(*k, v.as_str());
        }
        if let Some(b) = body {
            rq = rq.json(b);
        }
        return match rq.send().await {
            Ok(r) => {
                let s = r.status().as_u16();
                (s, r.json::<Value>().await.ok())
            }
            Err(_) => (0, None),
        };
    }
    let mut h: Vec<(&str, String)> = headers.to_vec();
    if body.is_some() {
        h.push(("content-type", "application/json".into()));
    }
    match crate::safe_fetch::send(
        method,
        url,
        &h,
        body.map(|b| b.to_string().into_bytes()),
        &CRAWL4AI_PORTS,
        timeout,
        10_000_000,
    )
    .await
    {
        Ok(f) => (
            if (200..=599).contains(&f.status) {
                f.status
            } else {
                502
            },
            serde_json::from_slice(&f.body).ok(),
        ),
        Err(_) => (0, None),
    }
}

/// A page read by the company's own Crawl4AI server (POST /md), in treg's page shape.
pub async fn via_crawl4ai(base: &str, token: Option<&str>, url: &str, private_ok: bool) -> Answer {
    let mut h = vec![];
    if let Some(t) = token.filter(|t| !t.is_empty()) {
        h.push(("authorization", format!("Bearer {t}")));
    }
    let (s, j) = crawl4ai_send(
        Method::POST,
        &format!("{}/md", base.trim_end_matches('/')),
        &h,
        Some(&json!({ "url": url, "f": "fit" })),
        private_ok,
        Duration::from_secs(90),
    )
    .await;
    let j = j.unwrap_or_else(|| json!({}));
    let ok = (200..300).contains(&s);
    if !ok || j.get("success") == Some(&Value::Bool(false)) || !truthy(j.get("markdown")) {
        let error = if s == 0 {
            "Couldn't reach your Crawl4AI server: check its address".to_owned()
        } else {
            let why = if truthy(j.get("error")) {
                format!(" ({})", slice(&js_str(&j["error"]), 100))
            } else {
                String::new()
            };
            format!("Your Crawl4AI server couldn't read that page{why}")
        };
        return answer(
            if s == 0 { 502 } else { s },
            json!({ "error": error }),
            0.,
            "crawl4ai",
        );
    }
    let mut p = Map::new();
    p.insert("url".into(), json!(url));
    p.insert("markdown".into(), json!(js_str(&j["markdown"])));
    put(&mut p, "title", j.get("title"));
    p.insert(
        "metadata".into(),
        first(&j, &["metadata"])
            .cloned()
            .unwrap_or_else(|| json!({})),
    );
    answer(
        200,
        json!({ "output": { "pages": [p], "count": 1 } }),
        0.,
        "crawl4ai",
    )
}

/// The free check of a DataForSEO login (its account and balance; `/appendix/user_data` costs nothing).
/// Ok(balance if it says one), Err(the words to show).
pub async fn dfs_account(key: &str) -> Result<Option<f64>, String> {
    let (b, _) = bases();
    let r = HTTP
        .get(format!("{}/appendix/user_data", b.dataforseo))
        .header("authorization", basic(key))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| "Couldn't reach DataForSEO".to_owned())?;
    let status = r.status().as_u16();
    let j: Value = r.json().await.unwrap_or_else(|_| json!({}));
    if status == 401 || [json!(40100), json!(40101)].contains(&j["status_code"]) {
        return Err("DataForSEO didn't accept that login and password (from its API access page, not your site password)".into());
    }
    if !(200..300).contains(&status) {
        return Err(format!("DataForSEO answered {status}"));
    }
    let bal = j
        .pointer("/tasks/0/result/0/money/balance")
        .map_or(f64::NAN, js_num);
    Ok(bal.is_finite().then_some(bal))
}

/// The free check of a Crawl4AI server: its /health. Err(the words to show).
pub async fn crawl4ai_health(base: &str, private_ok: bool) -> Result<(), String> {
    let (s, _) = crawl4ai_send(
        Method::GET,
        &format!("{}/health", trim_slash(base)),
        &[],
        None,
        private_ok,
        Duration::from_secs(10),
    )
    .await;
    match s {
        0 => Err("Couldn't reach your Crawl4AI server: check its address".into()),
        200..=299 => Ok(()),
        s => Err(format!("Your Crawl4AI server answered {s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn saved(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    }
    #[test]
    fn a_kind_is_ready_with_its_picked_source_and_that_sources_key() {
        assert!(ready_kinds(&saved(&[])).is_empty());
        assert!(ready_kinds(&saved(&[("source:pages", "firecrawl")])).is_empty());
        assert_eq!(
            ready_kinds(&saved(&[
                ("source:pages", "firecrawl"),
                ("key:firecrawl", "k")
            ])),
            vec!["pages"]
        );
        // Cloudflare needs its account too; a source that doesn't cover the kind never counts; treg isn't a source.
        assert!(
            ready_kinds(&saved(&[
                ("source:pages", "cloudflare"),
                ("key:cloudflare", "k")
            ]))
            .is_empty()
        );
        assert!(
            ready_kinds(&saved(&[
                ("source:seo", "firecrawl"),
                ("key:firecrawl", "k")
            ]))
            .is_empty()
        );
        assert!(ready_kinds(&saved(&[("source:seo", "treg")])).is_empty());
        assert_eq!(
            ready_kinds(&saved(&[
                ("source:seo", "dataforseo"),
                ("source:ai", "dataforseo"),
                ("source:pages", "crawl4ai"),
                ("key:dataforseo", "a:b"),
                ("key:crawl4ai-url", "http://x"),
            ])),
            vec!["pages", "seo", "ai"]
        );
        set_ready_kinds("co-r", vec!["seo"]);
        assert!(source_ready("co-r", None) && source_ready("co-r", Some("seo")));
        assert!(
            !source_ready("co-r", Some("pages"))
                && !source_ready("co-x", None)
                && !source_ready("", None)
        );
        set_ready_kinds("co-r", vec![]);
        assert!(!source_ready("co-r", None));
    }
}
