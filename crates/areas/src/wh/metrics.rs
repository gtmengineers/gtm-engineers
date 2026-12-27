//! The metrics reader (Node `pipeline/wh/metrics.ts`): the only numbers agents quote. Simple metrics are summed from
//! `wh_mart.agg_metric_daily` over a window; ratio metrics divide two simple ones. Window: through yesterday,
//! compared with the same number of days before. Money is USD. Reads go through the company wall.

use super::store::wall;
use chrono::{Duration, NaiveDate};
use serde_json::{Value, json};
use sqlx::PgPool;

pub const SIMPLE: [&str; 11] = [
    "deals_created",
    "pipeline_created",
    "deals_won",
    "deals_lost",
    "won_revenue",
    "ad_spend",
    "ad_clicks",
    "organic_clicks",
    "organic_impressions",
    "sessions",
    "key_events",
];
/// Ratio metrics: (numerator, denominator), each a sum of simple ones joined by "+".
pub const RATIO: [(&str, &str, &str); 3] = [
    ("win_rate", "deals_won", "deals_won+deals_lost"),
    ("cost_per_won_deal", "ad_spend", "deals_won"),
    ("pipeline_per_dollar", "pipeline_created", "ad_spend"),
];
pub const SLICES: [&str; 6] = [
    "total",
    "channel",
    "platform",
    "campaign",
    "source_system",
    "search_engine",
];

/// (from, to) of the last `days` days through yesterday, and the same length before it.
pub fn windows(days: i64, today: NaiveDate) -> ((NaiveDate, NaiveDate), (NaiveDate, NaiveDate)) {
    let to = today - Duration::days(1);
    let from = to - Duration::days(days - 1);
    let p_to = from - Duration::days(1);
    let p_from = p_to - Duration::days(days - 1);
    ((from, to), (p_from, p_to))
}

/// One metric over the last `days` (1–730, default 30), by `slice` (default total).
pub async fn metric(
    db: &PgPool,
    company: &str,
    name: &str,
    days: Option<i64>,
    slice: Option<&str>,
    today: NaiveDate,
) -> Result<Value, sqlx::Error> {
    let days = days.unwrap_or(30).clamp(1, 730);
    let slice = slice.unwrap_or("total");
    let (cur, prev) = windows(days, today);
    let parts = RATIO.iter().find(|r| r.0 == name).map(|r| (r.1, r.2));
    let mut needed: Vec<&str> = vec![];
    match parts {
        Some((a, b)) => {
            for p in a.split('+').chain(b.split('+')) {
                if !needed.contains(&p) {
                    needed.push(p);
                }
            }
        }
        None => needed.push(name),
    }
    let mut tx = wall(db, company).await?;
    let rows: Vec<(String, String, Option<f64>, Option<f64>)> = sqlx::query_as(
        "select metric_name, slice_value,
                (sum(value) filter (where date_day between $3 and $4))::float8,
                (sum(value) filter (where date_day between $5 and $6))::float8
           from wh_mart.agg_metric_daily
          where metric_name = any($1) and slice_type = $2 and date_day between $5 and $4
          group by 1, 2",
    )
    .bind(&needed)
    .bind(slice)
    .bind(cur.0)
    .bind(cur.1)
    .bind(prev.0)
    .bind(prev.1)
    .fetch_all(&mut *tx)
    .await?;
    let _ = tx.rollback().await;
    let find = |m: &str, s: &str| rows.iter().find(|r| r.0 == m && r.1 == s);
    let val = |m: &str, s: &str, k: bool| {
        find(m, s)
            .and_then(|r| if k { r.2 } else { r.3 })
            .unwrap_or(0.)
    };
    let sum = |expr: &str, s: &str, k: bool| expr.split('+').map(|m| val(m, s, k)).sum::<f64>();
    let mut slices: Vec<&str> = rows.iter().map(|r| r.1.as_str()).collect();
    slices.sort_unstable();
    slices.dedup();
    let out: Vec<Value> = slices
        .iter()
        .map(|s| {
            let calc = |k: bool| -> Option<f64> {
                match parts {
                    None => find(name, s).and_then(|r| if k { r.2 } else { r.3 }),
                    Some((a, b)) => {
                        let den = sum(b, s, k);
                        (den != 0.).then(|| sum(a, s, k) / den)
                    }
                }
            };
            let (value, previous) = (calc(true), calc(false));
            let change = match (value, previous) {
                (Some(v), Some(p)) if p != 0. => Some((v - p) / p),
                _ => None,
            };
            json!({ "slice": s, "value": value, "previous": previous, "change": change })
        })
        .collect();
    Ok(json!({
        "metric": name, "from": super::iso(cur.0), "to": super::iso(cur.1), "slice": slice, "rows": out,
    }))
}
