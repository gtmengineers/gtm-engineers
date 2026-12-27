//! The agent media buyer (Node `meta/buyer.ts`). After the ad numbers sync it looks at the company's own uploaded Meta
//! ads over the last 7 days and suggests moves, each with the numbers behind it:
//! - pause an ad that spent `pause_after_x` × the target cost per lead with no lead,
//! - pause an ad whose cost per lead is above `pause_cpl_x` × the target (once it has spent `min_spend_usd`),
//! - give a winning ad set `raise_pct`% more daily budget (enough leads, under target), never above the daily cap.
//!
//! Pausing can run on its own when the company says so; raising budget always waits for a person. Also "What won".

use super::publish::{Meta, MetaError, Result, js, num};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

fn defaults() -> Value {
    json!({ "enabled": false, "target_cpl_usd": null, "pause_after_x": 2, "pause_cpl_x": 2, "min_spend_usd": 20, "raise_min_leads": 5, "raise_pct": 20, "auto_pause": false })
}
const KEYS: &[&str] = &[
    "enabled",
    "target_cpl_usd",
    "pause_after_x",
    "pause_cpl_x",
    "min_spend_usd",
    "raise_min_leads",
    "raise_pct",
    "auto_pause",
];

fn f(v: &Value) -> Option<f64> {
    num(v).as_f64()
}
/// A rounded number the way JS shows it (2 → 2, 2.5 → 2.5).
fn n(x: f64) -> Value {
    if x.fract() == 0. && x.abs() < 1e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

pub async fn rules(m: &Meta, company: &str) -> Result<Value> {
    let r: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(r) from ad_rules r where company_id::text = $1 and platform = 'meta'",
    )
    .bind(company)
    .fetch_optional(&m.db)
    .await?;
    let Some(r) = r else { return Ok(defaults()) };
    Ok(
        json!({ "enabled": r["enabled"], "target_cpl_usd": f(&r["target_cpl_usd"]).map(n), "pause_after_x": f(&r["pause_after_x"]).map(n), "pause_cpl_x": f(&r["pause_cpl_x"]).map(n),
        "min_spend_usd": f(&r["min_spend_usd"]).map(n), "raise_min_leads": r["raise_min_leads"], "raise_pct": r["raise_pct"], "auto_pause": r["auto_pause"] }),
    )
}

pub async fn set_rules(m: &Meta, company: &str, patch: &Value, who: &str) -> Result<Value> {
    let mut cur = rules(m, company).await?;
    for k in KEYS {
        if let Some(v) = patch.get(*k).filter(|v| !v.is_null()) {
            cur[*k] = v.clone();
        }
    }
    let clamp = |k: &str, lo: f64, hi: f64| f(&cur[k]).unwrap_or(lo).clamp(lo, hi);
    let enabled = cur["enabled"] == true;
    let target = f(&cur["target_cpl_usd"]);
    if enabled && !target.is_some_and(|t| t > 0.) {
        return Err(MetaError::say(
            "Set what a lead is worth (target cost per lead) first",
        ));
    }
    let r = json!({
        "enabled": enabled, "target_cpl_usd": target.map(|t| n(t.clamp(1., 100_000.))), "pause_after_x": n(clamp("pause_after_x", 1., 10.)), "pause_cpl_x": n(clamp("pause_cpl_x", 1., 10.)),
        "min_spend_usd": n(clamp("min_spend_usd", 0., 100_000.)), "raise_min_leads": clamp("raise_min_leads", 1., 1000.).round() as i64, "raise_pct": clamp("raise_pct", 5., 50.).round() as i64,
        "auto_pause": cur["auto_pause"] == true,
    });
    sqlx::query(
        "insert into ad_rules (company_id, platform, enabled, target_cpl_usd, pause_after_x, pause_cpl_x, min_spend_usd, raise_min_leads, raise_pct, auto_pause, updated_by, updated_at)
         values ($1::uuid,'meta',$2,$3,$4,$5,$6,$7,$8,$9,$10,now())
         on conflict (company_id, platform) do update set enabled = excluded.enabled, target_cpl_usd = excluded.target_cpl_usd, pause_after_x = excluded.pause_after_x, pause_cpl_x = excluded.pause_cpl_x,
           min_spend_usd = excluded.min_spend_usd, raise_min_leads = excluded.raise_min_leads, raise_pct = excluded.raise_pct, auto_pause = excluded.auto_pause, updated_by = excluded.updated_by, updated_at = now()",
    )
    .bind(company)
    .bind(enabled)
    .bind(r["target_cpl_usd"].as_f64())
    .bind(r["pause_after_x"].as_f64())
    .bind(r["pause_cpl_x"].as_f64())
    .bind(r["min_spend_usd"].as_f64())
    .bind(r["raise_min_leads"].as_i64().map(|x| x as i32))
    .bind(r["raise_pct"].as_i64().map(|x| x as i32))
    .bind(r["auto_pause"].as_bool())
    .bind(who)
    .execute(&m.db)
    .await?;
    Ok(r)
}

#[derive(Debug, Clone)]
pub struct AdNumbers {
    pub ad_id: String,
    pub adset: Option<String>,
    pub creative_id: Option<String>,
    pub headline: Option<String>,
    pub placed_at: chrono::DateTime<chrono::Utc>,
    pub spend: f64,
    pub leads: f64,
}

type NumbersRow = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    chrono::DateTime<chrono::Utc>,
    f64,
    f64,
);

/// Our own ads on Meta (uploaded through GTM Engineers), with what they spent and won in the last `days`.
pub async fn ad_numbers(m: &Meta, company: &str, days: i32) -> Result<Vec<AdNumbers>> {
    let rows: Vec<NumbersRow> = sqlx::query_as(
        "with ours as (
           select distinct on (w.result->>'ad_id') w.result->>'ad_id' as ad_id, w.payload->>'adSetId' as adset, w.payload->>'creativeId' as creative_id, w.payload->>'headline' as headline, w.done_at as placed_at
           from ad_writes w where w.company_id::text = $1 and w.platform = 'meta' and w.kind = 'upload_paused_ad' and w.status = 'done' and w.result->>'ad_id' is not null
           order by w.result->>'ad_id', w.done_at desc)
         select o.ad_id, o.adset, o.creative_id, o.headline, o.placed_at,
           coalesce(sum(m.value) filter (where m.metric = 'ad_spend'), 0)::float8, coalesce(sum(m.value) filter (where m.metric = 'ad_leads'), 0)::float8
         from ours o left join wh.metrics_daily m on m.company_id::text = $1 and m.source = 'meta_ads' and m.dims->>'ad' = o.ad_id and m.day >= current_date - $2::int
         group by o.ad_id, o.adset, o.creative_id, o.headline, o.placed_at",
    )
    .bind(company)
    .bind(days)
    .fetch_all(&m.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| AdNumbers {
            ad_id: r.0,
            adset: r.1,
            creative_id: r.2,
            headline: r.3,
            placed_at: r.4,
            spend: r.5,
            leads: r.6,
        })
        .collect())
}

/// `$12.50`, `$3`, `$140` (whole dollars from $100).
pub fn money(x: f64) -> String {
    if x >= 100. {
        return format!("${}", js(x.round()));
    }
    let s = format!("{:.2}", x);
    format!("${}", s.strip_suffix(".00").unwrap_or(&s))
}

/// Suggest moves for one company: what was suggested (or queued, for pauses it may make alone).
pub async fn evaluate(m: &Meta, company: &str) -> Result<Vec<Value>> {
    let r = rules(m, company).await?;
    let Some(target) = f(&r["target_cpl_usd"]).filter(|_| r["enabled"] == true) else {
        return Ok(vec![]);
    };
    let Ok(conn) = m.connection(company).await else {
        return Ok(vec![]);
    };
    let ads = ad_numbers(m, company, 7).await?;
    let open: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "select kind, payload->>'adId', payload->>'adSetId' from ad_writes
         where company_id::text = $1 and platform = 'meta' and kind in ('set_status','set_budget') and (status in ('needs_approval','queued','running','unknown') or (status = 'done' and done_at > now() - interval '3 days'))",
    )
    .bind(company)
    .fetch_all(&m.db)
    .await?;
    let busy_ad: HashSet<String> = open.iter().filter_map(|o| o.1.clone()).collect();
    let busy_set: HashSet<String> = open
        .iter()
        .filter(|o| o.0 == "set_budget")
        .filter_map(|o| o.2.clone())
        .collect();
    let (after_x, cpl_x, min_spend) = (
        f(&r["pause_after_x"]).unwrap_or(2.),
        f(&r["pause_cpl_x"]).unwrap_or(2.),
        f(&r["min_spend_usd"]).unwrap_or(20.),
    );
    let auto = r["auto_pause"] == true;
    // Turned back on by a person since the numbers it was paused for: their word wins, a pause is only suggested.
    let kept: HashSet<String> = sqlx::query_scalar::<_, Option<String>>(
        "select payload->>'adId' from ad_writes where company_id::text = $1 and platform = 'meta' and kind = 'set_status' and payload->>'status' = 'ACTIVE'
           and requested_by <> 'Media buyer' and coalesce(done_at, created_at) > now() - interval '7 days'",
    )
    .bind(company)
    .fetch_all(&m.db)
    .await?
    .into_iter()
    .flatten()
    .collect();
    let mut out = vec![];
    for a in &ads {
        if busy_ad.contains(&a.ad_id) || a.spend < min_spend {
            continue;
        }
        let reason = if a.leads == 0. && a.spend >= after_x * target {
            format!(
                "Spent {} with no leads in 7 days (target {} a lead)",
                money(a.spend),
                money(target)
            )
        } else if a.leads > 0. && a.spend / a.leads >= cpl_x * target {
            format!(
                "{} a lead over 7 days ({} leads, {}), {}× the {} target",
                money(a.spend / a.leads),
                js(a.leads),
                money(a.spend),
                js(cpl_x),
                money(target)
            )
        } else {
            continue;
        };
        let p = m
            .propose(
                company,
                "set_status",
                &json!({ "adId": a.ad_id, "status": "PAUSED", "rule": "pause" }),
                &reason,
                auto && !kept.contains(&a.ad_id),
            )
            .await?;
        if p["status"] == "queued" {
            let name = a.headline.clone().unwrap_or_else(|| a.ad_id.clone());
            crate::sent::ask(
                &m.db,
                company,
                &crate::sent::Ask {
                    id: &format!("meta-pause:{}", p["id"].as_str().unwrap_or("")),
                    agent: "ads",
                    title: &format!("Paused your Meta ad “{name}”"),
                    sub: &reason,
                    yes: (
                        "Turn it back on",
                        "effects.adsOn",
                        json!({ "ad": a.ad_id }),
                        "Turning it back on",
                    ),
                    other: ("Keep it paused", "", serde_json::Value::Null, "Kept paused"),
                },
            )
            .await?;
        }
        out.push(
            json!({ "id": p["id"], "kind": "pause", "reason": reason, "status": p["status"] }),
        );
    }
    // Winners: an ad set whose ads together won enough leads under target (in first-seen order, like Node's Map).
    let mut sets: Vec<(String, f64, f64)> = vec![];
    for a in &ads {
        if let Some(s) = &a.adset {
            match sets.iter_mut().find(|x| &x.0 == s) {
                Some(x) => {
                    x.1 += a.spend;
                    x.2 += a.leads;
                }
                None => sets.push((s.clone(), a.spend, a.leads)),
            }
        }
    }
    let cap = f(&conn["daily_cap_usd"]);
    let (min_leads, pct) = (
        f(&r["raise_min_leads"]).unwrap_or(5.),
        f(&r["raise_pct"]).unwrap_or(20.),
    );
    for (adset, spend, leads) in sets {
        if busy_set.contains(&adset) || leads < min_leads || spend / leads > target {
            continue;
        }
        let Ok(info) = m
            .call(
                company,
                "GET",
                &adset,
                &[("fields", json!("daily_budget,name"))],
            )
            .await
        else {
            continue;
        };
        let Some(cur) = f(&info["daily_budget"])
            .map(|b| b / 100.)
            .filter(|c| *c != 0.)
        else {
            continue;
        };
        let next = (cur * (1. + pct / 100.) * 100.).round() / 100.;
        let want = cap.map_or(next, |c| next.min(c));
        if want <= cur {
            continue;
        }
        let capped = if cap == Some(want) { " (your cap)" } else { "" };
        let reason = format!(
            "{} leads at {} each over 7 days, under the {} target: {} → {} a day{capped}",
            js(leads),
            money(spend / leads),
            money(target),
            money(cur),
            money(want)
        );
        let p = m
            .propose(company, "set_budget", &json!({ "adSetId": adset, "dailyBudgetUsd": want, "prevUsd": cur, "name": info["name"], "rule": "raise" }), &reason, false)
            .await?;
        out.push(
            json!({ "id": p["id"], "kind": "raise", "reason": reason, "status": p["status"] }),
        );
    }
    Ok(out)
}

/// The worker's hourly job, after the ad numbers sync.
pub async fn tick(m: &Meta) -> Result<usize> {
    let cos: Vec<String> = sqlx::query_scalar("select r.company_id::text from ad_rules r join meta_access a on a.company_id = r.company_id and a.status = 'ok' where r.platform = 'meta' and r.enabled")
        .fetch_all(&m.db)
        .await?;
    let mut k = 0;
    for c in cos {
        k += evaluate(m, &c).await.map(|v| v.len()).unwrap_or(0);
    }
    Ok(k)
}

fn r2(x: f64) -> f64 {
    (x * 100.).round() / 100.
}

/// What won: our ads by the week they went up, with spend, leads and cost per lead (all time); best and worst.
pub async fn what_won(m: &Meta, company: &str, weeks: usize) -> Result<Vec<Value>> {
    use chrono::Datelike;
    let ads = ad_numbers(m, company, 365).await?;
    let mut by: BTreeMap<String, Vec<AdNumbers>> = BTreeMap::new();
    for a in ads {
        let d = a.placed_at.date_naive();
        let monday = d - chrono::Duration::days(i64::from(d.weekday().num_days_from_monday()));
        by.entry(monday.format("%Y-%m-%d").to_string())
            .or_default()
            .push(a);
    }
    Ok(by
        .into_iter()
        .rev()
        .take(weeks)
        .map(|(week, list)| {
            let rows: Vec<Value> = list
                .iter()
                .map(|a| json!({ "ad_id": a.ad_id, "creative_id": a.creative_id, "headline": a.headline, "spend": n(r2(a.spend)), "leads": n(a.leads), "cpl": if a.leads > 0. { n(r2(a.spend / a.leads)) } else { Value::Null } }))
                .collect();
            let sp = |x: &Value| x["spend"].as_f64().unwrap_or(0.);
            let judged: Vec<&Value> = rows.iter().filter(|x| sp(x) >= 10.).collect();
            let mut with_leads: Vec<&Value> = judged.iter().copied().filter(|x| !x["cpl"].is_null()).collect();
            with_leads.sort_by(|a, b| a["cpl"].as_f64().partial_cmp(&b["cpl"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
            let spend: f64 = rows.iter().map(sp).sum();
            let leads: f64 = rows.iter().map(|x| x["leads"].as_f64().unwrap_or(0.)).sum();
            let mut no_lead: Vec<&Value> = judged.iter().copied().filter(|x| x["leads"].as_f64() == Some(0.)).collect();
            no_lead.sort_by(|a, b| sp(b).partial_cmp(&sp(a)).unwrap_or(std::cmp::Ordering::Equal));
            let worst = no_lead.first().copied().or(if with_leads.len() > 1 { with_leads.last().copied() } else { None });
            json!({ "week": week, "ads": rows.len(), "spend": n(r2(spend)), "leads": n(leads), "cpl": if leads > 0. { n(r2(spend / leads)) } else { Value::Null },
                "best": with_leads.first().copied().cloned(), "worst": worst.cloned(), "rows": rows })
        })
        .collect())
}
