//! The ad engine (Node `pipeline/ads/engine.ts`). From a website address to approved, checked pictures that remember
//! how they were made:
//!   1. research: the site, the brand, buyers' words on Reddit, live ads of the brand and its competitors (~$0.02).
//!   2. findings: pains, outcomes, objections (quotes must come from the research), a style guide and ideas, written
//!      by the customer's AI (an outside agent through MCP, or the app's writer: `distill`).
//!   3. a person approves ideas; only approved ideas become pictures.
//!   4. pictures keep their exact request; edits (only a marked area changes) and remixes are children of their parent.
//!   5. placements: the ad id and utm_content stay with the picture.
//!
//! Everything outside the database goes through [`Ports`] (data, writer, website, picture model), so tests run on
//! fakes and never pay for a call.

use super::brand::brand_of;
use super::make::{self, AdIn, BrandLook, Fonts, Size};
use crate::site::read::{normalize_site_url, slice16};
use crate::site::style::{Home, SiteStyle};
use gtm_engine::ledger::{self, Credits, Reserve};
use gtm_files::Store;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock};

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone)]
pub struct EngineError {
    pub message: String,
    pub status: u16,
}
impl EngineError {
    pub fn new(m: impl Into<String>) -> Self {
        Self {
            message: m.into(),
            status: 400,
        }
    }
    fn not_found(m: &str) -> Self {
        Self {
            message: m.into(),
            status: 404,
        }
    }
}
impl From<sqlx::Error> for EngineError {
    fn from(e: sqlx::Error) -> Self {
        Self {
            message: format!("Database: {e}"),
            status: 500,
        }
    }
}
impl From<gtm_engine::Error> for EngineError {
    fn from(e: gtm_engine::Error) -> Self {
        Self {
            message: e.to_string(),
            status: 500,
        }
    }
}
type R<T> = Result<T, EngineError>;

/// What the engine needs from outside. `Live` is the real one; tests pass fakes.
pub trait Ports: Send + Sync {
    /// Live data is connected (else research uses marked samples and pictures are stand-ins).
    fn live(&self, company: &str) -> bool;
    /// One research call: (body, cost in USD).
    fn data<'a>(
        &'a self,
        endpoint: &'a str,
        query: BTreeMap<String, String>,
        company: &'a str,
        key: &'a str,
    ) -> BoxFut<'a, Result<(Value, f64), String>>;
    /// The customer's AI writes; None when the writer is the stand-in (WRITER=mock).
    fn write<'a>(
        &'a self,
        user: &'a str,
        company: &'a str,
        prompt: &'a str,
    ) -> BoxFut<'a, Result<Option<String>, String>>;
    fn home<'a>(&'a self, origin: &'a str, domain: &'a str) -> BoxFut<'a, Option<Home>>;
    fn style<'a>(&'a self, origin: &'a str, domain: &'a str) -> BoxFut<'a, Option<SiteStyle>>;
    /// Run one picture request (body without `endpoint`) on the model and return the picture's bytes.
    fn picture<'a>(
        &'a self,
        company: &'a str,
        body: Value,
        key: &'a str,
    ) -> BoxFut<'a, Result<Vec<u8>, String>>;
}

/// Without live data on the server (local, tests), research uses clearly marked samples and costs nothing.
pub fn sample_data(endpoint: &str, q: &BTreeMap<String, String>) -> Value {
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    if endpoint.contains("reddit") {
        json!({ "posts": [{ "title": format!("[sample] What's the hardest part of {}?", g("query")), "selftext": "Sample post: live data isn't connected on this server.", "subreddit": "sample", "score": 0, "num_comments": 0, "permalink": "/r/sample/" }] })
    } else if endpoint.contains("facebook") {
        json!({ "results": [{ "page_name": format!("{} (sample)", g("companyName")), "snapshot": { "title": "Sample ad headline", "body": { "text": "Sample ad: live data isn't connected on this server." } } }] })
    } else {
        json!({ "ads": [{ "advertiser": format!("{} (sample)", g("company")), "headline": "Sample ad headline", "description": "Sample ad: live data isn't connected on this server." }] })
    }
}

/// The real ports: the data gateway, the app's writer, a free fetch of the website, the gateway's picture model.
pub struct Live {
    pub providers: Option<gtm_providers::Providers>,
    pub ai: Option<gtm_ai::Client>,
    pub writer_mock: bool,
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
        let ai = (!writer_mock)
            .then(|| {
                gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok()))
                    .ok()
            })
            .flatten();
        Self {
            providers,
            ai,
            writer_mock,
        }
    }
    async fn call(
        &self,
        endpoint: &str,
        body: &Value,
        opts: gtm_providers::CallOptions,
    ) -> Result<gtm_providers::Response, String> {
        let p = self
            .providers
            .as_ref()
            .filter(|p| p.data_connected_for_endpoint(&opts.workspace_id, endpoint))
            .ok_or("Live data isn't connected yet.")?;
        let mut attempts = gtm_providers::Attempts::default();
        p.call(
            endpoint,
            body,
            &opts,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .map_err(|e| e.0)
    }
}
async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let r = gtm_providers::http_builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .send()
        .await
        .map_err(|_| "Couldn't fetch the result".to_owned())?;
    if !r.status().is_success() {
        return Err("Couldn't fetch the result".into());
    }
    Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
}
impl Ports for Live {
    fn live(&self, company: &str) -> bool {
        self.providers
            .as_ref()
            .is_some_and(|p| p.data_connected_for(company))
    }
    fn data<'a>(
        &'a self,
        endpoint: &'a str,
        query: BTreeMap<String, String>,
        company: &'a str,
        key: &'a str,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            if !self.live(company) {
                // A live app never researches from samples: it says a key is needed.
                if crate::outbound::wf::app_live() {
                    return Err(gtm_providers::NEED_DATA_KEY.into());
                }
                return Ok((sample_data(endpoint, &query), 0.));
            }
            let mut o = gtm_providers::CallOptions::new(company, key);
            o.method = reqwest::Method::GET;
            o.query = query;
            o.max_cost_usd = Some(0.02);
            let r = self.call(endpoint, &json!({}), o).await?;
            if r.status >= 400 {
                return Err(format!("A research source didn't answer ({})", r.status));
            }
            Ok((r.body, r.cost_usd))
        })
    }
    fn write<'a>(
        &'a self,
        _user: &'a str,
        company: &'a str,
        prompt: &'a str,
    ) -> BoxFut<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            if self.writer_mock {
                return Ok(None);
            }
            let ai = self
                .ai
                .as_ref()
                .ok_or("Your AI isn't connected · connect it in Settings")?;
            let o = gtm_ai::ChatOptions {
                timeout_ms: Some(300_000),
                company: Some(company.to_owned()),
                ..Default::default()
            };
            ai.complete(prompt, None, false, &o)
                .await
                .map(Some)
                .map_err(|e| e.to_string())
        })
    }
    fn home<'a>(&'a self, origin: &'a str, domain: &'a str) -> BoxFut<'a, Option<Home>> {
        Box::pin(crate::site::style::fetch_home(origin, domain))
    }
    fn style<'a>(&'a self, origin: &'a str, domain: &'a str) -> BoxFut<'a, Option<SiteStyle>> {
        Box::pin(crate::site::style::read_site_style(origin, domain))
    }
    fn picture<'a>(
        &'a self,
        company: &'a str,
        mut body: Value,
        key: &'a str,
    ) -> BoxFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let mut o = gtm_providers::CallOptions::new(company, key);
            o.max_cost_usd = Some(0.03);
            // A picture already started for this key (before a restart) is asked for again, not bought again.
            let task = match gtm_engine::spend::task_of(company, key).await {
                Some(t) => t,
                None => {
                    if let Some(p) = &self.providers {
                        crate::pic_ref::host_on_wallet(p, company, &mut body).await?;
                    }
                    let r = self.call(make::IMAGE_ENDPOINT, &body, o).await?;
                    let t = r.body["id"]
                        .as_str()
                        .or(r.body["data"]["id"].as_str())
                        .ok_or("The picture couldn't be started")?
                        .to_owned();
                    gtm_engine::spend::keep_task(company, key, &t).await;
                    t
                }
            };
            for k in 0..60 {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                let mut o = gtm_providers::CallOptions::new(company, format!("ad-poll:{task}:{k}"));
                o.method = reqwest::Method::GET;
                let s = self
                    .call("reapi.tasks.get", &json!({ "id": task }), o)
                    .await?;
                if s.body["status"] == "failed" {
                    gtm_engine::spend::forget_task(company, key).await;
                    return Err("The picture failed".into());
                }
                if let Some(u) = s.body["output"]["image_urls"][0]
                    .as_str()
                    .filter(|_| s.body["status"] == "completed")
                {
                    return fetch_bytes(u).await;
                }
            }
            Err("The picture took too long".into())
        })
    }
}

#[derive(Clone)]
pub struct Ads {
    pub db: PgPool,
    pub files: Store,
    pub ports: Arc<dyn Ports>,
    pub credits: Credits,
    /// Spelling checks by OCR (AD_CHECKS=off turns them off).
    pub checks: bool,
}

// ---- small helpers -------------------------------------------------------------------------------------------------
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
/// JS clip: the value as text (null → ""), whitespace collapsed, trimmed, cut to n UTF-16 units.
pub fn clip(v: &Value, n: usize) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    slice16(WS.replace_all(&s, " ").trim(), n)
}
fn clip_s(s: &str, n: usize) -> String {
    clip(&Value::String(s.to_owned()), n)
}
fn opt(s: String) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        Value::String(s)
    }
}
fn js_or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    let truthy = match a {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.),
        _ => true,
    };
    if truthy { a } else { b }
}
fn nn<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}

/// HTML entities as text: named ones met on sites and every numeric one (&#39; &#x27; &#8217).
pub fn unescape_html(t: &str) -> String {
    static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)&#x([0-9a-f]+);").expect("re"));
    static DEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(\d+);").expect("re"));
    let cp = |n: Option<u32>| {
        n.and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default()
    };
    let t = HEX.replace_all(t, |c: &regex::Captures<'_>| {
        cp(u32::from_str_radix(&c[1], 16).ok())
    });
    let t = DEC.replace_all(&t, |c: &regex::Captures<'_>| cp(c[1].parse().ok()));
    t.replace("&rsquo;", "'")
        .replace("&lsquo;", "'")
        .replace("&rdquo;", "\"")
        .replace("&ldquo;", "\"")
        .replace("&quot;", "\"")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "-")
        .replace("&ndash;", "-")
        .replace("&hellip;", "...")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
fn text_of(html: &str, re: &Regex) -> Vec<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("re"));
    re.captures_iter(html)
        .map(|m| {
            WS.replace_all(&unescape_html(&TAG.replace_all(&m[1], " ")), " ")
                .trim()
                .to_owned()
        })
        .filter(|s| !s.is_empty())
        .collect()
}
/// The site's title, name, theme color, description, picture and top headings (free, no AI).
pub fn site_facts(html: &str, url: &str) -> Value {
    static TITLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<title[^>]*>([\s\S]*?)</title>").expect("re"));
    static HEADS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<h[12][^>]*>([\s\S]*?)</h[12]>").expect("re"));
    static THEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[0-9a-fA-F]{6}$").expect("re"));
    let meta = |name: &str| -> Option<String> {
        let r = Regex::new(&format!(
            r#"(?i)<meta[^>]+(?:name|property)=["']{}["'][^>]+content=["']([^"']+)"#,
            regex::escape(name)
        ))
        .ok()?;
        r.captures(html).map(|c| c[1].to_owned())
    };
    let name = clip_s(
        &meta("og:site_name")
            .or_else(|| meta("application-name"))
            .unwrap_or_default(),
        80,
    );
    let theme = meta("theme-color").filter(|t| THEME.is_match(t));
    let description = clip_s(
        &unescape_html(
            &meta("description")
                .or_else(|| meta("og:description"))
                .unwrap_or_default(),
        ),
        400,
    );
    json!({
        "url": url,
        "title": clip_s(text_of(html, &TITLE).first().map_or("", String::as_str), 200),
        "name": opt(name),
        "theme_color": theme,
        "description": opt(description),
        "picture": meta("og:image"),
        "headings": text_of(html, &HEADS).into_iter().take(12).map(|h| clip_s(&h, 160)).collect::<Vec<_>>(),
    })
}
fn ad_of_meta(a: &Value) -> Value {
    let s = &a["snapshot"];
    json!({
        "platform": "meta",
        "advertiser": nn(&a["page_name"], &s["page_name"]),
        "headline": clip(nn(&s["title"], &s["cards"][0]["title"]), 160),
        "body": clip(nn(&s["body"]["text"], &s["cards"][0]["body"]), 500),
        "cta": s["cta_text"],
        "picture": nn(&s["cards"][0]["resized_image_url"], &s["images"][0]["resized_image_url"]),
        "started": a["start_date_string"],
        "url": a["url"],
    })
}
fn ad_of_linkedin(a: &Value) -> Value {
    json!({
        "platform": "linkedin",
        "advertiser": nn(&a["advertiser"], &a["poster"]),
        "headline": clip(&a["headline"], 160),
        "body": clip(&a["description"], 500),
        "cta": null,
        "picture": a["image"],
        "started": null,
        "url": a["url"],
        "format": a["adType"],
    })
}

/// The site's brand colors when it doesn't declare one: the most used non-grey colors in its own CSS (free, no AI).
pub fn css_colors(css: &[String], max: usize) -> Vec<String> {
    static HEXC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b").expect("re"));
    let mut n: Vec<(String, usize)> = vec![];
    for c in css {
        for m in HEXC.captures_iter(c) {
            let mut h = m[1].to_lowercase();
            if h.len() == 3 {
                h = h.chars().flat_map(|x| [x, x]).collect();
            }
            let p = |i: usize| i64::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
            let (r, g, b) = (p(0), p(2), p(4));
            if r.max(g).max(b) - r.min(g).min(b) < 40 {
                continue;
            }
            let k = format!("#{h}");
            match n.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 += 1,
                None => n.push((k, 1)),
            }
        }
    }
    let mut keep: Vec<(String, usize)> = n.into_iter().filter(|x| x.1 >= 3).collect();
    keep.sort_by_key(|x| std::cmp::Reverse(x.1));
    keep.into_iter().take(max).map(|x| x.0).collect()
}

const DISTILL: &str = r##"You are the marketer's own assistant. Below is research gathered for an ad campaign: the website, the brand, what buyers say on Reddit, and the live ads of the brand and its competitors (JSON).
Reply with ONLY a JSON object: {"pains":[{"text","quote","source_url","source"}],"outcomes":[...],"objections":[...],"style_guide":{"colors":["#hex"],"fonts":{"head","body"},"imagery","voice","do":[],"dont":[]},"ideas":[{"headline","sub","cta","picture_idea","hook","answers","gap"}]}
Rules: quotes must be copied word for word from the research (or left out); 3-8 of each finding; exactly IDEAS ideas; headlines under 9 words, plain, no exclamation marks; each idea answers one pain in the buyers' words and says what competitors' ads don't; never invent numbers, customers or logos; hook is one of question, number, proof, customer story, before/after, bold claim, offer."##;

/// Stand-in findings from the research itself, so the flow runs without an AI (WRITER=mock).
pub fn mock_findings(ev: &Value, n: usize) -> Value {
    let posts = ev["reddit"].as_array().cloned().unwrap_or_default();
    let heads: Vec<String> = ev["site"]["headings"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|h| h.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let name = ev["brand"]["name"].as_str().unwrap_or("the brand");
    let ideas_from = if heads.is_empty() {
        vec![format!("Why teams pick {name}")]
    } else {
        heads.clone()
    };
    let sub = ev["site"]["description"].as_str().map(|d| slice16(d, 120));
    let hooks = ["before/after", "question", "number", "bold claim", "offer"];
    json!({
        "pains": posts.iter().take(3).map(|p| json!({ "text": p["title"], "quote": p["title"], "source_url": p["url"], "source": "reddit" })).collect::<Vec<_>>(),
        "outcomes": heads.iter().take(2).map(|h| json!({ "text": h })).collect::<Vec<_>>(),
        "style_guide": { "colors": nn(&ev["brand"]["colors"], &json!([])), "fonts": nn(&ev["brand"]["fonts"], &json!({})), "imagery": "Clean product shots on a plain background", "voice": "Plain and direct", "do": ["one idea per ad"], "dont": ["stock photos of handshakes"] },
        "ideas": ideas_from.iter().take(n.max(1)).enumerate().map(|(i, h)| json!({ "headline": slice16(h, 60), "sub": sub, "cta": "See how", "picture_idea": format!("A simple scene that shows: {h}"), "hook": hooks[i % 5] })).collect::<Vec<_>>(),
    })
}

/// Rows of a query as a JSON array, in the query's order.
async fn rows(db: &PgPool, sql: &str, binds: Vec<Value>) -> R<Vec<Value>> {
    let wrapped = format!(
        "select coalesce(jsonb_agg(to_jsonb(t) order by t.__n), '[]'::jsonb) from (select x.*, row_number() over () as __n from ({sql}) x) t"
    );
    let mut q = sqlx::query_scalar::<_, Value>(&wrapped);
    for b in binds {
        q = q.bind(b);
    }
    let v = q.fetch_one(db).await?;
    Ok(v.as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut r| {
            if let Some(o) = r.as_object_mut() {
                o.remove("__n");
            }
            r
        })
        .collect())
}
fn txt(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}

#[derive(Debug, Clone, Default)]
pub struct ResearchIn {
    pub url: String,
    pub competitors: Vec<String>,
    pub topics: Vec<String>,
}
#[derive(Debug, Clone, Default)]
pub struct MakeText {
    pub headline: String,
    pub sub: Option<String>,
    pub cta: Option<String>,
    pub brief: String,
}
#[derive(Debug, Clone, Default)]
pub struct MakeIn {
    pub concept_ids: Vec<String>,
    pub text: Option<MakeText>,
    pub sizes: Vec<String>,
    pub versions: Option<i64>,
    pub ref_key: Option<String>,
    /// "Add company name" (asked in the form): stamped on the finished pictures.
    pub show_name: bool,
}
#[derive(Debug, Clone, Copy)]
pub struct Box01 {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
#[derive(Debug, Clone, Default)]
pub struct CreativeFilter {
    pub status: Option<String>,
    pub concept_id: Option<String>,
    pub parent_id: Option<String>,
    pub limit: Option<i64>,
}

impl Ads {
    pub fn from_env(db: PgPool) -> Self {
        let credits = std::env::var("CREDIT_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Self {
            db,
            files: Store::from_env(),
            ports: Arc::new(Live::from_env()),
            credits,
            checks: std::env::var("AD_CHECKS").as_deref() != Ok("off"),
        }
    }

    /// The hold an interrupted run left, when still open (its paid requests are already part of it), else a new one.
    async fn hold_again(
        &self,
        left: Option<&str>,
        company: &str,
        user: &str,
        action: &str,
        reference: &str,
    ) -> R<String> {
        if let Some(h) = left
            && gtm_engine::spend::take_over(&self.db, company, h).await
        {
            return Ok(h.to_owned());
        }
        self.hold(company, user, action, reference).await
    }
    async fn hold(&self, company: &str, user: &str, action: &str, reference: &str) -> R<String> {
        let r = ledger::reserve(
            &self.db,
            Reserve {
                company,
                user,
                agent: "creatives",
                action_key: action,
                units: 1.,
                reference,
                credits: None,
                why: "",
            },
            self.credits,
        )
        .await?;
        Ok(r.id.to_string())
    }
    async fn settle(&self, hold: &str, usd: f64) {
        let _ = ledger::settle(&self.db, hold, usd, None, None, None, self.credits).await;
    }
    /// The hold an interrupted run left, taken over when still open; given back when this run isn't live.
    async fn left_open(
        &self,
        company: &str,
        c: Option<&crate::durable::Ctx>,
        live: bool,
    ) -> Option<String> {
        let c = c.filter(|c| c.resumed)?;
        let h = c.progress()["hold"].as_str()?.to_owned();
        if !gtm_engine::spend::take_over(&self.db, company, &h).await {
            return None;
        }
        if !live {
            self.refund(&h).await;
            return None;
        }
        Some(h)
    }
    async fn refund(&self, hold: &str) {
        let _ = ledger::refund(&self.db, hold).await;
    }

    // ---- 1. research -----------------------------------------------------------------------------------------------
    /// Gather the research for a website. Charged as one "Ad research" (about $0.02 of data).
    pub async fn research(&self, company: &str, user: &str, who: &str, a: &ResearchIn) -> R<Value> {
        let site = normalize_site_url(&a.url).map_err(EngineError::new)?;
        let own = brand_of(&self.db, company).await;
        let search: Value = sqlx::query_scalar(
            "select doc from company_state where company_id = $1 and key = 'search'",
        )
        .bind(company)
        .fetch_optional(&self.db)
        .await?
        .unwrap_or(Value::Null);
        // The company's own site uses its saved brand; any other site (a client, a new product) gets its brand there.
        static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
        static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*$").expect("re"));
        let own_site = txt(&search["context"]["site"]).to_lowercase();
        let own_site = if search["context"]["site"].is_null() {
            String::new()
        } else {
            own_site
        };
        let own_site = SCHEME.replace(&own_site, "");
        let own_site = PATH
            .replace(own_site.strip_prefix("www.").unwrap_or(&own_site), "")
            .into_owned();
        let is_own = !own_site.is_empty()
            && site.domain.strip_prefix("www.").unwrap_or(&site.domain) == own_site;
        let rivals: Vec<String> = if a.competitors.is_empty() {
            search["competitors"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter(|c| c["on"] != json!(false))
                .map(|c| clip(js_or(&c["name"], &c["domain"]), 80))
                .filter(|c| !c.is_empty())
                .take(3)
                .collect()
        } else {
            a.competitors
                .iter()
                .map(|c| clip_s(c, 80))
                .filter(|c| !c.is_empty())
                .take(3)
                .collect()
        };
        let id: uuid::Uuid = sqlx::query_scalar("insert into ad_research (company_id, url, brand_name, competitors, created_by) values ($1::uuid,$2,$3,$4,$5) returning id")
            .bind(company)
            .bind(&site.origin)
            .bind(&own.name)
            .bind(&rivals)
            .bind(who)
            .fetch_one(&self.db)
            .await?;
        let id = id.to_string();
        let hold = self
            .hold(company, user, "creatives.ad_research", &format!("adr:{id}"))
            .await?;
        match self
            .gather(company, &id, &site, is_own, own, &rivals, &a.topics)
            .await
        {
            Ok((evidence, usd)) => {
                sqlx::query("update ad_research set status = 'ready', evidence = $2, cost_usd = $3, done_at = now() where id = $1::uuid").bind(&id).bind(&evidence).bind(usd).execute(&self.db).await?;
                self.settle(&hold, usd).await;
                Ok(json!({ "id": id, "status": "ready", "evidence": evidence, "cost_usd": usd }))
            }
            Err(e) => {
                self.refund(&hold).await;
                sqlx::query("update ad_research set status = 'failed', error = $2, done_at = now() where id = $1::uuid").bind(&id).bind(clip_s(&e.message, 300)).execute(&self.db).await?;
                Err(e)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn gather(
        &self,
        company: &str,
        id: &str,
        site: &crate::site::read::Site,
        is_own: bool,
        own: super::brand::Brand,
        rivals: &[String],
        topics_in: &[String],
    ) -> R<(Value, f64)> {
        static TITLE_SEP: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\s[|·–—-]\s").expect("re"));
        static TOPIC_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[|·–—-]").expect("re"));
        let page = self.ports.home(&site.origin, &site.domain).await;
        let facts = match &page {
            Some(p) => site_facts(&p.html, &p.url),
            None => {
                json!({ "url": site.origin, "title": "", "name": null, "theme_color": null, "description": "", "picture": null, "headings": [] })
            }
        };
        let mut brand = json!({ "name": own.name, "colors": own.colors, "fonts": own.fonts, "logo": own.logo_url });
        if !is_own {
            let style = if page.is_some() {
                self.ports.style(&site.origin, &site.domain).await
            } else {
                None
            };
            let title = facts["title"].as_str().unwrap_or("");
            let name = facts["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    TITLE_SEP
                        .split(title)
                        .next()
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or_else(|| {
                    site.domain
                        .strip_prefix("www.")
                        .unwrap_or(&site.domain)
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .to_owned()
                });
            let colors: Vec<String> = match facts["theme_color"].as_str() {
                Some(t) => vec![t.to_owned()],
                None => {
                    let mut all = vec![page.as_ref().map(|p| p.html.clone()).unwrap_or_default()];
                    all.extend(page.as_ref().map(|p| p.css.clone()).unwrap_or_default());
                    css_colors(&all, 3)
                }
            };
            brand = json!({
                "name": clip_s(&name, 60),
                "colors": colors,
                "fonts": style.as_ref().and_then(|s| s.fonts.as_ref()).map_or_else(|| json!(own.fonts), |f| json!(f)),
                "logo": style.as_ref().and_then(|s| s.logos.light.clone()),
            });
            sqlx::query("update ad_research set brand_name = $2 where id = $1::uuid")
                .bind(id)
                .bind(brand["name"].as_str())
                .execute(&self.db)
                .await?;
        }
        let title = facts["title"].as_str().unwrap_or("");
        let mut topics: Vec<String> = if topics_in.is_empty() {
            let mut t = vec![TOPIC_SEP.split(title).next().unwrap_or("").to_owned()];
            t.extend(
                facts["headings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(1)
                    .filter_map(|h| h.as_str().map(str::to_owned)),
            );
            t
        } else {
            topics_in.to_vec()
        }
        .into_iter()
        .map(|t| clip_s(&t, 80))
        .filter(|t| t.encode_utf16().count() > 3)
        .take(3)
        .collect();
        let bname = brand["name"].as_str().unwrap_or("").to_owned();
        if topics.is_empty() {
            topics.push(bname.clone());
        }
        let ev_brand = json!({ "name": bname, "colors": brand["colors"], "fonts": brand["fonts"], "logo": brand["logo"], "own": is_own });

        let usd = std::sync::Mutex::new(0f64);
        let get = |ep: &'static str, q: Vec<(&'static str, String)>, key: String| {
            let usd = &usd;
            async move {
                let q: BTreeMap<String, String> =
                    q.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
                let k = format!("adr:{id}:{key}");
                match self.ports.data(ep, q, company, &k).await {
                    Ok((b, c)) => {
                        *usd.lock().expect("usd") += c;
                        b
                    }
                    Err(_) => Value::Null,
                }
            }
        };
        const REDDIT: &str = "scrapecreators.reddit.search.posts";
        const FB: &str = "scrapecreators.x.v1-facebook-adlibrary-company-ads";
        const LI: &str = "scrapecreators.x.v1-linkedin-ads-search";
        let reddit = futures::future::join_all(topics.iter().enumerate().map(|(i, t)| {
            get(
                REDDIT,
                vec![
                    ("query", t.clone()),
                    ("sort", "relevance".into()),
                    ("timeframe", "year".into()),
                    ("trim", "true".into()),
                ],
                format!("rd{i}"),
            )
        }));
        let brand_meta = get(
            FB,
            vec![
                ("companyName", bname.clone()),
                ("status", "ACTIVE".into()),
                ("trim", "true".into()),
            ],
            "mb".into(),
        );
        let brand_li = get(LI, vec![("company", bname.clone())], "lb".into());
        let rival_ads = futures::future::join_all(rivals.iter().enumerate().flat_map(|(i, r)| {
            [
                get(
                    FB,
                    vec![
                        ("companyName", r.clone()),
                        ("status", "ACTIVE".into()),
                        ("trim", "true".into()),
                    ],
                    format!("mc{i}"),
                ),
                get(LI, vec![("company", r.clone())], format!("lc{i}")),
            ]
        }));
        let (reddit, brand_meta, brand_li, rival_ads) =
            tokio::join!(reddit, brand_meta, brand_li, rival_ads);
        let posts: Vec<Value> = reddit
            .iter()
            .flat_map(|b| b["posts"].as_array().cloned().unwrap_or_default())
            .take(30)
            .map(|p| {
                let url = if p["url"].is_null() { p["permalink"].as_str().filter(|s| !s.is_empty()).map(|l| format!("https://www.reddit.com{l}")).map_or(Value::Null, Value::from) } else { p["url"].clone() };
                json!({ "title": clip(&p["title"], 200), "text": clip(&p["selftext"], 500), "subreddit": p["subreddit"], "score": p["score"], "comments": p["num_comments"], "url": url, "date": p["created_at_iso"] })
            })
            .collect();
        let ads = |m: &Value, l: &Value| -> Vec<Value> {
            let mut out: Vec<Value> = m["results"]
                .as_array()
                .into_iter()
                .flatten()
                .take(8)
                .map(ad_of_meta)
                .collect();
            out.extend(
                l["ads"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(8)
                    .map(ad_of_linkedin),
            );
            out
        };
        let evidence = json!({
            "site": facts,
            "brand": ev_brand,
            "topics": topics,
            "reddit": posts,
            "ads": {
                "brand": ads(&brand_meta, &brand_li),
                "competitors": rivals.iter().enumerate().map(|(i, r)| json!({ "name": r, "ads": ads(&rival_ads[i * 2], &rival_ads[i * 2 + 1]) })).collect::<Vec<_>>(),
            },
        });
        let total = *usd.lock().expect("usd");
        Ok((evidence, total))
    }

    /// Past research passes, newest first, with how many ideas each has and how many are approved.
    pub async fn research_list(&self, company: &str) -> R<Vec<Value>> {
        rows(
            &self.db,
            "select r.id, r.url, r.brand_name, r.competitors, r.status, r.created_at, (r.evidence->'brand'->>'own')::boolean as own, r.evidence->'site'->>'picture' as picture,
              (select count(*)::int from ad_concepts c where c.research_id = r.id) as ideas,
              (select count(*)::int from ad_concepts c where c.research_id = r.id and c.status in ('approved','made')) as approved,
              (select count(*)::int from voc_items v where v.research_id = r.id) as findings
             from ad_research r where r.company_id = ($1#>>'{}')::uuid order by r.created_at desc limit 20",
            vec![json!(company)],
        )
        .await
    }

    pub async fn get_research(&self, company: &str, id: &str) -> R<Value> {
        let found = rows(&self.db, "select id, url, status, competitors, evidence, cost_usd::float8 as cost_usd, created_at from ad_research where id::text = ($1#>>'{}') and company_id::text = ($2#>>'{}')", vec![json!(id), json!(company)]).await?;
        let Some(r) = found.into_iter().next() else {
            return Err(EngineError::not_found("No such research"));
        };
        let voc = rows(&self.db, "select kind, text, quote, source_url, source from voc_items where research_id::text = ($1#>>'{}') order by kind, created_at", vec![json!(id)]).await?;
        let ideas = rows(&self.db, "select id, headline, sub, cta, picture_idea, hook, answers, gap, status from ad_concepts where research_id::text = ($1#>>'{}') order by created_at", vec![json!(id)]).await?;
        Ok(
            json!({ "id": r["id"], "url": r["url"], "status": r["status"], "competitors": r["competitors"], "evidence": r["evidence"], "cost_usd": r["cost_usd"], "findings": voc, "ideas": ideas, "created_at": r["created_at"] }),
        )
    }

    // ---- 2. findings -----------------------------------------------------------------------------------------------
    /// Save what the AI concluded from a research pass. Quotes must come from the research (no invented ones).
    pub async fn save_findings(
        &self,
        company: &str,
        research_id: &str,
        f: &Value,
        written_by: &str,
    ) -> R<Value> {
        let ev: Option<Value> = sqlx::query_scalar("select evidence from ad_research where id::text = $1 and company_id::text = $2 and status = 'ready'").bind(research_id).bind(company).fetch_optional(&self.db).await?;
        let Some(ev) = ev else {
            return Err(EngineError::new(
                "Run the research first (it must be ready)",
            ));
        };
        let corpus = ev.to_string().to_lowercase();
        let mut kept = Map::new();
        let mut dropped = 0;
        for kind in ["pains", "outcomes", "objections"] {
            let mut n = 0;
            for x in f[kind].as_array().into_iter().flatten().take(15) {
                let text = clip(&x["text"], 300);
                if text.is_empty() {
                    continue;
                }
                let mut quote = Some(clip(&x["quote"], 400)).filter(|q| !q.is_empty());
                // A quote has to appear in what was gathered; otherwise it's kept as a finding without a quote.
                if let Some(q) = &quote
                    && !corpus.contains(&slice16(&q.to_lowercase(), 60))
                {
                    quote = None;
                    dropped += 1;
                }
                let has = quote.is_some();
                sqlx::query("insert into voc_items (company_id, research_id, kind, text, quote, source_url, source) values ($1::uuid,$2::uuid,$3,$4,$5,$6,$7)")
                    .bind(company)
                    .bind(research_id)
                    .bind(&kind[..kind.len() - 1])
                    .bind(&text)
                    .bind(&quote)
                    .bind(has.then(|| clip(&x["source_url"], 500)).filter(|s| !s.is_empty()))
                    .bind(has.then(|| clip(&x["source"], 20)).filter(|s| !s.is_empty()))
                    .execute(&self.db)
                    .await?;
                n += 1;
            }
            kept.insert(kind.into(), json!(n));
        }
        kept.insert("dropped_quotes".into(), json!(dropped));
        let mut version = Value::Null;
        let g = &f["style_guide"];
        if !g.is_null() {
            static HEX6: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^#[0-9a-fA-F]{6}$").expect("re"));
            let list = |v: &Value| {
                v.as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| clip(x, 160))
                    .take(10)
                    .collect::<Vec<_>>()
            };
            let guide = json!({
                "colors": g["colors"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|c| HEX6.is_match(c)).take(8).collect::<Vec<_>>(),
                "fonts": { "head": clip(&g["fonts"]["head"], 60), "body": clip(&g["fonts"]["body"], 60) },
                "imagery": clip(&g["imagery"], 600),
                "voice": clip(&g["voice"], 400),
                "do": list(&g["do"]),
                "dont": list(&g["dont"]),
            });
            let v: i32 = sqlx::query_scalar(
                "insert into brand_style_guides (company_id, version, guide, research_id, written_by)
                 values ($1::uuid, coalesce((select max(version) from brand_style_guides where company_id = $1::uuid), 0) + 1, $2, $3::uuid, $4) returning version",
            )
            .bind(company)
            .bind(&guide)
            .bind(research_id)
            .bind(written_by)
            .fetch_one(&self.db)
            .await?;
            version = json!(v);
        }
        let mut ids = vec![];
        for x in f["ideas"].as_array().into_iter().flatten().take(30) {
            let (headline, pic) = (clip(&x["headline"], 90), clip(&x["picture_idea"], 600));
            if headline.is_empty() || pic.is_empty() {
                continue;
            }
            let id: uuid::Uuid = sqlx::query_scalar("insert into ad_concepts (company_id, research_id, headline, sub, cta, picture_idea, hook, answers, gap, written_by) values ($1::uuid,$2::uuid,$3,$4,$5,$6,$7,$8,$9,$10) returning id")
                .bind(company)
                .bind(research_id)
                .bind(&headline)
                .bind(opt(clip(&x["sub"], 140)).as_str())
                .bind(opt(clip(&x["cta"], 30)).as_str())
                .bind(&pic)
                .bind(opt(clip(&x["hook"], 40)).as_str())
                .bind(opt(clip(&x["answers"], 300)).as_str())
                .bind(opt(clip(&x["gap"], 300)).as_str())
                .bind(written_by)
                .fetch_one(&self.db)
                .await?;
            ids.push(id.to_string());
        }
        Ok(
            json!({ "saved": kept, "style_guide_version": version, "idea_ids": ids, "next": "Show the person the ideas; ask the person to approve the ones to make (ad_ask_approval: they approve on their Home), then ad_make with the approved ones." }),
        )
    }

    pub async fn style_guide(&self, company: &str) -> R<Value> {
        let r = rows(&self.db, "select version, guide, created_at from brand_style_guides where company_id::text = ($1#>>'{}') order by version desc limit 1", vec![json!(company)]).await?;
        Ok(r.into_iter().next().map_or(Value::Null, |r| {
            let mut o = Map::new();
            o.insert("version".into(), r["version"].clone());
            if let Some(g) = r["guide"].as_object() {
                o.extend(g.clone());
            }
            o.insert("at".into(), r["created_at"].clone());
            Value::Object(o)
        }))
    }

    /// In the app: the customer's AI writes the findings and ideas from the research.
    pub async fn distill(
        &self,
        company: &str,
        user: &str,
        research_id: &str,
        ideas: usize,
    ) -> R<Value> {
        let r = self.get_research(company, research_id).await?;
        if r["status"] != "ready" {
            return Err(EngineError::new("The research isn't ready yet"));
        }
        let prompt = format!(
            "{}\n\nRESEARCH:\n{}",
            DISTILL.replace("IDEAS", &ideas.clamp(1, 30).to_string()),
            slice16(&r["evidence"].to_string(), 60_000)
        );
        let Some(text) = self
            .ports
            .write(user, company, &prompt)
            .await
            .map_err(EngineError::new)?
        else {
            return self
                .save_findings(
                    company,
                    research_id,
                    &mock_findings(&r["evidence"], ideas),
                    "stand-in",
                )
                .await;
        };
        let parsed = match (text.find('{'), text.rfind('}')) {
            (Some(a), Some(b)) if b > a => serde_json::from_str::<Value>(&text[a..=b]).ok(),
            _ => None,
        };
        let Some(json) = parsed else {
            return Err(EngineError::new(
                "Your AI's answer couldn't be read · try again",
            ));
        };
        self.save_findings(company, research_id, &json, "your AI")
            .await
    }

    // ---- 3. the plan review ----------------------------------------------------------------------------------------
    pub async fn ideas(&self, company: &str, status: Option<&str>) -> R<Vec<Value>> {
        let base = "select id, research_id, headline, sub, cta, picture_idea, hook, answers, gap, status, written_by, created_at from ad_concepts where company_id::text = ($1#>>'{}')";
        match status {
            Some(s) => {
                rows(
                    &self.db,
                    &format!(
                        "{base} and status = ($2#>>'{{}}') order by created_at desc limit 100"
                    ),
                    vec![json!(company), json!(s)],
                )
                .await
            }
            None => {
                rows(
                    &self.db,
                    &format!("{base} order by created_at desc limit 100"),
                    vec![json!(company)],
                )
                .await
            }
        }
    }
    pub async fn decide_ideas(&self, company: &str, ids: &[String], approve: bool) -> R<Value> {
        let n = sqlx::query("update ad_concepts set status = $3 where company_id::text = $1 and id::text = any($2) and status in ('proposed','approved','skipped')")
            .bind(company)
            .bind(ids)
            .bind(if approve { "approved" } else { "skipped" })
            .execute(&self.db)
            .await?
            .rows_affected();
        Ok(json!({ "changed": n }))
    }

    // ---- 4. pictures -----------------------------------------------------------------------------------------------
    /// The brand and style guide a picture follows: from the research its idea came from when that was another site;
    /// else the company's own brand and latest style guide.
    async fn brand_for(&self, company: &str, concept: Option<&str>) -> R<(BrandLook, Value)> {
        let own = brand_of(&self.db, company).await;
        let r: Option<(Value, uuid::Uuid)> = match concept {
            Some(c) => sqlx::query_as("select coalesce(r.evidence->'brand', 'null'::jsonb), r.id from ad_concepts c join ad_research r on r.id = c.research_id where c.company_id::text = $1 and c.id::text = $2")
                .bind(company)
                .bind(c)
                .fetch_optional(&self.db)
                .await?,
            None => None,
        };
        let guide = match &r {
            Some((b, rid)) => {
                let g: Option<Value> = sqlx::query_scalar("select guide from brand_style_guides where company_id::text = $1 and research_id = $2 order by version desc limit 1").bind(company).bind(rid).fetch_optional(&self.db).await?;
                match g {
                    Some(g) => g,
                    None if b["own"] == json!(false) => Value::Null,
                    None => self.style_guide(company).await?,
                }
            }
            None => self.style_guide(company).await?,
        };
        let brand = match &r {
            Some((b, _))
                if b["name"].as_str().is_some_and(|n| !n.is_empty())
                    && b["own"] == json!(false) =>
            {
                BrandLook {
                    name: b["name"].as_str().unwrap_or("").into(),
                    colors: serde_json::from_value(b["colors"].clone()).unwrap_or_default(),
                    fonts: if b["fonts"]["head"].as_str().is_some_and(|h| !h.is_empty()) {
                        serde_json::from_value(b["fonts"].clone()).unwrap_or_default()
                    } else {
                        own.fonts.clone()
                    },
                    tone: None,
                }
            }
            _ => own.look(),
        };
        Ok((brand, guide))
    }

    async fn bytes_of(&self, key: &str) -> R<Vec<u8>> {
        self.files
            .read(key)
            .await
            .ok_or_else(|| EngineError::new("The picture couldn't be read"))
    }

    /// Spelling: the words drawn must be the words meant. Node reads the letters with Tesseract; this server has no
    /// OCR reader yet, so the check reports that it didn't run.
    fn spelling(&self, _img: &[u8], _words: &[String]) -> Value {
        if !self.checks {
            return json!({ "ok": null, "note": "not checked" });
        }
        json!({ "ok": null, "note": "check didn't run: no text reader on this server yet" })
    }

    /// Make pictures for approved ideas (or plain text), each size × versions. Returns the creatives at once (status
    /// making); they fill in within a minute or two.
    pub async fn make(&self, company: &str, user: &str, who: &str, m: &MakeIn) -> R<Value> {
        let mut sizes: Vec<&'static Size> = vec![];
        for s in &m.sizes {
            if let Some(z) = make::size(s)
                && !sizes.iter().any(|x| x.id == z.id)
            {
                sizes.push(z);
            }
        }
        if sizes.is_empty() {
            return Err(EngineError::new("Pick at least one size"));
        }
        let n = m.versions.unwrap_or(1).clamp(1, 4) as usize;
        let (brand, guide) = self
            .brand_for(company, m.concept_ids.first().map(String::as_str))
            .await?;
        let gs = |k: &str| {
            guide[k]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let tone = [gs("voice"), gs("imagery").map(|i| format!("Imagery: {i}"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        let guide_colors: Vec<String> =
            serde_json::from_value(guide["colors"].clone()).unwrap_or_default();
        let look = BrandLook {
            name: brand.name.clone(),
            colors: if guide_colors.is_empty() {
                brand.colors.clone()
            } else {
                guide_colors
            },
            fonts: Fonts {
                head: guide["fonts"]["head"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map_or(brand.fonts.head.clone(), str::to_owned),
                body: guide["fonts"]["body"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map_or(brand.fonts.body.clone(), str::to_owned),
            },
            tone: (!tone.is_empty()).then_some(tone),
        };
        let base = |size: &'static Size,
                    headline: String,
                    sub: Option<String>,
                    cta: Option<String>,
                    brief: String| AdIn {
            company: company.into(),
            size,
            headline,
            sub,
            cta,
            brief,
            brand: look.clone(),
            ref_key: m.ref_key.clone(),
            show_name: m.show_name,
        };
        let mut jobs: Vec<(Option<Value>, AdIn)> = vec![];
        if !m.concept_ids.is_empty() {
            let cs = rows(&self.db, "select * from ad_concepts where company_id::text = ($1#>>'{}') and id::text in (select jsonb_array_elements_text($2))", vec![json!(company), json!(m.concept_ids)]).await?;
            if cs.len() != m.concept_ids.len() {
                return Err(EngineError::new(
                    "Some of those ideas aren't this company's",
                ));
            }
            if let Some(c) = cs
                .iter()
                .find(|c| c["status"] != "approved" && c["status"] != "made")
            {
                return Err(EngineError::new(format!(
                    "Approve the idea first: “{}” (ask the person with ad_ask_approval)",
                    c["headline"].as_str().unwrap_or("")
                )));
            }
            let dont: Vec<String> =
                serde_json::from_value(guide["dont"].clone()).unwrap_or_default();
            for c in &cs {
                for size in &sizes {
                    let brief = [
                        c["picture_idea"].as_str().unwrap_or("").to_owned(),
                        if dont.is_empty() {
                            String::new()
                        } else {
                            format!("Avoid: {}", dont.join("; "))
                        },
                    ]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                    let s = |k: &str| c[k].as_str().map(str::to_owned);
                    jobs.push((
                        Some(c.clone()),
                        base(
                            size,
                            s("headline").unwrap_or_default(),
                            s("sub"),
                            s("cta"),
                            brief,
                        ),
                    ));
                }
            }
        } else if let Some(t) = m
            .text
            .as_ref()
            .filter(|t| !t.headline.is_empty() && !t.brief.is_empty())
        {
            for size in &sizes {
                let o = |v: &Option<String>, n: usize| {
                    v.as_deref().map(|x| clip_s(x, n)).filter(|x| !x.is_empty())
                };
                jobs.push((
                    None,
                    base(
                        size,
                        clip_s(&t.headline, 90),
                        o(&t.sub, 140),
                        o(&t.cta, 30),
                        clip_s(&t.brief, 600),
                    ),
                ));
            }
        } else {
            return Err(EngineError::new(
                "Give approved idea ids, or a headline and what the ad is about",
            ));
        }
        let live = self.ports.live(company);
        if !live && crate::outbound::wf::app_live() {
            return Err(EngineError::new(gtm_providers::NEED_DATA_KEY));
        }
        // What the record says it looked at (a link, or the file's name on a person's own computer).
        let ref_url = if live {
            m.ref_key
                .as_deref()
                .map(|k| self.files.signed_url(k).unwrap_or_else(|| k.to_owned()))
        } else {
            None
        };
        let mut made = vec![];
        for (concept, a) in &jobs {
            for v in 0..n {
                let job_id = format!(
                    "eng{}{}",
                    base36(chrono::Utc::now().timestamp_millis() as u64),
                    &uuid::Uuid::new_v4().simple().to_string()[..4]
                );
                let mut req = make::ad_request(a, ref_url.as_deref(), v);
                req["show_name"] = json!(a.show_name);
                let concept_id = concept
                    .as_ref()
                    .and_then(|c| c["id"].as_str())
                    .map(str::to_owned);
                let id: uuid::Uuid = sqlx::query_scalar("insert into creatives (company_id, concept_id, size, request, status, job_id, created_by, tags) values ($1::uuid,$2::uuid,$3,$4,'making',$5,$6,$7) returning id")
                    .bind(company)
                    .bind(&concept_id)
                    .bind(a.size.id)
                    .bind(&req)
                    .bind(&job_id)
                    .bind(who)
                    .bind(json!({ "hook": concept.as_ref().map_or(Value::Null, |c| c["hook"].clone()) }))
                    .fetch_one(&self.db)
                    .await?;
                made.push(json!({ "id": id.to_string(), "size": a.size.id, "concept_id": concept_id, "status": "making" }));
                self.render_later(
                    &id.to_string(),
                    a,
                    if live { m.ref_key.clone() } else { None },
                    v,
                    &job_id,
                    live,
                    user,
                )
                .await?;
            }
        }
        if !m.concept_ids.is_empty() {
            sqlx::query("update ad_concepts set status = 'made' where company_id::text = $1 and id::text = any($2)").bind(company).bind(&m.concept_ids).execute(&self.db).await?;
        }
        Ok(
            json!({ "creatives": made, "note": if live { "Making now · about a minute each; creative_get shows each one." } else { "Sample pictures (live data isn't connected)." } }),
        )
    }

    /// Making a picture is a durable job (kind `creative_render`, id = the creative's id), so a restart mid-way
    /// carries it on instead of "Stopped by a restart".
    #[allow(clippy::too_many_arguments)]
    async fn render_later(
        &self,
        creative: &str,
        a: &AdIn,
        ref_key: Option<String>,
        v: usize,
        job_id: &str,
        live: bool,
        user: &str,
    ) -> R<()> {
        let input = json!({ "creativeId": creative, "a": a.to_json(), "refKey": ref_key, "v": v, "jobId": job_id, "live": live, "userId": user });
        crate::durable::start(
            &self.db,
            "creative_render",
            &a.company,
            input,
            json!({}),
            Some(creative.to_owned()),
            render_runner(self.clone()),
        )
        .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn render(
        &self,
        creative: &str,
        a: AdIn,
        ref_key: Option<String>,
        v: usize,
        job_id: &str,
        live: bool,
        user: &str,
        keep: Option<&crate::durable::Ctx>,
    ) {
        // A big set is made 24 at a time; the rest wait here, before anything is held or paid for.
        let _turn = MAKING.acquire().await;
        let left = self.left_open(&a.company, keep, live).await;
        let mut hold = left.clone();
        let r: R<()> = async {
            if live {
                let h = self.hold_again(left.as_deref(), &a.company, user, "creatives.ad_image", &format!("cr:{creative}")).await?;
                // Kept with the job, so a run cut off by a restart carries on under it.
                if let Some(c) = keep {
                    c.save(json!({ "hold": h })).await;
                }
                hold = Some(h);
            }
            let key = format!("{}{job_id}-{v}.jpg", make::ad_prefix(&a.company));
            let out = if live {
                let ref_url = match &ref_key {
                    Some(k) => Some(crate::pic_ref::link(&self.files, k).await.map_err(EngineError::new)?),
                    None => None,
                };
                let mut body = make::ad_request(&a, ref_url.as_deref(), v);
                body.as_object_mut().map(|o| o.remove("endpoint"));
                let raw = self.ports.picture(&a.company, body, &format!("ad-img:{job_id}:{v}")).await.map_err(EngineError::new)?;
                make::fit_to(&raw, a.size).map_err(EngineError::new)?
            } else if crate::outbound::wf::app_live() {
                // A live app never makes a stand-in picture: it says a key is needed.
                return Err(EngineError::new(gtm_providers::NEED_DATA_KEY));
            } else {
                let reference = match &a.ref_key {
                    Some(k) => self.files.read_local(k).await,
                    None => None,
                };
                make::stand_in(&a, v, reference.as_deref()).map_err(EngineError::new)?
            };
            let out = if a.show_name {
                make::name_overlay(&out, &a.brand.name, &a.brand.colors).map_err(EngineError::new)?
            } else {
                out
            };
            self.files.put(&key, &out, "image/jpeg").await.map_err(|e| EngineError::new(e.to_string()))?;
            let img = make::decode(&out).map_err(EngineError::new)?;
            let words: Vec<String> = [Some(a.headline.clone()), a.sub.clone(), a.cta.clone()].into_iter().flatten().collect();
            sqlx::query("update creatives set status = 'made', asset_key = $2, width = $3, height = $4, checks = $5 where id = $1::uuid")
                .bind(creative)
                .bind(&key)
                .bind(img.width() as i32)
                .bind(img.height() as i32)
                .bind(json!({ "spelling": self.spelling(&out, &words) }))
                .execute(&self.db)
                .await?;
            if let Some(h) = &hold {
                self.settle(h, a.size.usd()).await;
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            if let Some(h) = &hold {
                self.refund(h).await;
            }
            let _ = sqlx::query(
                "update creatives set status = 'failed', error = $2 where id = $1::uuid",
            )
            .bind(creative)
            .bind(clip_s(&e.message, 300))
            .execute(&self.db)
            .await;
        }
    }

    async fn creative_row(&self, company: &str, id: &str) -> R<Option<Value>> {
        Ok(rows(&self.db, "select * from creatives where id::text = ($1#>>'{}') and company_id::text = ($2#>>'{}')", vec![json!(id), json!(company)]).await?.into_iter().next())
    }

    // ---- 4b. edit one part, remix ----------------------------------------------------------------------------------
    /// The box is in fractions of the final picture (0–1). The edit runs on the generated picture, so the box is mapped
    /// back through the crop; a mask marks only that area to change (transparent = change).
    pub async fn edit(
        &self,
        company: &str,
        user: &str,
        who: &str,
        creative_id: &str,
        instruction: &str,
        b: Option<Box01>,
    ) -> R<Value> {
        let p = self
            .creative_row(company, creative_id)
            .await?
            .filter(|p| p["status"] == "made" || p["status"] == "approved")
            .ok_or_else(|| EngineError::new("Pick a finished picture of this company's"))?;
        let instruction = clip_s(instruction, 400);
        if instruction.is_empty() {
            return Err(EngineError::new("Say what to change"));
        }
        let s = make::size(p["size"].as_str().unwrap_or(""))
            .ok_or_else(|| EngineError::new("Pick a finished picture of this company's"))?;
        let (gw, gh) = s.model;
        let (cw, ch) = s.kept();
        let (left, top) = (
            ((gw as f64 - cw as f64) / 2.).round(),
            ((gh as f64 - ch as f64) / 2.).round(),
        );
        let b = b.unwrap_or(Box01 {
            x: 0.,
            y: 0.,
            w: 1.,
            h: 1.,
        });
        let clamp = |x: f64| if x.is_finite() { x.clamp(0., 1.) } else { 0. };
        let px = (
            (left + (clamp(b.x) * cw as f64).round()) as u32,
            (top + (clamp(b.y) * ch as f64).round()) as u32,
            ((clamp(b.w) * cw as f64).round() as u32).max(8),
            ((clamp(b.h) * ch as f64).round() as u32).max(8),
        );
        let final_bytes = self.bytes_of(p["asset_key"].as_str().unwrap_or("")).await?;
        let (model_png, mask) = make::edit_inputs(&final_bytes, s, px).map_err(EngineError::new)?;
        let short: String = creative_id.chars().take(8).collect();
        let base = format!(
            "{}edit-{short}-{}",
            make::ad_prefix(company),
            base36(chrono::Utc::now().timestamp_millis() as u64)
        );
        let (in_key, mask_key) = (format!("{base}-in.png"), format!("{base}-mask.png"));
        self.files
            .put(&in_key, &model_png, "image/png")
            .await
            .map_err(|e| EngineError::new(e.to_string()))?;
        self.files
            .put(&mask_key, &mask, "image/png")
            .await
            .map_err(|e| EngineError::new(e.to_string()))?;
        let live = self.ports.live(company);
        if !live && crate::outbound::wf::app_live() {
            return Err(EngineError::new(gtm_providers::NEED_DATA_KEY));
        }
        let (in_url, mask_url) = if live {
            (
                self.files.signed_url(&in_key).unwrap_or(in_key.clone()),
                self.files.signed_url(&mask_key).unwrap_or(mask_key.clone()),
            )
        } else {
            (in_key.clone(), mask_key.clone())
        };
        let prompt = format!(
            "Change only the masked area: {instruction}. Keep everything else exactly the same: every other word, the logo, the colors and the layout."
        );
        let request = json!({ "endpoint": make::IMAGE_ENDPOINT, "model": make::IMAGE_MODEL, "quality": "medium", "size": s.gen_str(), "prompt": prompt, "image_urls": [in_url], "mask_url": mask_url, "box": { "x": b.x, "y": b.y, "w": b.w, "h": b.h }, "show_name": p["request"]["show_name"].as_bool().unwrap_or(false) });
        let id: uuid::Uuid = sqlx::query_scalar("insert into creatives (company_id, concept_id, parent_id, change, size, request, status, created_by, tags) values ($1::uuid,$2::uuid,$3::uuid,$4,$5,$6,'making',$7,$8) returning id")
            .bind(company)
            .bind(p["concept_id"].as_str())
            .bind(p["id"].as_str())
            .bind(format!("Edit: {instruction}"))
            .bind(s.id)
            .bind(&request)
            .bind(who)
            .bind(&p["tags"])
            .fetch_one(&self.db)
            .await?;
        // A durable job (kind `creative_edit`, id = the new creative's id): a restart while the edit is made carries
        // it on instead of leaving it "making".
        let input = json!({ "creativeId": id.to_string(), "parentId": p["id"], "companyId": company, "userId": user, "size": s.id,
            "base": base, "prompt": prompt, "box": { "x": b.x, "y": b.y, "w": b.w, "h": b.h }, "live": live });
        crate::durable::start(
            &self.db,
            "creative_edit",
            company,
            input,
            json!({}),
            Some(id.to_string()),
            edit_runner(self.clone()),
        )
        .await?;
        Ok(json!({ "id": id.to_string(), "parent_id": p["id"], "status": "making" }))
    }

    /// The edit's work (Node `define("creative_edit")`): the in and mask pictures are read again (and signed again,
    /// as a resumed run may come after the first links ran out).
    async fn edit_run(&self, c: &crate::durable::Ctx) {
        let i = &c.input;
        let (cid, company) = (js_s(&i["creativeId"]), c.owner.clone());
        let Some(s) = make::size(i["size"].as_str().unwrap_or("")) else {
            return;
        };
        let clamp = |x: &Value| {
            x.as_f64()
                .filter(|x| x.is_finite())
                .map_or(0., |x| x.clamp(0., 1.))
        };
        let bx = (
            clamp(&i["box"]["x"]),
            clamp(&i["box"]["y"]),
            clamp(&i["box"]["w"]),
            clamp(&i["box"]["h"]),
        );
        let base = js_s(&i["base"]);
        let left = self.left_open(&company, Some(c), i["live"] == true).await;
        let mut hold = left.clone();
        let r: R<()> = async {
            let p = self
                .creative_row(&company, &js_s(&i["parentId"]))
                .await?
                .ok_or_else(|| EngineError::new("The picture this edits is gone"))?;
            let out = if i["live"] == true {
                let h = self.hold_again(left.as_deref(), &company, &js_s(&i["userId"]), "creatives.ad_image", &format!("cr:{cid}")).await?;
                c.save(json!({ "hold": h })).await;
                hold = Some(h);
                let (in_key, mask_key) = (format!("{base}-in.png"), format!("{base}-mask.png"));
                let in_url = crate::pic_ref::link_exact(&self.files, &in_key).await.map_err(EngineError::new)?;
                let mask_url = crate::pic_ref::link_exact(&self.files, &mask_key).await.map_err(EngineError::new)?;
                let body = json!({ "model": make::IMAGE_MODEL, "quality": "medium", "size": s.gen_str(), "prompt": i["prompt"], "image_urls": [in_url], "mask_url": mask_url });
                let raw = self.ports.picture(&company, body, &format!("ad-edit:{cid}")).await.map_err(|e| EngineError::new(if e == "The picture failed" { "The edit failed".into() } else { e }))?;
                make::fit_to(&raw, s).map_err(EngineError::new)?
            } else {
                // No live data: show where the change would go (the marked area, outlined) on the parent.
                let final_bytes = self.bytes_of(p["asset_key"].as_str().unwrap_or("")).await?;
                make::outline(&final_bytes, s, bx).map_err(EngineError::new)?
            };
            let key = format!("{base}.jpg");
            self.files.put(&key, &out, "image/jpeg").await.map_err(|e| EngineError::new(e.to_string()))?;
            let words: Vec<String> = quoted(p["request"]["prompt"].as_str().unwrap_or("")).into_iter().take(3).collect();
            sqlx::query("update creatives set status = 'made', asset_key = $2, width = $3, height = $4, checks = $5 where id = $1::uuid")
                .bind(&cid)
                .bind(&key)
                .bind(s.out.0 as i32)
                .bind(s.out.1 as i32)
                .bind(json!({ "spelling": self.spelling(&out, &words) }))
                .execute(&self.db)
                .await?;
            if let Some(h) = hold.take() {
                self.settle(&h, s.usd()).await;
                c.save(json!({ "hold": null })).await;
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            if let Some(h) = &hold {
                self.refund(h).await;
                c.save(json!({ "hold": null })).await;
            }
            let _ = sqlx::query(
                "update creatives set status = 'failed', error = $2 where id = $1::uuid",
            )
            .bind(&cid)
            .bind(clip_s(&e.message, 300))
            .execute(&self.db)
            .await;
        }
    }

    /// Make a new picture like this one with one change (the parent's exact request, plus the change).
    pub async fn remix(
        &self,
        company: &str,
        user: &str,
        who: &str,
        creative_id: &str,
        change: &str,
        size: Option<&str>,
    ) -> R<Value> {
        let p = self
            .creative_row(company, creative_id)
            .await?
            .filter(|p| {
                p["request"]["prompt"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
            })
            .ok_or_else(|| EngineError::new("Pick a picture of this company's"))?;
        let change = clip_s(change, 400);
        if change.is_empty() {
            return Err(EngineError::new("Say what to change"));
        }
        let s = size
            .and_then(make::size)
            .or_else(|| make::size(p["size"].as_str().unwrap_or("")))
            .ok_or_else(|| EngineError::new("Pick at least one size"))?;
        let prompt = p["request"]["prompt"].as_str().unwrap_or("");
        let q = quoted(prompt);
        let (brand, _) = self.brand_for(company, p["concept_id"].as_str()).await?;
        let a = AdIn {
            company: company.into(),
            size: s,
            headline: q.first().cloned().unwrap_or_default(),
            sub: q.get(1).cloned(),
            cta: q.get(2).cloned(),
            brief: format!(
                "{}\nThis time, change one thing: {change}",
                slice16(prompt, 1200)
            ),
            brand,
            ref_key: None,
            show_name: p["request"]["show_name"].as_bool().unwrap_or(false),
        };
        let job_id = format!(
            "rmx{}",
            base36(chrono::Utc::now().timestamp_millis() as u64)
        );
        let live = self.ports.live(company);
        if !live && crate::outbound::wf::app_live() {
            return Err(EngineError::new(gtm_providers::NEED_DATA_KEY));
        }
        let id: uuid::Uuid = sqlx::query_scalar("insert into creatives (company_id, concept_id, parent_id, change, size, request, status, job_id, created_by, tags) values ($1::uuid,$2::uuid,$3::uuid,$4,$5,$6,'making',$7,$8,$9) returning id")
            .bind(company)
            .bind(p["concept_id"].as_str())
            .bind(p["id"].as_str())
            .bind(format!("Remix: {change}"))
            .bind(s.id)
            .bind({
                let mut r = make::ad_request(&a, None, 0);
                r["show_name"] = json!(a.show_name);
                r
            })
            .bind(&job_id)
            .bind(who)
            .bind(&p["tags"])
            .fetch_one(&self.db)
            .await?;
        self.render_later(&id.to_string(), &a, None, 0, &job_id, live, user)
            .await?;
        Ok(json!({ "id": id.to_string(), "parent_id": p["id"], "status": "making" }))
    }

    // ---- 5. memory -------------------------------------------------------------------------------------------------
    pub async fn creatives(&self, company: &str, f: &CreativeFilter) -> R<Vec<Value>> {
        let mut where_ = vec!["company_id::text = ($1#>>'{}')".to_owned()];
        let mut args = vec![json!(company)];
        for (v, col) in [
            (&f.status, "status"),
            (&f.concept_id, "concept_id::text"),
            (&f.parent_id, "parent_id::text"),
        ] {
            if let Some(v) = v {
                args.push(json!(v));
                where_.push(format!("{col} = (${}#>>'{{}}')", args.len()));
            }
        }
        args.push(json!(f.limit.unwrap_or(50).min(200)));
        let sql = format!(
            "select c.id, c.concept_id, c.parent_id, c.change, c.size, c.asset_key, c.status, c.error, c.checks, c.tags, c.created_at,
               (c.status = 'making' and c.created_at < now() - interval '10 minutes' and coalesce((select d.state from durable_jobs d where d.id = c.id::text and d.kind in ('creative_edit', 'creative_render')), '') <> 'running') as __stale,
               (select json_agg(json_build_object('platform', p.platform, 'ad_id', p.ad_id, 'utm_content', p.utm_content)) from creative_placements p where p.creative_id = c.id) as placements
             from creatives c where {} order by created_at desc limit (${}#>>'{{}}')::int",
            where_.join(" and "),
            args.len()
        );
        let mut out = vec![];
        for r in rows(&self.db, &sql, args).await? {
            out.push(self.stale(r).await);
        }
        Ok(out)
    }
    pub async fn creative(&self, company: &str, id: &str) -> R<Value> {
        let r = rows(
            &self.db,
            "select c.*, (c.status = 'making' and c.created_at < now() - interval '10 minutes' and coalesce((select d.state from durable_jobs d where d.id = c.id::text and d.kind in ('creative_edit', 'creative_render')), '') <> 'running') as __stale,
               (select json_agg(json_build_object('platform', p.platform, 'ad_id', p.ad_id, 'utm_content', p.utm_content, 'placed_at', p.placed_at)) from creative_placements p where p.creative_id = c.id) as placements
             from creatives c where c.id::text = ($1#>>'{}') and c.company_id::text = ($2#>>'{}')",
            vec![json!(id), json!(company)],
        )
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| EngineError::not_found("No such picture"))?;
        Ok(self.stale(r).await)
    }
    /// A picture still "making" after 10 minutes was cut off (a restart): say so instead of waiting forever.
    async fn stale(&self, mut r: Value) -> Value {
        let stale = r["__stale"] == json!(true);
        if let Some(o) = r.as_object_mut() {
            o.remove("__stale");
            if stale {
                o.insert("status".into(), json!("failed"));
                o.insert(
                    "error".into(),
                    json!("Stopped by a restart · make it again"),
                );
            }
        }
        if stale {
            let _ = sqlx::query("update creatives set status = 'failed', error = $2 where id::text = $1 and status = 'making'").bind(r["id"].as_str()).bind("Stopped by a restart · make it again").execute(&self.db).await;
        }
        r
    }
    pub async fn set_creative_status(&self, company: &str, id: &str, status: &str) -> R<Value> {
        if !["approved", "retired", "made"].contains(&status) {
            return Err(EngineError::new("Missing or bad input: status"));
        }
        let n = sqlx::query("update creatives set status = $3 where id::text = $1 and company_id::text = $2 and status in ('made','approved','retired')").bind(id).bind(company).bind(status).execute(&self.db).await?.rows_affected();
        if n == 0 {
            return Err(EngineError::new("That picture isn't finished"));
        }
        Ok(json!({ "ok": true }))
    }
    /// Called when an ad goes up: the ad id and its link's utm_content stay with the picture.
    pub async fn place(
        &self,
        creative: &str,
        platform: &str,
        account: Option<&str>,
        ad_id: &str,
        utm: Option<&str>,
    ) -> R<()> {
        sqlx::query("insert into creative_placements (creative_id, platform, account_id, ad_id, utm_content) values ($1::uuid,$2,$3,$4,$5) on conflict do nothing").bind(creative).bind(platform).bind(account).bind(ad_id).bind(utm).execute(&self.db).await?;
        Ok(())
    }
}

/// The words a prompt asked to draw ("…" quoted).
pub fn quoted(prompt: &str) -> Vec<String> {
    static Q: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]+)""#).expect("re"));
    Q.captures_iter(prompt).map(|c| c[1].to_owned()).collect()
}
fn base36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = vec![];
    loop {
        s.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn js_s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}
/// Pictures being made at once.
pub(crate) static MAKING: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(24);

/// Carries a `creative_render` job on (the worker registers it; a job started here runs the same). A picture no longer
/// "making" is left alone; a resumed run carries on under the dead run's hold.
pub fn render_runner(ads: Ads) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let ads = ads.clone();
        async move {
            let i = &c.input;
            let cid = js_s(&i["creativeId"]);
            let st: Option<String> =
                sqlx::query_scalar("select status from creatives where id::text = $1")
                    .bind(&cid)
                    .fetch_optional(&ads.db)
                    .await
                    .map_err(|e| format!("\u{0}{e}"))?;
            if st.as_deref() != Some("making") {
                return Ok(None);
            }
            let Some(a) = AdIn::from_json(&i["a"]) else {
                return Err("\u{0}bad creative_render input".into());
            };
            let live = i["live"] == true;
            let ref_key = i["refKey"].as_str().filter(|_| live).map(str::to_owned);
            let v = i["v"].as_u64().unwrap_or(0) as usize;
            ads.render(
                &cid,
                a,
                ref_key,
                v,
                &js_s(&i["jobId"]),
                live,
                &js_s(&i["userId"]),
                Some(&c),
            )
            .await;
            Ok(Some(json!({ "hold": null })))
        }
    })
}
/// Carries a `creative_edit` job on (the worker registers it; a job started here runs the same).
pub fn edit_runner(ads: Ads) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let ads = ads.clone();
        async move {
            ads.edit_run(&c).await;
            Ok(None)
        }
    })
}
