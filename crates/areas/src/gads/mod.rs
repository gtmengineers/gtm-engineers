//! The Ads agent's Google Ads work and the older Make an ad (Node `pipeline/ads/google.ts`, `trend.ts`,
//! `keyword-plan.ts`, `push.ts`, `keys.ts`, `make.ts`): the live campaigns view, the keyword plan (competitors in, a
//! Google Ads Editor file or paused campaigns out), the company's own fal / Higgsfield key, and picture or video jobs.
//!
//! Everything outside the database goes through ports ([`PlanIo`], [`Writer`], [`PageFns`]) so tests run on fakes and
//! never pay for a call. The Google Ads connection itself is `gtm_connections::google_ads`.

pub mod block;
pub mod google;
pub mod keys;
pub mod lp_pages;
pub mod make;
pub mod pages;
pub mod plan;
pub mod push;
pub mod write;

use crate::ads::engine::BoxFut;
use gtm_connections::google_ads::GoogleAds;
use gtm_engine::ledger::Credits;
use serde_json::Value;
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

pub use plan::{Inputs, Kw, Plan};

/// One row of keyword data from any source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub text: String,
    pub volume: Option<f64>,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub competition: Option<String>,
    pub cost: Option<f64>,
    pub trend: Option<Vec<f64>>,
}
/// What one call brought back, what it cost and its call id. `free`: from the customer's own Google Ads account.
#[derive(Debug, Clone, Default)]
pub struct Got {
    pub rows: Vec<Row>,
    pub usd: f64,
    pub call_id: Option<String>,
    pub free: bool,
}
/// What the company's AI wrote: the JSON, and the checks it still fails.
#[derive(Debug, Clone, Default)]
pub struct WriteOut {
    pub out: Value,
    pub failed: Vec<String>,
}

/// The keyword plan's outside world (Node `Io`).
pub trait PlanIo: Send + Sync {
    fn competitor_bids<'a>(
        &'a self,
        company: &'a str,
        domain: &'a str,
        i: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>>;
    fn planner_site<'a>(
        &'a self,
        company: &'a str,
        site: &'a str,
        i: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>>;
    fn planner_seeds<'a>(
        &'a self,
        company: &'a str,
        seeds: &'a [String],
        i: &'a Inputs,
    ) -> BoxFut<'a, Result<Option<Got>, String>>;
    fn autocomplete<'a>(
        &'a self,
        company: &'a str,
        q: &'a str,
        i: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>>;
    fn volumes<'a>(
        &'a self,
        company: &'a str,
        words: &'a [String],
        i: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>>;
    /// (answers, usd, model).
    fn judge<'a>(
        &'a self,
        company: &'a str,
        state: &'a str,
        questions: &'a Value,
    ) -> BoxFut<'a, Result<(Value, f64, String), String>>;
    /// The AI names the drafted ad groups (format `ad-group-names`).
    fn name<'a>(
        &'a self,
        company: &'a str,
        user: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<Option<WriteOut>, String>>;
    /// The site's pages (from its sitemaps).
    fn pages<'a>(&'a self, company: &'a str, site: &'a str) -> BoxFut<'a, Vec<String>>;
}

/// The company's AI writing one format (Node `writeFormat`): responsive search ads (`rsa`), ad group names.
pub trait Writer: Send + Sync {
    fn write<'a>(
        &'a self,
        company: &'a str,
        user: &'a str,
        format: &'a str,
        title: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<Option<WriteOut>, String>>;
}

/// The page builder (Node `abm-lp/pages`): a draft page from a brief, and a page's address and status.
pub trait PageFns: Send + Sync {
    /// A draft page; with the agreed structure (`look`: layout, sections left out, button) and its headline.
    fn create<'a>(
        &'a self,
        company: &'a str,
        name: &'a str,
        brief: &'a str,
        look: Option<&'a Value>,
        headline: Option<&'a str>,
    ) -> BoxFut<'a, Result<String, String>>;
    /// (url, status).
    fn url<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
    ) -> BoxFut<'a, Result<(String, String), String>>;
    /// Deletes a draft page.
    fn remove<'a>(&'a self, _company: &'a str, _page: &'a str) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async { Err(NO_PAGES.to_owned()) })
    }
    /// Puts a page live.
    fn publish<'a>(&'a self, _company: &'a str, _page: &'a str) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async { Err(NO_PAGES.to_owned()) })
    }
    /// One change on a draft, written by the company's AI.
    fn change<'a>(
        &'a self,
        _company: &'a str,
        _user: &'a str,
        _page: &'a str,
        _instruction: &'a str,
    ) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async { Err(NO_PAGES.to_owned()) })
    }
}

/// The page builder isn't on Rust yet (stage 5.9): making pages says so; refreshing leaves pages as they are.
pub struct NoPages;
pub const NO_PAGES: &str = "The page builder isn't on this server yet · try again later";
impl PageFns for NoPages {
    fn create<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: Option<&'a Value>,
        _: Option<&'a str>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async { Err(NO_PAGES.to_owned()) })
    }
    fn url<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async { Err(NO_PAGES.to_owned()) })
    }
}

/// What this server process remembers (Node's module-level sets and maps).
#[derive(Default)]
pub struct Memory {
    /// Companies building a keyword plan now.
    pub running: HashSet<String>,
    /// Plans your AI is working on now.
    pub jobs: HashSet<String>,
    /// Make an ad's running jobs.
    pub ad_jobs: HashMap<String, make::AdJob>,
    /// Make an ad requests per company in the last hour.
    pub hits: HashMap<String, Vec<i64>>,
}

#[derive(Clone)]
pub struct Gads {
    pub db: PgPool,
    pub conn: GoogleAds,
    pub io: Arc<dyn PlanIo>,
    pub writer: Arc<dyn Writer>,
    pub pages: Arc<dyn PageFns>,
    /// The data gateway (videos for Make an ad; dataConnected).
    pub providers: Option<gtm_providers::Providers>,
    /// The sealing keys for the company's own fal / Higgsfield keys (sealed secrets v2 from GEN_KEYS_SECRET, X_TOKEN_KEY
    /// or SEAL_MASTER_KEY; not ready = key storage isn't set up).
    pub gen_key: gtm_auth::sealed::Keys,
    pub fal_base: String,
    pub hf_base: String,
    /// How long own-key jobs wait between polls (ms); tests make it short.
    pub poll_ms: Option<u64>,
    pub credits: Credits,
    pub mem: Arc<Mutex<Memory>>,
}

impl Gads {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let conn = GoogleAds::from_env(db.clone());
        let providers = gtm_providers::Providers::new(
            gtm_providers::Mode::Live,
            get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
            get("TREG_TOKEN"),
            Default::default(),
        )
        .ok();
        let ai =
            gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok())).ok();
        let writer: Arc<dyn Writer> = Arc::new(write::LiveWriter { db: db.clone(), ai });
        let io = Arc::new(plan::LiveIo {
            db: db.clone(),
            conn: conn.clone(),
            providers: providers.clone(),
            writer: writer.clone(),
        });
        // Debug builds only: a stand-in picture service for walking the real screen without paying. A
        // release build never reads it.
        let test_media = if cfg!(debug_assertions) {
            get("GTM_TEST_MEDIA_BASE")
        } else {
            None
        };
        let credits = get("CREDIT_USD")
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Gads {
            gen_key: gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Gen),
            db,
            conn,
            io,
            writer,
            pages: Arc::new(NoPages),
            providers,
            fal_base: test_media
                .clone()
                .unwrap_or_else(|| "https://queue.fal.run".into()),
            hf_base: test_media.unwrap_or_else(|| "https://api.higgsfield.ai".into()),
            poll_ms: None,
            credits,
            mem: Arc::new(Mutex::new(Memory::default())),
        }
    }

    /// Data works for this company (the server's key or the company's own saved key).
    pub fn data_connected_for(&self, company: &str) -> bool {
        self.providers
            .as_ref()
            .is_some_and(|p| p.data_connected_for(company))
    }

    /// The company's data key makes pictures and video clips:
    /// its own data key for the picture models, not just any data source (a search-data-only source can't draw).
    pub fn pictures_on_data_key(&self, company: &str) -> bool {
        self.providers.as_ref().is_some_and(|p| {
            p.data_connected_for_endpoint(company, crate::ads::make::IMAGE_ENDPOINT)
        })
    }

    pub(crate) fn mem(&self) -> std::sync::MutexGuard<'_, Memory> {
        self.mem.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// JSON numbers as JavaScript writes them.
pub(crate) mod nums {
    use crate::toolkit::js::jnum;
    use serde::{Serialize, Serializer};
    pub fn opt<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
        v.map_or(serde_json::Value::Null, jnum).serialize(s)
    }
    pub fn one<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        jnum(*v).serialize(s)
    }
    pub fn list<S: Serializer>(v: &Option<Vec<f64>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref()
            .map(|l| l.iter().map(|x| jnum(*x)).collect::<Vec<_>>())
            .serialize(s)
    }
}

/// `String(v ?? "")`.
pub(crate) fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        crate::toolkit::js::string(v)
    }
}

/// `new Date().toISOString()`.
pub(crate) fn now_iso() -> String {
    crate::toolkit::js::iso(chrono::Utc::now().timestamp_millis() as f64).unwrap_or_default()
}
