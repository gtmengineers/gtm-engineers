//! Meta Ads → warehouse (Node `connectors/meta-ads.ts`), through the company's connection with our own request to
//! Meta's Marketing API (per-day insights). Ad account: the first active one they can see. Per campaign and per ad per
//! day: spend, impressions, clicks, leads, conversions. History: 24 months, 30 days a run; daily after that, re-reading
//! the last 7 days. Built but off, as in Node: `link` doesn't start it until ads are switched on.

use super::super::store::{Metric, dims, put_metrics, put_raw};
use super::super::{
    Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, iso, round2, window, yesterday,
};
use crate::toolkit::js;
use futures::future::BoxFuture;
use gtm_connections::proxy::{self, Req};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const CHUNK_DAYS: i64 = 30;
pub const REVISE_DAYS: i64 = 7;

pub struct MetaAds;

static RATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)"code":\s*(4|17|32|613|8000\d)\b|rate limit|too many calls"#).expect("re")
});
static SIGNED_OUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""code":\s*190\b"#).expect("re"));

async fn call(w: &Wh, company: &str, path: &str, query: Vec<(&str, String)>) -> SR<Value> {
    let r = Req {
        endpoint: format!("{}/{path}", w.graph),
        query: query.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        ..Default::default()
    };
    proxy::proxy(&w.db, &w.composio_base, company, "meta-ads", &r)
        .await
        .map_err(|e| {
            if e.status == 429 || RATE.is_match(&e.message) {
                SyncError::RateLimited(3_600_000)
            } else if e.status == 404 && e.message.contains("not connected") {
                SyncError::NotConnected
            } else if [502, 503, 504].contains(&e.status) {
                SyncError::RateLimited(600_000)
            } else if SIGNED_OUT.is_match(&e.message) {
                SyncError::Failed("401 signed out · reconnect Meta Ads".into())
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

async fn pick_account(w: &Wh, company: &str) -> SR<Option<(String, String, String)>> {
    let j = call(
        w,
        company,
        "me/adaccounts",
        vec![
            ("fields", "id,name,currency,account_status".into()),
            ("limit", "100".into()),
        ],
    )
    .await?;
    let list = j["data"].as_array().cloned().unwrap_or_default();
    let a = list
        .iter()
        .find(|x| js::to_number(&x["account_status"]) == 1.)
        .or(list.first());
    Ok(a.map(|a| (js::string(&a["id"]), s(&a["name"]), s(&a["currency"]))))
}

fn sum_actions(acts: &Value, test: impl Fn(&str) -> bool) -> f64 {
    acts.as_array()
        .into_iter()
        .flatten()
        .filter(|a| test(&js::string(&a["action_type"])))
        .map(|a| js::to_number(&a["value"]))
        .sum()
}
fn is_lead(t: &str) -> bool {
    t == "lead" || t == "onsite_conversion.lead_grouped"
}
fn next_after(j: &Value) -> Option<String> {
    if js::truthy(&j["paging"]["next"]) {
        j["paging"]["cursors"]["after"].as_str().map(str::to_owned)
    } else {
        None
    }
}

impl Connector for MetaAds {
    fn meta(&self) -> Meta {
        super::meta("meta_ads")
    }
    fn run<'a>(&'a self, w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let co = &c.company;
            // The ad account picked on Connections; until one is, the first active one on the sign-in. Another account
            // starts over: two accounts' days never add up.
            let picked: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
                "select ad_account_id, ad_account_name, currency from meta_access where company_id::text = $1 and ad_account_id is not null",
            )
            .bind(co)
            .fetch_optional(&w.db)
            .await?;
            let picked = picked.map(|(id, n, cur)| {
                let id = if id.starts_with("act_") {
                    id
                } else {
                    format!("act_{id}")
                };
                (id, n.unwrap_or_default(), cur.unwrap_or_default())
            });
            let was = cur_str(&c.cursor, "account");
            let other = matches!((&picked, was), (Some(p), Some(w)) if p.0 != w);
            if other {
                super::super::store::start_over(&w.db, co, "meta_ads").await?;
            }
            let acct = match was {
                _ if picked.is_some() => picked,
                Some(a) => Some((
                    a.to_owned(),
                    s(c.cursor.get("account_name").unwrap_or(&Value::Null)),
                    s(c.cursor.get("currency").unwrap_or(&Value::Null)),
                )),
                None => pick_account(w, co).await?,
            };
            let Some((id, name, currency)) = acct else {
                return Err(SyncError::Failed("No Meta ad account on this login · connect the Facebook account that runs your ads".into()));
            };
            let end = yesterday(c.now);
            let (from, to, more) = window(
                end,
                cur_str(&c.cursor, "done_until").filter(|_| !other),
                &c.history_from,
                REVISE_DAYS,
                CHUNK_DAYS,
            );
            let range = json!({ "since": iso(from), "until": iso(to) }).to_string();
            let mut out: Vec<Metric> = vec![];
            let mut names: Vec<(String, String)> = vec![];
            for level in ["campaign", "ad"] {
                let fields = if level == "campaign" {
                    "campaign_id,campaign_name,spend,impressions,clicks,actions"
                } else {
                    "ad_id,adset_id,campaign_id,spend,impressions,clicks,actions"
                };
                let (mut after, mut pages): (Option<String>, i32) = (None, 0);
                loop {
                    let mut q = vec![
                        ("level", level.to_owned()),
                        ("time_increment", "1".into()),
                        ("time_range", range.clone()),
                        ("fields", fields.into()),
                        ("limit", "500".into()),
                    ];
                    if let Some(a) = &after {
                        q.push(("after", a.clone()));
                    }
                    let j = call(w, co, &format!("{id}/insights"), q).await?;
                    for r in j["data"].as_array().into_iter().flatten() {
                        let day = js::tpl(&r["date_start"]);
                        if level == "campaign" {
                            let campaign = s(&r["campaign_id"]);
                            if campaign.is_empty() {
                                continue;
                            }
                            if js::truthy(&r["campaign_name"]) {
                                let n = js::string(&r["campaign_name"]);
                                match names.iter_mut().find(|x| x.0 == campaign) {
                                    Some(x) => x.1 = n,
                                    None => names.push((campaign.clone(), n)),
                                }
                            }
                            let d = dims(&[("campaign", &campaign)]);
                            let vals = [
                                ("spend", round2(js::to_number(&r["spend"]))),
                                ("impressions", js::to_number(&r["impressions"])),
                                ("clicks", js::to_number(&r["clicks"])),
                                ("leads", sum_actions(&r["actions"], is_lead)),
                                (
                                    "conversions",
                                    sum_actions(&r["actions"], |t| {
                                        t.starts_with("offsite_conversion.")
                                    }),
                                ),
                            ];
                            for (m, v) in vals {
                                if v != 0. && !v.is_nan() {
                                    out.push(Metric::new(&day, m, &d, v));
                                }
                            }
                        } else {
                            let ad = s(&r["ad_id"]);
                            if ad.is_empty() {
                                continue;
                            }
                            let d = dims(&[
                                ("ad", &ad),
                                ("adset", &s(&r["adset_id"])),
                                ("campaign", &s(&r["campaign_id"])),
                            ]);
                            let vals = [
                                ("ad_spend", round2(js::to_number(&r["spend"]))),
                                ("ad_impressions", js::to_number(&r["impressions"])),
                                ("ad_clicks", js::to_number(&r["clicks"])),
                                ("ad_leads", sum_actions(&r["actions"], is_lead)),
                            ];
                            for (m, v) in vals {
                                if v != 0. && !v.is_nan() {
                                    out.push(Metric::new(&day, m, &d, v));
                                }
                            }
                        }
                    }
                    after = next_after(&j);
                    pages += 1;
                    if after.is_none() || pages >= 20 {
                        break;
                    }
                }
            }
            if !names.is_empty() {
                let items: Vec<(String, Value)> = names
                    .into_iter()
                    .map(|(i, n)| (i, json!({ "name": n })))
                    .collect();
                put_raw(&w.db, co, "meta_ads", "campaign", &items).await?;
            }
            let rows = put_metrics(&w.db, co, "meta_ads", &out).await?;
            Ok(RunResult {
                rows,
                cursor: json!({ "account": id, "account_name": name, "currency": currency, "done_until": iso(to) }),
                more,
            })
        })
    }
}
