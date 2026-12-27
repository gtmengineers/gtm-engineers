//! Search Console as Google shows it (Node `pipeline/search/gsc-report.ts` and `lib/gsc-window.ts`): one range like
//! Google's own chips, ending Pacific yesterday, against the period before. The warehouse first (what Results reads),
//! live only while it has nothing recent. Also checks the connected property covers where the site lives.

use super::Search;
use super::gsc::{self, Row};
use crate::toolkit::js;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{Value, json};
use sqlx::Row as _;

pub fn range_days(r: &str) -> Option<i64> {
    match r {
        "7d" => Some(7),
        "28d" => Some(28),
        "3m" => Some(90),
        "16m" => Some(486),
        _ => None,
    }
}

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_default()
}
pub fn add_days(s: &str, n: i64) -> String {
    gsc::iso(d(s) + Duration::days(n))
}
pub fn days_between(a: &str, b: &str) -> i64 {
    (d(b) - d(a)).num_days()
}

/// Today's date in Pacific time (Search Console's own calendar).
pub fn pacific_today(now: DateTime<Utc>) -> String {
    let ts = jiff::Timestamp::from_millisecond(now.timestamp_millis())
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    match jiff::tz::TimeZone::get("America/Los_Angeles") {
        Ok(tz) => ts.to_zoned_datetime(tz).strftime("%Y-%m-%d").to_string(),
        Err(_) => now.format("%Y-%m-%d").to_string(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub days: i64,
    pub start: String,
    pub end: String,
    pub b_start: String,
    pub b_end: String,
    pub partial_end: bool,
}
/// N days ending Pacific yesterday, or on `last_data` when that's earlier.
pub fn gsc_window(days: i64, now: DateTime<Utc>, last_data: Option<&str>) -> Window {
    let today = pacific_today(now);
    let mut end = add_days(&today, -1);
    if let Some(l) = last_data.filter(|l| *l < end.as_str()) {
        end = l.to_owned();
    }
    let start = add_days(&end, -(days - 1));
    let b_end = add_days(&start, -1);
    let b_start = add_days(&b_end, -(days - 1));
    let partial_end = end >= add_days(&today, -2);
    Window {
        days,
        start,
        end,
        b_start,
        b_end,
        partial_end,
    }
}

/// Is "the period before" fair to compare with? `first_day` = the earliest day with any data.
pub fn compare_ok(
    w: &Window,
    before_days: &[String],
    now_days: &[String],
) -> (bool, Option<String>) {
    let mut in_before: Vec<&String> = before_days
        .iter()
        .filter(|x| x.as_str() >= w.b_start.as_str() && x.as_str() <= w.b_end.as_str())
        .collect();
    in_before.sort();
    let mut all: Vec<&String> = in_before.iter().copied().chain(now_days.iter()).collect();
    all.sort();
    let first = all.first().map(|x| (*x).clone());
    if in_before.is_empty() {
        return (false, first);
    }
    let slack = 2.max((w.days as f64 * 0.1).floor() as i64);
    (days_between(&w.b_start, in_before[0]) <= slack, first)
}

fn totals(rows: &[&Row]) -> Value {
    let t = gsc::total(rows);
    json!({ "clicks": t.clicks, "impressions": t.impressions, "ctr": t.ctr, "position": t.position })
}
fn r1(n: f64) -> f64 {
    js::round(n * 10.) / 10.
}
/// One line per query or page; changes only when the period before is fair to compare with.
pub fn lines(now: &[Row], before: &[Row], ok: bool) -> Vec<Value> {
    let prev: std::collections::HashMap<&str, &Row> =
        before.iter().map(|r| (r.keys[0].as_str(), r)).collect();
    let mut out: Vec<&Row> = now.iter().collect();
    out.sort_by(|a, b| {
        b.clicks
            .partial_cmp(&a.clicks)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.impressions
                    .partial_cmp(&a.impressions)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    out.iter()
        .map(|r| {
            let p = prev.get(r.keys[0].as_str());
            json!({
                "key": r.keys[0], "clicks": r.clicks, "impressions": r.impressions, "ctr": r1(r.ctr * 100.), "position": r1(r.position),
                "dClicks": if ok { json!(r.clicks - p.map_or(0., |p| p.clicks)) } else { Value::Null },
                "dPosition": match (ok, p) { (true, Some(p)) => json!(r1(r.position - p.position)), _ => Value::Null },
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn assemble(
    range: &str,
    w: &Window,
    days: &[Row],
    before: &[Row],
    q: &[Row],
    qb: &[Row],
    p: &[Row],
    pb: &[Row],
    source: &str,
    synced_to: Option<Option<String>>,
) -> Value {
    let mut sorted: Vec<&Row> = days.iter().collect();
    sorted.sort_by(|a, b| a.keys[0].cmp(&b.keys[0]));
    let day_vals: Vec<Value> = sorted
        .iter()
        .map(|r| {
            let mut t = totals(&[r]);
            let mut o = serde_json::Map::new();
            o.insert("date".into(), json!(r.keys[0]));
            if let Value::Object(m) = t.take() {
                o.extend(m);
            }
            Value::Object(o)
        })
        .collect();
    let has = |rs: &[Row]| {
        rs.iter()
            .filter(|r| r.impressions > 0.)
            .map(|r| r.keys[0].clone())
            .collect::<Vec<_>>()
    };
    let (ok, first) = compare_ok(w, &has(before), &has(days));
    let all_days: Vec<&Row> = days.iter().collect();
    let all_before: Vec<&Row> = before.iter().collect();
    let mut v = json!({
        "range": range, "start": w.start, "end": w.end, "totals": totals(&all_days), "before": totals(&all_before),
        "days": day_vals, "queries": lines(q, qb, ok), "pages": lines(p, pb, ok), "firstDay": sorted.first().map(|r| r.keys[0].clone()),
        "compare": { "ok": ok, "firstDay": first, "bStart": w.b_start, "bEnd": w.b_end },
        "partialEnd": source == "live" && w.partial_end, "source": source,
    });
    if let Some(s) = synced_to {
        v["syncedTo"] = json!(s);
    }
    super::norm(v)
}

/// Live: straight from Search Console with Google's fresh days included.
pub async fn report(
    s: &Search,
    company: &str,
    site: &str,
    range: &str,
    now: DateTime<Utc>,
) -> Result<Value, gsc::ToolError> {
    let w = gsc_window(range_days(range).unwrap_or(28), now, None);
    let q = |a: &str, b: &str, dim: &'static str, max: usize| {
        let (a, b) = (d(a), d(b));
        async move { gsc::query(s, company, site, a, b, &[dim], max, &[], true).await }
    };
    let (days, before, qn, qb, pn, pb) = futures::try_join!(
        q(&w.start, &w.end, "date", 1000),
        q(&w.b_start, &w.b_end, "date", 1000),
        q(&w.start, &w.end, "query", 25000),
        q(&w.b_start, &w.b_end, "query", 25000),
        q(&w.start, &w.end, "page", 5000),
        q(&w.b_start, &w.b_end, "page", 5000),
    )?;
    Ok(assemble(
        range, &w, &days, &before, &qn, &qb, &pn, &pb, "live", None,
    ))
}

/// The warehouse's Search Console (final data, as Results reads it). None while it has nothing recent.
pub async fn warehouse_report(
    s: &Search,
    company: &str,
    range: &str,
    now: DateTime<Utc>,
) -> Result<Option<(Value, Option<String>)>, sqlx::Error> {
    let mut tx = s.db.begin().await?;
    sqlx::query("set local role wh_reader")
        .execute(&mut *tx)
        .await?;
    sqlx::query("select set_config('app.company_id', $1, true)")
        .bind(company)
        .execute(&mut *tx)
        .await?;
    let src = sqlx::query("select status, cursor->>'site' as site from wh.sources where source = 'search_console' and enabled")
        .fetch_optional(&mut *tx)
        .await?;
    let Some(src) = src else {
        return Ok(None);
    };
    let property: Option<String> = src.try_get("site")?;
    let last: Option<String> = sqlx::query_scalar(
        "select max(day)::text as d from wh.metrics_daily where source = 'search_console' and dims_key = ''",
    )
    .fetch_one(&mut *tx)
    .await?;
    let Some(last) = last.filter(|l| l.as_str() >= add_days(&pacific_today(now), -8).as_str())
    else {
        return Ok(None);
    };
    let w = gsc_window(range_days(range).unwrap_or(28), now, Some(&last));
    let pivot = |cond: &str, key: &str| {
        format!(
            "with r as (
        select day, {key} as k,
          sum(value) filter (where metric = 'clicks') as c, sum(value) filter (where metric = 'impressions') as i, max(value) filter (where metric = 'position') as p
        from wh.metrics_daily where {cond} and day between $1::date and $3::date
        group by day, source, dims_key, k)
      select k,
        coalesce(sum(c) filter (where day >= $2::date), 0)::float8 as c1, coalesce(sum(i) filter (where day >= $2::date), 0)::float8 as i1,
        (sum(p * i) filter (where day >= $2::date) / nullif(sum(i) filter (where day >= $2::date and p is not null), 0))::float8 as p1,
        coalesce(sum(c) filter (where day < $2::date), 0)::float8 as c0, coalesce(sum(i) filter (where day < $2::date), 0)::float8 as i0,
        (sum(p * i) filter (where day < $2::date) / nullif(sum(i) filter (where day < $2::date and p is not null), 0))::float8 as p0
      from r group by k"
        )
    };
    let row = |k: String, c: f64, i: f64, p: Option<f64>| Row {
        keys: vec![k],
        clicks: c,
        impressions: i,
        ctr: if i != 0. { c / i } else { 0. },
        position: p.unwrap_or(0.),
    };
    let split = |rows: Vec<sqlx::postgres::PgRow>| -> (Vec<Row>, Vec<Row>) {
        let (mut cur, mut prev) = (vec![], vec![]);
        for r in rows {
            let Some(k): Option<String> = r.try_get("k").ok().flatten() else {
                continue;
            };
            let g = |n: &str| r.try_get::<Option<f64>, _>(n).ok().flatten();
            let (c1, i1, c0, i0) = (
                g("c1").unwrap_or(0.),
                g("i1").unwrap_or(0.),
                g("c0").unwrap_or(0.),
                g("i0").unwrap_or(0.),
            );
            if i1 > 0. || c1 > 0. {
                cur.push(row(k.clone(), c1, i1, g("p1")));
            }
            if i0 > 0. || c0 > 0. {
                prev.push(row(k, c0, i0, g("p0")));
            }
        }
        (cur, prev)
    };
    let day_rows = sqlx::query(
        "select day::text as d,
        coalesce(sum(value) filter (where metric = 'clicks'), 0)::float8 as c, coalesce(sum(value) filter (where metric = 'impressions'), 0)::float8 as i,
        (max(value) filter (where metric = 'position'))::float8 as p
      from wh.metrics_daily where source = 'search_console' and dims_key = '' and day between $1::date and $2::date group by day",
    )
    .bind(&w.b_start)
    .bind(&w.end)
    .fetch_all(&mut *tx)
    .await?;
    let (mut days, mut before) = (vec![], vec![]);
    for r in day_rows {
        let dd: String = r.try_get("d")?;
        let x = row(
            dd.clone(),
            r.try_get("c")?,
            r.try_get("i")?,
            r.try_get("p")?,
        );
        if dd >= w.start {
            days.push(x);
        } else {
            before.push(x);
        }
    }
    let args = |sql: String| sql;
    let qrows = sqlx::query(&args(pivot(
        "source in ('search_console', 'search_console_week') and dims ? 'query'",
        "dims->>'query'",
    )))
    .bind(&w.b_start)
    .bind(&w.start)
    .bind(&w.end)
    .fetch_all(&mut *tx)
    .await?;
    let prows = sqlx::query(&pivot(
        "source = 'search_console' and dims ? 'page' and not dims ? 'query'",
        "dims->>'page'",
    ))
    .bind(&w.b_start)
    .bind(&w.start)
    .bind(&w.end)
    .fetch_all(&mut *tx)
    .await?;
    tx.rollback().await?;
    let (q, qb) = split(qrows);
    let (p, pb) = split(prows);
    let v = assemble(
        range,
        &w,
        &days,
        &before,
        &q,
        &qb,
        &p,
        &pb,
        "warehouse",
        Some(Some(last)),
    );
    Ok(Some((v, property)))
}

/// Search Console queries for suggestions: the warehouse's last 28 days, else one live read. Empty when not connected.
pub async fn recent_queries(
    s: &Search,
    company: &str,
    domain: &str,
    now: DateTime<Utc>,
) -> Vec<Value> {
    if let Ok(Some((wh, _))) = warehouse_report(s, company, "28d", now).await {
        return wh["queries"].as_array().cloned().unwrap_or_default();
    }
    let Ok(Some(site)) = gsc::property_for(s, company, domain).await else {
        return vec![];
    };
    let w = gsc_window(28, now, None);
    match gsc::query(
        s,
        company,
        &site.site_url,
        d(&w.start),
        d(&w.end),
        &["query"],
        5000,
        &[],
        false,
    )
    .await
    {
        Ok(rows) => super::norm(Value::Array(lines(&rows, &[], false)))
            .as_array()
            .cloned()
            .unwrap_or_default(),
        Err(_) => vec![],
    }
}

/// Does the connected property cover the address the site really lives on? A plain sentence, or None when fine.
pub async fn property_check(s: &Search, site: &str, property: &str) -> Option<String> {
    if property.is_empty() || property.starts_with("sc-domain:") {
        return None;
    }
    let host = |u: &str| {
        url::Url::parse(u)
            .ok()
            .map(|x| {
                x.host_str().unwrap_or("").to_lowercase()
                    + &x.port().map(|p| format!(":{p}")).unwrap_or_default()
            })
            .unwrap_or_default()
    };
    let want = host(property);
    let start = if super::quality::has_scheme(site) {
        site.to_owned()
    } else {
        format!("https://{site}")
    };
    let lives = host(&super::sitemap::follow(s, &start, 8).await?);
    if lives.is_empty() || want.is_empty() || lives == want {
        return None;
    }
    let bare = lives.strip_prefix("www.").unwrap_or(&lives);
    Some(format!(
        "Your site lives at {lives}, but the Search Console property connected is {} · most of your data is under {lives}. In Search Console, add a Domain property for {bare} (covers both), then pick it on Connections.",
        property.strip_suffix('/').unwrap_or(property)
    ))
}
