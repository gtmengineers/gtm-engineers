//! Provider choice for a job several providers can do (Node `pipeline/tools/providers.ts`): each one's price, success
//! rate and speed, the company's default per job ("best pick" = the router's own choice), and how a run asks the
//! router. The list comes from the data catalog, refreshed once a day when live data is connected, else the snapshot
//! in `data/toolkit/providers.json`. The data company itself is never named on screen.
use gtm_providers::Providers;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// What the router's Prefer header takes: the endpoint id's first part ("crawl4ai").
    pub provider: String,
    pub name: String,
    /// Dollars per call (or per success, when `per_success`).
    pub usd: f64,
    pub per_success: bool,
    pub works: Option<f64>,
    pub hits: Option<f64>,
    pub secs: Option<i64>,
}

/// The company's pick for a job: a provider (None = best pick) and whether a miss tries the next one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pref {
    pub provider: Option<String>,
    pub fallback: bool,
    pub set_by: String,
}

/// How a run asks the router: prefer these providers; `waterfall` false = no next provider on a miss.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Route {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefer: Option<Vec<String>>,
    pub waterfall: bool,
}

/// The usual cost of a run with a pick: the provider's price, or the cheapest-to-dearest range for best pick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Cost {
    pub usd: f64,
    pub max: f64,
}

static SNAP: LazyLock<HashMap<String, Vec<Choice>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/toolkit/providers.json"))
        .expect("checked-in provider snapshot")
});
/// Each job's choices and when they were read.
type Cached = HashMap<String, (Instant, Vec<Choice>)>;
static CACHE: LazyLock<Mutex<Cached>> = LazyLock::new(Mutex::default);
const DAY: Duration = Duration::from_secs(86_400);

/// "treg.google.maps.reviews" → "google.maps.reviews"; only routed endpoints have a choice.
pub fn job_of(endpoint: &str) -> Option<&str> {
    endpoint.strip_prefix("treg.")
}

/// The catalog's answer for one routed endpoint → its choices, cheapest first, one per provider.
pub fn read_choices(j: &Value) -> Vec<Choice> {
    let empty = vec![];
    let siblings = j
        .get("siblings")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let plan = j
        .pointer("/routing/plan")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let num = |v: Option<&Value>| v.and_then(Value::as_f64);
    let mut out: Vec<Choice> = plan
        .iter()
        .filter_map(|p| {
            let id = p
                .get("endpoint_id")
                .map(super::js::string)
                .unwrap_or_else(|| "undefined".into());
            let s = siblings
                .iter()
                .find(|s| s.get("id").and_then(Value::as_str) == Some(id.as_str()))
                .cloned()
                .unwrap_or(Value::Null);
            let provider = id.split('.').next().unwrap_or("").to_string();
            if provider.is_empty() {
                return None;
            }
            let ms = num(s.pointer("/observed/p50_ms"));
            let name = s
                .get("provider_display")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| super::things::upper_first(&provider));
            let usd = p
                .get("usd")
                .filter(|v| !v.is_null())
                .or(p.pointer("/cost/usd"))
                .map_or(0., super::js::to_number);
            Some(Choice {
                usd: if usd.is_nan() { 0. } else { usd },
                per_success: p.pointer("/cost/type").and_then(Value::as_str) == Some("per_success"),
                works: num(p.get("works")).or_else(|| num(s.pointer("/observed/ok_rate"))),
                hits: num(p.get("hit_rate")).or_else(|| num(s.pointer("/observed/hit_rate"))),
                secs: ms.map(|ms| (super::js::round(ms / 1000.) as i64).max(1)),
                provider,
                name,
            })
        })
        .collect();
    out.sort_by(|a, b| a.usd.total_cmp(&b.usd));
    let mut seen: Vec<String> = vec![];
    out.retain(|c| {
        let new = !seen.contains(&c.provider);
        seen.push(c.provider.clone());
        new
    });
    out
}

fn more_than_one(v: Vec<Choice>) -> Vec<Choice> {
    if v.len() > 1 { v } else { vec![] }
}
/// Without waiting on the catalog (lists, Settings): the cached or snapshot choices.
pub fn choices_now(endpoint: &str) -> Vec<Choice> {
    let Some(job) = job_of(endpoint) else {
        return vec![];
    };
    let cached = CACHE
        .lock()
        .ok()
        .and_then(|c| c.get(job).map(|(_, v)| v.clone()));
    more_than_one(
        cached
            .or_else(|| SNAP.get(job).cloned())
            .unwrap_or_default(),
    )
}
/// The choices for a routed endpoint (empty when it has one provider or isn't routed), refreshed from the catalog once a
/// day where live data is connected for the company asking (read on its key).
pub async fn choices_for(p: &Providers, company: &str, endpoint: &str) -> Vec<Choice> {
    let Some(job) = job_of(endpoint) else {
        return vec![];
    };
    if let Some(v) = CACHE.lock().ok().and_then(|c| {
        c.get(job)
            .filter(|(at, _)| at.elapsed() < DAY)
            .map(|(_, v)| v.clone())
    }) {
        return more_than_one(v);
    }
    let mut v = SNAP.get(job).cloned().unwrap_or_default();
    if p.data_connected_for(company)
        && let Ok(Some(j)) = p.catalog(company, endpoint).await
    {
        let got = read_choices(&j);
        if !got.is_empty() {
            v = got;
        }
    }
    if let Ok(mut c) = CACHE.lock() {
        c.insert(job.to_string(), (Instant::now(), v.clone()));
    }
    more_than_one(v)
}

/// The company's picks, by job (none when the table can't be read).
pub async fn prefs_of(db: &PgPool, company: &str) -> HashMap<String, Pref> {
    let rows: Vec<(String, Option<String>, bool, String)> = sqlx::query_as(
        "select job, provider, fallback, set_by from provider_prefs where company_id::text = $1",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter()
        .map(|(job, provider, fallback, set_by)| {
            (
                job,
                Pref {
                    provider,
                    fallback,
                    set_by,
                },
            )
        })
        .collect()
}

/// How a run asks the router: this run's pick, else the company's default; best pick = no route (None).
pub fn route_for(pick: Option<&str>, pref: Option<&Pref>, choices: &[Choice]) -> Option<Route> {
    let provider = if pick == Some("best") {
        None
    } else {
        pick.or_else(|| pref.and_then(|p| p.provider.as_deref()))
    };
    let fallback = pref.is_none_or(|p| p.fallback);
    match provider.filter(|p| choices.iter().any(|c| c.provider == *p)) {
        Some(p) => Some(Route {
            prefer: Some(vec![p.to_string()]),
            waterfall: fallback,
        }),
        None if !fallback => Some(Route {
            prefer: None,
            waterfall: false,
        }),
        None => None,
    }
}
pub fn cost_for(pick: Option<&str>, choices: &[Choice]) -> Option<Cost> {
    if let Some(c) = choices.iter().find(|c| Some(c.provider.as_str()) == pick) {
        return Some(Cost {
            usd: c.usd,
            max: c.usd,
        });
    }
    let first = choices.first()?;
    Some(Cost {
        usd: first.usd,
        max: choices
            .iter()
            .map(|c| c.usd)
            .fold(f64::NEG_INFINITY, f64::max),
    })
}

/// A pick as JSON (`pref` on a public tool).
pub(crate) fn pref_json(p: &Pref) -> Value {
    serde_json::to_value(p).unwrap_or(Value::Object(Map::new()))
}
