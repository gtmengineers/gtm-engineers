//! Google Ads → warehouse (Node `connectors/google-ads.ts`). Our own Google app, the ad accounts picked on
//! Connections. Per campaign per day, every picked account: spend, impressions, clicks, conversions, conversion value.
//! Google keeps revising conversions, so each run re-reads the last 7 days. History: 24 months, 90 days a run (one
//! searchStream call per account). Campaign names and status go to raw once a day.

use super::super::store::{Metric, dims, put_metrics, put_raw};
use super::super::{
    Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, iso, round2, window, yesterday,
};
use super::now_iso;
use crate::toolkit::js;
use futures::future::BoxFuture;
use gtm_connections::google_ads::{GadsError, plain_google};
use serde_json::{Map, Value, json};

pub const CHUNK_DAYS: i64 = 90;
pub const REVISE_DAYS: i64 = 7;
const DAY: f64 = 86_400_000.;

pub struct GoogleAdsSource;

fn mapped(e: GadsError) -> SyncError {
    if !e.google {
        return SyncError::Failed(e.message);
    }
    if e.code == "not_connected" {
        SyncError::NotConnected
    } else if e.status == 429 || e.code.contains("RESOURCE_EXHAUSTED") {
        SyncError::RateLimited(3_600_000)
    } else if e.status >= 500 {
        SyncError::RateLimited(600_000)
    } else {
        SyncError::Failed(plain_google(&e))
    }
}

async fn rows(w: &Wh, company: &str, account: &str, via: &str, q: &str) -> SR<Vec<Value>> {
    w.gads
        .search(company, account, q, Some(via))
        .await
        .map_err(mapped)
}

/// How far back the searches behind the clicks are read the first time.
const TERM_DAYS: i64 = 90;

async fn terms(
    w: &Wh,
    co: &str,
    accounts: &[gtm_connections::google_ads::AdAccount],
    from: &str,
    to: &str,
) -> SR<()> {
    let mut out: Vec<Metric> = vec![];
    for a in accounts {
        let q = format!(
            "SELECT segments.date, campaign.id, search_term_view.search_term, metrics.cost_micros, metrics.clicks, metrics.conversions FROM search_term_view WHERE segments.date BETWEEN '{from}' AND '{to}' AND metrics.clicks > 0"
        );
        // One search can come from two ad groups of a campaign: one row for both.
        let mut by: std::collections::BTreeMap<(String, String, String), (f64, f64, f64)> =
            std::collections::BTreeMap::new();
        for r in rows(w, co, &a.id, &a.via, &q).await? {
            let (Some(day), Some(term)) = (
                r["segments"]["date"].as_str().filter(|d| d.len() == 10),
                r["searchTermView"]["searchTerm"]
                    .as_str()
                    .filter(|t| !t.is_empty()),
            ) else {
                continue;
            };
            if r["campaign"]["id"].is_null() {
                continue;
            }
            let (day, campaign, term) = (
                day.to_owned(),
                js::tpl(&r["campaign"]["id"]),
                js::slice(&term.to_lowercase(), 200),
            );
            let n = |v: &Value| {
                Some(js::to_number(v))
                    .filter(|x| x.is_finite())
                    .unwrap_or(0.)
            };
            let m = &r["metrics"];
            let e = by.entry((day, campaign, term)).or_default();
            e.0 += n(&m["costMicros"]) / 1e6;
            e.1 += n(&m["clicks"]);
            e.2 += n(&m["conversions"]);
        }
        for ((day, campaign, term), (spend, clicks, conversions)) in by {
            let d = dims(&[("account", &a.id), ("campaign", &campaign), ("term", &term)]);
            // Conversions are written at 0 too: Google takes some back later.
            out.push(Metric::new(&day, "term_spend", &d, round2(spend)));
            out.push(Metric::new(&day, "term_clicks", &d, clicks));
            out.push(Metric::new(
                &day,
                "term_conversions",
                &d,
                round2(conversions),
            ));
        }
    }
    put_metrics(&w.db, co, "google_ads", &out).await?;
    Ok(())
}

fn s(v: &Value) -> Value {
    if v.is_null() { Value::Null } else { v.clone() }
}

impl Connector for GoogleAdsSource {
    fn meta(&self) -> Meta {
        super::meta("google_ads")
    }
    fn run<'a>(&'a self, w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let co = &c.company;
            let accounts = w.gads.picked_accounts(co).await;
            if accounts.is_empty() {
                return Err(SyncError::NotConnected);
            }
            // Picking different accounts starts history again for the set (upserts make re-reading safe).
            let mut ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
            ids.sort_unstable();
            let key = ids.join(",");
            let same = cur_str(&c.cursor, "key") == Some(key.as_str());
            // An account no longer picked must stop counting.
            if !same && cur_str(&c.cursor, "key").is_some() {
                super::super::store::start_over(&w.db, co, "google_ads").await?;
            }
            let end = yesterday(c.now);
            let done = if same {
                cur_str(&c.cursor, "done_until")
            } else {
                None
            };
            let (from, to, more) = window(end, done, &c.history_from, REVISE_DAYS, CHUNK_DAYS);
            let mut out: Vec<Metric> = vec![];
            for a in &accounts {
                let q = format!(
                    "SELECT segments.date, campaign.id, metrics.cost_micros, metrics.impressions, metrics.clicks, metrics.conversions, metrics.conversions_value
        FROM campaign WHERE segments.date BETWEEN '{}' AND '{}' AND metrics.impressions > 0",
                    iso(from),
                    iso(to)
                );
                for r in rows(w, co, &a.id, &a.via, &q).await? {
                    let day = match &r["segments"]["date"] {
                        Value::Null => String::new(),
                        v => js::string(v),
                    };
                    let campaign = match &r["campaign"]["id"] {
                        Value::Null => String::new(),
                        v => js::string(v),
                    };
                    if day.is_empty() || campaign.is_empty() {
                        continue;
                    }
                    let m = &r["metrics"];
                    let d = dims(&[("account", &a.id), ("campaign", &campaign)]);
                    let vals = [
                        (
                            "spend",
                            js::round(js::to_number(&m["costMicros"]) / 10_000.) / 100.,
                        ),
                        ("impressions", js::to_number(&m["impressions"])),
                        ("clicks", js::to_number(&m["clicks"])),
                        ("conversions", round2(js::to_number(&m["conversions"]))),
                        (
                            "conversion_value",
                            round2(js::to_number(&m["conversionsValue"])),
                        ),
                    ];
                    for (metric, v) in vals {
                        if v != 0. && !v.is_nan() {
                            out.push(Metric::new(&day, metric, &d, v));
                        }
                    }
                }
            }
            let written = put_metrics(&w.db, co, "google_ads", &out).await?;
            // What people typed before they clicked: 90 days the first time, then the last 7 again. Its own date, so a
            // company whose campaigns are already read gets its searches too. A failure never stops the numbers above.
            let mut terms_until = if same {
                cur_str(&c.cursor, "terms_until").map(str::to_owned)
            } else {
                None
            };
            let newest = iso(end);
            if terms_until.as_deref() != Some(newest.as_str()) {
                let from = terms_until
                    .as_deref()
                    .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                    .map_or(end - chrono::Duration::days(TERM_DAYS), |d| {
                        d - chrono::Duration::days(REVISE_DAYS)
                    });
                match terms(w, co, &accounts, &iso(from), &newest).await {
                    Ok(()) => terms_until = Some(newest),
                    Err(e @ SyncError::RateLimited(_)) => return Err(e),
                    Err(_) => {} // tried again next time
                }
            }
            let mut names_at = if same {
                cur_str(&c.cursor, "names_at").map(str::to_owned)
            } else {
                None
            };
            let stale = match &names_at {
                None => true,
                Some(t) => {
                    js::parse_date(t).is_some_and(|ms| c.now.timestamp_millis() as f64 - ms > DAY)
                }
            };
            if stale {
                let got: SR<()> = async {
                    for a in &accounts {
                        let cs = rows(w, co, &a.id, &a.via, "SELECT campaign.id, campaign.name, campaign.status, campaign.advertising_channel_type FROM campaign WHERE campaign.status != 'REMOVED'").await?;
                        let items: Vec<(String, Value)> = cs
                            .iter()
                            .map(|r| {
                                (js::tpl(&r["campaign"]["id"]), json!({ "name": s(&r["campaign"]["name"]), "status": s(&r["campaign"]["status"]), "channel": s(&r["campaign"]["advertisingChannelType"]), "account": a.id, "account_name": a.name }))
                            })
                            .collect();
                        put_raw(&w.db, co, "google_ads", "campaign", &items).await?;
                    }
                    Ok(())
                }
                .await;
                match got {
                    Ok(()) => names_at = Some(now_iso(c.now)),
                    Err(e @ SyncError::RateLimited(_)) => return Err(e),
                    Err(_) => {} // names are a nicety; numbers still land
                }
            }
            let mut currencies: Vec<&str> = vec![];
            for a in &accounts {
                if !a.currency.is_empty() && !currencies.contains(&a.currency.as_str()) {
                    currencies.push(&a.currency);
                }
            }
            let mut cur = Map::new();
            cur.insert("key".into(), json!(key));
            cur.insert("done_until".into(), json!(iso(to)));
            cur.insert("currency".into(), json!(currencies.first()));
            if currencies.len() > 1 {
                cur.insert("currencies".into(), json!(currencies));
            }
            if let Some(t) = terms_until {
                cur.insert("terms_until".into(), json!(t));
            }
            if let Some(n) = names_at {
                cur.insert("names_at".into(), json!(n));
            }
            Ok(RunResult {
                rows: written,
                cursor: Value::Object(cur),
                more,
            })
        })
    }
}
