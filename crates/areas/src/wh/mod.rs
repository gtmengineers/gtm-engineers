//! The GTM warehouse (Node `pipeline/wh/`): each source copies its data on a
//! schedule into the `wh` schema, through the connections module (Composio on the company's own key, or our own
//! sign-ins for Google Ads and LinkedIn Ads, or the pasted Bing key). The AI's tools read the warehouse only
//! (`gtm_tools::warehouse`), behind the company wall.
//! - `store`: writes (numbers, raw objects, events), partitions, the Search Console roll-up, the company wall.
//! - `sync`: one job per company + source, booked for its next time; history in chunks, then what changed.
//! - `link`: a tool turning active starts its sync; disconnected pauses it.
//! - `connectors`: Search Console, Google Analytics, Google Ads, LinkedIn Ads, Meta Ads, Bing, HubSpot, Zoho CRM.
//! - `facts` / `metrics`: the exact numbers AI CMO and Ask AI quote. `contracts`: the warehouse's written promises.

pub mod ask;
pub mod connectors;
pub mod contracts;
pub mod facts;
pub mod fresh;
pub mod guide;
pub mod link;
pub mod metrics;
pub mod store;
pub mod sync;

use crate::abm_linkedin::Li;
use crate::search::Search;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use futures::future::BoxFuture;
use gtm_connections::google_ads::GoogleAds;
use serde_json::{Map, Value};
use sqlx::PgPool;
use std::sync::Arc;

/// A source's rhythm: how far back the first load goes and the normal time between runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meta {
    pub source: &'static str,
    pub history_months: u32,
    pub every_ms: i64,
}

/// Every tool is read once a day unless the company picks another time for it (`sync::EVERY_CHOICES`): most are read
/// through the company's own Composio account, whose free plan has 10,000 calls a month.
const DAY: i64 = 86_400_000;
pub const BUILTIN: &[Meta] = &[
    Meta {
        source: "search_console",
        history_months: 16,
        every_ms: DAY,
    },
    Meta {
        source: "linkedin_ads",
        history_months: 24,
        every_ms: DAY,
    },
    Meta {
        source: "hubspot",
        history_months: 0,
        every_ms: DAY,
    },
    Meta {
        source: "zoho_crm",
        history_months: 0,
        every_ms: DAY,
    },
    Meta {
        source: "google_analytics",
        history_months: 16,
        every_ms: DAY,
    },
    Meta {
        source: "meta_ads",
        history_months: 24,
        every_ms: DAY,
    },
    Meta {
        source: "bing_webmaster",
        history_months: 6,
        every_ms: DAY,
    },
    Meta {
        source: "google_ads",
        history_months: 24,
        every_ms: DAY,
    },
    Meta {
        source: "salesforce",
        history_months: 0,
        every_ms: DAY,
    },
    Meta {
        source: "clarity",
        history_months: 1,
        every_ms: DAY,
    },
];

/// What one run is given.
#[derive(Debug, Clone)]
pub struct RunCtx {
    pub company: String,
    /// The source this run is for (`app:<tool>` for a tool from the directory).
    pub source: String,
    pub cursor: Map<String, Value>,
    /// YYYY-MM-DD.
    pub history_from: String,
    pub connection: Option<String>,
    pub now: DateTime<Utc>,
    /// A first copy may go on this month (Composio's free calls aren't half used).
    pub room: bool,
    /// What the person chose for a large CRM's older records: "all", "recent" (leave them), or nothing yet.
    pub older: Option<String>,
}

/// What one run did.
#[derive(Debug, Clone, PartialEq)]
pub struct RunResult {
    pub rows: i64,
    pub cursor: Value,
    /// More of the first (history) load is waiting: run again soon instead of at the normal cadence.
    pub more: bool,
}

/// Why a run stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum SyncError {
    /// The tool said "slow down": wait this long (ms) and try again; not a failure.
    RateLimited(i64),
    NotConnected,
    /// Anything else, in the words it came with (`sync::plain` turns it into the customer's words).
    Failed(String),
}
impl From<sqlx::Error> for SyncError {
    fn from(e: sqlx::Error) -> Self {
        SyncError::Failed(e.to_string())
    }
}
pub type SR<T> = Result<T, SyncError>;

/// One warehouse source.
pub trait Connector: Send + Sync {
    fn meta(&self) -> Meta;
    fn run<'a>(&'a self, w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>>;
}

/// The outside services the connectors reach, each pointed at a fake in tests (no process settings needed).
#[derive(Clone)]
pub struct Wh {
    pub db: PgPool,
    /// Search Console (through the company's connection) and Bing (its pasted key).
    pub search: Search,
    /// Composio's address, for Google Analytics, Meta Ads, HubSpot and Zoho CRM through the company's connection.
    pub composio_base: String,
    /// HubSpot itself, for a company with its own service key.
    pub hubspot_base: String,
    /// Our own Google Ads sign-in.
    pub gads: GoogleAds,
    /// Our own LinkedIn Ads sign-in (ABM's connection).
    pub li: Li,
    /// `https://graph.facebook.com/<META_GRAPH_VERSION or v26.0>`.
    pub graph: String,
    pub connectors: Vec<Arc<dyn Connector>>,
}

impl Wh {
    pub fn from_env(db: PgPool) -> Self {
        let v = std::env::var("META_GRAPH_VERSION")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "v26.0".into());
        Wh {
            search: Search::from_env(db.clone()),
            composio_base: gtm_connections::composio::Client::base_from_env(),
            hubspot_base: gtm_connections::hubspot_key::base_from_env(),
            gads: GoogleAds::from_env(db.clone()),
            li: Li::from_env(db.clone()),
            graph: format!("https://graph.facebook.com/{v}"),
            connectors: connectors::all(),
            db,
        }
    }
    pub fn metas(&self) -> Vec<Meta> {
        self.connectors.iter().map(|c| c.meta()).collect()
    }
    pub fn connector(&self, source: &str) -> Option<Arc<dyn Connector>> {
        if connectors::apps::is_app(source) {
            return Some(Arc::new(connectors::apps::Apps));
        }
        self.connectors
            .iter()
            .find(|c| c.meta().source == source)
            .cloned()
    }
}

// ---- dates, as the connectors count them (UTC days) -----------------------------------------------------------------
pub fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
pub fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}
/// Yesterday (UTC).
pub fn yesterday(now: DateTime<Utc>) -> NaiveDate {
    now.date_naive() - Duration::days(1)
}

/// The days one run reads: history in `chunk`-day pieces from where it left off, then the last `revise` days again
/// (the tool revises recent numbers). Returns (from, to, more).
pub fn window(
    end: NaiveDate,
    done_until: Option<&str>,
    history_from: &str,
    revise: i64,
    chunk: i64,
) -> (NaiveDate, NaiveDate, bool) {
    let hist = day(history_from).unwrap_or(end);
    let done = done_until.and_then(day).unwrap_or(hist - Duration::days(1));
    let loading = (end - done).num_days() > revise + 1;
    let from = if loading {
        done + Duration::days(1)
    } else {
        (done + Duration::days(1)).min(end - Duration::days(revise - 1))
    };
    let to = if loading {
        (from + Duration::days(chunk - 1)).min(end)
    } else {
        end
    };
    (from, to, to < end)
}

/// `cursor.<key>` when it's a string.
pub fn cur_str<'a>(c: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    c.get(key).and_then(Value::as_str)
}

/// `Math.round(x * 100) / 100`.
pub fn round2(x: f64) -> f64 {
    crate::toolkit::js::round(x * 100.) / 100.
}

/// The company's website as Search reads it (`company_state.search.context.site`).
pub async fn site_of(db: &PgPool, company: &str) -> String {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id::text = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    doc.map(|d| match &d["context"]["site"] {
        Value::Null => String::new(),
        v => crate::toolkit::js::string(v),
    })
    .unwrap_or_default()
}
