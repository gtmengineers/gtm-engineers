//! LinkedIn Ads → warehouse (Node `connectors/linkedin-ads.ts`). Our own LinkedIn app (ABM's connection), the ad
//! account picked there. Every campaign in that account: daily spend, impressions, clicks, landing-page clicks,
//! reactions, comments, shares, conversions, leads. Each run re-reads the last 3 days; reach is stored per month for
//! the account. History: 24 months in 30-day chunks.

use super::super::store::{Metric, dims, put_metrics, put_raw};
use super::super::{
    Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, iso, round2, window, yesterday,
};
use super::now_iso;
use crate::abm_linkedin::Fail;
use crate::abm_linkedin::util::{rli, urn_list};
use crate::toolkit::js;
use chrono::{Datelike, Duration, NaiveDate};
use futures::future::BoxFuture;
use serde_json::{Map, Value, json};

pub const CHUNK_DAYS: i64 = 30;
pub const REVISE_DAYS: i64 = 3;
const FIELDS: &str = "dateRange,pivotValues,impressions,clicks,landingPageClicks,reactions,comments,shares,costInLocalCurrency,externalWebsiteConversions,oneClickLeads";
const METRICS: [(&str, &str); 9] = [
    ("impressions", "impressions"),
    ("clicks", "clicks"),
    ("landingPageClicks", "landing_clicks"),
    ("reactions", "reactions"),
    ("comments", "comments"),
    ("shares", "shares"),
    ("costInLocalCurrency", "spend"),
    ("externalWebsiteConversions", "conversions"),
    ("oneClickLeads", "leads"),
];
const DAY: f64 = 86_400_000.;

pub struct LinkedinAds;

fn mapped(e: Fail) -> SyncError {
    match &e {
        Fail::LinkedIn { status: 429, .. } => SyncError::RateLimited(15 * 60_000),
        Fail::Abm { code, .. } if code == "not_connected" => SyncError::NotConnected,
        Fail::Abm { code, .. } if code == "reconnect" => {
            SyncError::Failed("Signed out · reconnect LinkedIn".into())
        }
        _ => SyncError::Failed(e.message()),
    }
}

async fn get(w: &Wh, company: &str, query: &str) -> SR<Vec<Value>> {
    let r =
        w.li.call(company, "GET", "/adAnalytics", Some(query), None, None)
            .await
            .map_err(mapped)?;
    Ok(r.body["elements"].as_array().cloned().unwrap_or_default())
}

fn ymd(d: NaiveDate) -> Value {
    json!({ "year": d.year(), "month": d.month(), "day": d.day() })
}
fn range(a: NaiveDate, b: NaiveDate) -> String {
    rli(&json!({ "start": ymd(a), "end": ymd(b) }))
}

impl Connector for LinkedinAds {
    fn meta(&self) -> Meta {
        super::meta("linkedin_ads")
    }
    fn run<'a>(&'a self, w: &'a Wh, mut c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let co = &c.company.clone();
            let ad =
                w.li.row(co)
                    .await
                    .map_err(mapped)?
                    .filter(|r| r.status != "off")
                    .and_then(|r| r.ad_account_id)
                    .filter(|a| !a.is_empty())
                    .ok_or(SyncError::NotConnected)?;
            if cur_str(&c.cursor, "account").is_some_and(|was| was != ad) {
                super::super::store::start_over(&w.db, co, "linkedin_ads").await?;
                c.cursor.clear();
            }
            let account = format!("urn:li:sponsoredAccount:{ad}");
            let end = yesterday(c.now);
            let (from, to, more) = window(
                end,
                cur_str(&c.cursor, "done_until"),
                &c.history_from,
                REVISE_DAYS,
                CHUNK_DAYS,
            );
            let base = format!(
                "q=analytics&accounts={}&fields={FIELDS}",
                urn_list(std::slice::from_ref(&account))
            );
            let els = get(
                w,
                co,
                &format!(
                    "{base}&pivot=CAMPAIGN&timeGranularity=DAILY&dateRange={}",
                    range(from, to)
                ),
            )
            .await?;
            let mut out: Vec<Metric> = vec![];
            for e in &els {
                let s = &e["dateRange"]["start"];
                let campaign = match &e["pivotValues"][0] {
                    Value::Null => String::new(),
                    v => js::string(v),
                };
                let campaign = campaign.rsplit(':').next().unwrap_or("").to_owned();
                if !js::truthy(s) || campaign.is_empty() {
                    continue;
                }
                let Some(d) = NaiveDate::from_ymd_opt(
                    js::to_number(&s["year"]) as i32,
                    js::to_number(&s["month"]) as u32,
                    js::to_number(&s["day"]) as u32,
                ) else {
                    continue;
                };
                let day = iso(d);
                let dm = dims(&[("campaign", &campaign)]);
                for (k, m) in METRICS {
                    let v = js::to_number(&e[k]);
                    if v != 0. && !v.is_nan() {
                        out.push(Metric::new(
                            &day,
                            m,
                            &dm,
                            if m == "spend" { round2(v) } else { v },
                        ));
                    }
                }
            }
            // Reach for every month this run touched (so far, for the current month): one small call per month.
            let mut ms = NaiveDate::from_ymd_opt(from.year(), from.month(), 1).unwrap_or(from);
            while ms <= to {
                let next = ms + chrono::Months::new(1);
                let me = (next - Duration::days(1)).min(end);
                let q = format!(
                    "q=analytics&accounts={}&pivot=ACCOUNT&timeGranularity=ALL&fields=approximateMemberReach&dateRange={}",
                    urn_list(std::slice::from_ref(&account)),
                    range(ms, me)
                );
                let rr = match get(w, co, &q).await {
                    Ok(x) => x,
                    Err(e @ SyncError::RateLimited(_)) => return Err(e),
                    Err(_) => vec![],
                };
                let reach = rr
                    .first()
                    .map_or(0., |x| js::to_number(&x["approximateMemberReach"]));
                if reach != 0. && !reach.is_nan() {
                    out.push(Metric::new(
                        &iso(ms),
                        "reach",
                        &dims(&[("period", "month")]),
                        reach,
                    ));
                }
                ms = next;
            }
            let rows = put_metrics(&w.db, co, "linkedin_ads", &out).await?;
            // Campaign names, once a day.
            let mut names_at = cur_str(&c.cursor, "names_at").map(str::to_owned);
            let stale = match &names_at {
                None => true,
                Some(t) => {
                    js::parse_date(t).is_some_and(|ms| c.now.timestamp_millis() as f64 - ms > DAY)
                }
            };
            if stale {
                let got: SR<()> = async {
                    let r = w
                        .li
                        .call(co, "GET", &format!("/adAccounts/{ad}/adCampaigns"), Some("q=search&pageSize=1000"), None, None)
                        .await
                        .map_err(mapped)?;
                    let items: Vec<(String, Value)> = r.body["elements"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|c| (js::tpl(&c["id"]), json!({ "name": c.get("name").cloned().unwrap_or(Value::Null), "status": c.get("status").cloned().unwrap_or(Value::Null) })))
                        .collect();
                    put_raw(&w.db, co, "linkedin_ads", "campaign", &items).await?;
                    Ok(())
                }
                .await;
                if got.is_ok() {
                    names_at = Some(now_iso(c.now));
                }
            }
            let mut cur = Map::new();
            cur.insert("done_until".into(), json!(iso(to)));
            cur.insert("account".into(), json!(ad));
            if let Some(n) = names_at {
                cur.insert("names_at".into(), json!(n));
            }
            Ok(RunResult {
                rows,
                cursor: Value::Object(cur),
                more,
            })
        })
    }
}
