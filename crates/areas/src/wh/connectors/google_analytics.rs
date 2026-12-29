//! Google Analytics 4 → warehouse (Node `connectors/google-analytics.ts`), through the company's connection with our
//! own request to Google's Data API. Property: the one whose name matches their website, else the first they can see.
//! Per day: site totals, each channel, and top landing pages. History: 16 months, 30 days a run (3 report calls).
//! Daily after that, re-reading the last 3 days. A 429 / RESOURCE_EXHAUSTED waits an hour.

use super::super::store::{Metric, put_metrics};
use super::super::{
    Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, iso, window, yesterday,
};
use crate::toolkit::js;
use futures::future::BoxFuture;
use gtm_connections::proxy::{self, Req};
use serde_json::{Map, Value, json};

pub const CHUNK_DAYS: i64 = 30;
pub const REVISE_DAYS: i64 = 3;
const METRICS: [&str; 5] = [
    "sessions",
    "totalUsers",
    "newUsers",
    "engagedSessions",
    "keyEvents",
];
fn name(m: &str) -> &'static str {
    match m {
        "sessions" => "sessions",
        "totalUsers" => "users",
        "newUsers" => "new_users",
        "engagedSessions" => "engaged_sessions",
        _ => "key_events",
    }
}

pub struct GoogleAnalytics;

async fn call(w: &Wh, company: &str, endpoint: &str, body: Option<Value>) -> SR<Value> {
    let r = Req {
        endpoint: endpoint.into(),
        method: Some(if body.is_some() { "POST" } else { "GET" }.into()),
        body,
        ..Default::default()
    };
    proxy::proxy(&w.db, &w.composio_base, company, "analytics", &r)
        .await
        .map_err(|e| {
            if e.status == 429 || e.message.contains("RESOURCE_EXHAUSTED") {
                SyncError::RateLimited(3_600_000)
            } else if e.status == 404 && e.message.contains("not connected") {
                SyncError::NotConnected
            } else if [502, 503, 504].contains(&e.status) {
                // The proxy timed out even after retries: try again in 10 minutes, not "failing".
                SyncError::RateLimited(600_000)
            } else if e.status == 401 || e.status == 403 {
                SyncError::Failed(format!("403 no permission · {}", e.message))
            } else {
                SyncError::Failed(e.message)
            }
        })
}

fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        x => js::string(x),
    }
}

/// The property matching the website, else the first one.
pub async fn pick_property(w: &Wh, company: &str) -> SR<Option<(String, String)>> {
    let j = call(
        w,
        company,
        "https://analyticsadmin.googleapis.com/v1beta/accountSummaries?pageSize=200",
        None,
    )
    .await?;
    let props: Vec<(String, String)> = j["accountSummaries"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|a| {
            a["propertySummaries"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .map(|p| (s(&p["property"]), s(&p["displayName"])))
        .collect();
    if props.is_empty() {
        return Ok(None);
    }
    let site = super::super::site_of(&w.db, company).await.to_lowercase();
    let site = site
        .strip_prefix("https://")
        .or_else(|| site.strip_prefix("http://"))
        .unwrap_or(&site);
    let site = site.strip_prefix("www.").unwrap_or(site);
    let host = site.split('/').next().unwrap_or("");
    let root = host.split('.').next().unwrap_or("");
    let hit = props
        .iter()
        .find(|p| !host.is_empty() && p.1.to_lowercase().contains(host))
        .or_else(|| {
            props
                .iter()
                .find(|p| root.chars().count() > 2 && p.1.to_lowercase().contains(root))
        })
        .unwrap_or(&props[0]);
    Ok(Some(hit.clone()))
}

#[allow(clippy::too_many_arguments)]
async fn report(
    w: &Wh,
    company: &str,
    property: &str,
    from: &str,
    to: &str,
    dims: &[&str],
    metrics: &[&str],
    limit: i64,
) -> SR<Value> {
    let mut body = json!({
        "dateRanges": [{ "startDate": from, "endDate": to }],
        "dimensions": dims.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>(),
        "metrics": metrics.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>(),
        "limit": limit,
    });
    if dims.len() > 1 {
        body["orderBys"] = json!([{ "metric": { "metricName": metrics[0] }, "desc": true }]);
    }
    call(
        w,
        company,
        &format!("https://analyticsdata.googleapis.com/v1beta/{property}:runReport"),
        Some(body),
    )
    .await
}

fn ga_day(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let part = |a: usize, b: usize| {
        c.get(a..b.min(c.len()))
            .map_or(String::new(), |x| x.iter().collect())
    };
    format!("{}-{}-{}", part(0, 4), part(4, 6), part(6, 8))
}

fn rows_of(
    j: &Value,
    metrics: &[&str],
    extra: impl Fn(&[String]) -> Map<String, Value>,
) -> Vec<Metric> {
    let mut out = vec![];
    for r in j["rows"].as_array().into_iter().flatten() {
        let dv: Vec<String> = r["dimensionValues"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| s(&x["value"]))
            .collect();
        let day = ga_day(dv.first().map_or("", String::as_str));
        for (i, m) in r["metricValues"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let v = js::to_number(&m["value"]);
            if v != 0. && !v.is_nan() {
                let Some(metric) = metrics.get(i) else {
                    continue;
                };
                out.push(Metric::new(&day, name(metric), &extra(&dv), v));
            }
        }
    }
    out
}

fn one(k: &str, v: &[String]) -> Map<String, Value> {
    let x = v
        .get(1)
        .filter(|s| !s.is_empty())
        .map_or("(not set)", String::as_str);
    super::super::store::dims(&[(k, x)])
}

impl Connector for GoogleAnalytics {
    fn meta(&self) -> Meta {
        super::meta("google_analytics")
    }
    fn run<'a>(&'a self, w: &'a Wh, mut c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let co = &c.company.clone();
            // Connected again, maybe with another Google account: the property is picked again (the old one was kept
            // for ever, and couldn't be read).
            let via = super::super::store::sign_in_of(&w.db, co, "analytics").await;
            if let Some(was) = cur_str(&c.cursor, "property").map(str::to_owned)
                && cur_str(&c.cursor, "via").is_some_and(|v| via.as_deref().is_some_and(|n| n != v))
                && let Some((p, name)) = pick_property(w, co).await?
            {
                if p != was {
                    super::super::store::start_over(&w.db, co, "google_analytics").await?;
                    c.cursor.clear();
                }
                c.cursor.insert("property".into(), json!(p));
                c.cursor.insert("property_name".into(), json!(name));
            }
            let prop = match cur_str(&c.cursor, "property") {
                Some(p) => Some((
                    p.to_owned(),
                    s(c.cursor.get("property_name").unwrap_or(&Value::Null)),
                )),
                None => pick_property(w, co).await?,
            };
            let Some((pid, pname)) = prop else {
                return Err(SyncError::Failed("No Google Analytics property on this account · connect the Google account that has your GA4 property".into()));
            };
            let end = yesterday(c.now);
            let (from, to, more) = window(
                end,
                cur_str(&c.cursor, "done_until"),
                &c.history_from,
                REVISE_DAYS,
                CHUNK_DAYS,
            );
            let (f, t) = (iso(from), iso(to));
            let total = report(w, co, &pid, &f, &t, &["date"], &METRICS, 10000).await?;
            let chan = report(
                w,
                co,
                &pid,
                &f,
                &t,
                &["date", "sessionDefaultChannelGroup"],
                &METRICS,
                10000,
            )
            .await?;
            let pages = report(
                w,
                co,
                &pid,
                &f,
                &t,
                &["date", "landingPage"],
                &["sessions", "keyEvents"],
                25000,
            )
            .await?;
            // Each conversion by its own name ("demo_booked"), so a playbook's goal can be counted by one. An account
            // read before this existed gets its last 90 days once.
            let named = c.cursor.get("events") == Some(&json!(true));
            let ev_from = if named {
                from
            } else {
                from.min(end - chrono::Duration::days(90))
            };
            let events = report(
                w,
                co,
                &pid,
                &iso(ev_from),
                &t,
                &["date", "eventName"],
                &["keyEvents"],
                25000,
            )
            .await?;
            let mut out = rows_of(&total, &METRICS, |_| Map::new());
            out.extend(rows_of(&events, &["keyEvents"], |v| one("event", v)));
            out.extend(rows_of(&chan, &METRICS, |v| one("channel", v)));
            out.extend(rows_of(&pages, &["sessions", "keyEvents"], |v| {
                one("page", v)
            }));
            let rows = put_metrics(&w.db, co, "google_analytics", &out).await?;
            Ok(RunResult {
                rows,
                cursor: json!({ "property": pid, "property_name": pname, "done_until": t, "events": true, "via": via }),
                more,
            })
        })
    }
}
