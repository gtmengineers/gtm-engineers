//! Update first, then answer. A question about the numbers names its tables; the tools behind them are read again when
//! they were last read a while ago, for a short time, and the answer says when each was last updated. A tool that
//! can't be read now doesn't stop the answer: it's given with the date the numbers are from.

use super::{Wh, sync};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

const ADS: &[&str] = &["google_ads", "linkedin_ads", "meta_ads"];
const CRM: &[&str] = &["hubspot", "zoho_crm", "salesforce"];
const SEARCH: &[&str] = &["search_console", "bing_webmaster"];

/// The tools a table's rows come from.
const FROM: &[(&str, &[&str])] = &[
    ("fct_ad_daily", ADS),
    ("dim_campaign", ADS),
    ("fct_ad_search_daily", &["google_ads"]),
    ("fct_search_daily", SEARCH),
    ("fct_search_page_daily", SEARCH),
    ("fct_search_query_daily", SEARCH),
    ("fct_web_daily", &["google_analytics"]),
    ("fct_web_page_daily", &["google_analytics"]),
    ("fct_session", &["clarity"]),
    ("fct_session_page", &["clarity"]),
    ("fct_session_page_daily", &["clarity"]),
    ("deals", CRM),
    ("fct_deal", CRM),
    ("fct_event", CRM),
];

/// How long an answer waits for the tools.
const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

fn words(sql: &str) -> std::collections::HashSet<String> {
    sql.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map(str::to_owned)
        .collect()
}
/// The tools a query's answer comes from.
pub fn sources_of(sql: &str) -> Vec<&'static str> {
    let w = words(sql);
    let mut out: Vec<&'static str> = vec![];
    for (t, s) in FROM {
        if w.contains(*t) {
            out.extend(s.iter().filter(|x| !out.contains(x)).collect::<Vec<_>>());
        }
    }
    // One ad platform named: only that one.
    let named: Vec<&'static str> = out
        .iter()
        .copied()
        .filter(|s| w.contains(*s) || (*s == "meta_ads" && w.contains("facebook_ads")))
        .collect();
    if named.is_empty() { out } else { named }
}

/// Read again after this long: tools with today's numbers sooner than those that count a day at a time.
fn stale_after(source: &str) -> Duration {
    match super::BUILTIN.iter().find(|m| m.source == source) {
        Some(m) if m.every_ms <= super::HOUR => Duration::minutes(10),
        _ => Duration::minutes(60),
    }
}

type Row = (
    String,
    String,
    String,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<String>,
);
async fn read(db: &PgPool, co: &str, sources: &[&str]) -> Vec<Row> {
    sqlx::query_as(
        "select s.source, d.source_name, s.status, s.last_sync_at,
                (select max(r.started_at) from wh.sync_runs r where r.company_id = s.company_id and r.source = s.source), s.last_error
           from wh.sources s join wh_mart.dim_source d on d.company_id = s.company_id and d.source = s.source
          where s.company_id::text = $1 and s.source = any($2) and s.enabled order by s.source",
    )
    .bind(co)
    .bind(sources)
    .fetch_all(db)
    .await
    .unwrap_or_else(|e| {
        eprintln!("[warehouse] freshness {co}: {e}");
        vec![]
    })
}

/// Read again what is old, then say when each tool was last updated (`tz`: the company's own time zone).
pub async fn update(wh: &Wh, co: &str, tz: &str, sources: &[&'static str]) -> Vec<Value> {
    if sources.is_empty() {
        return vec![];
    }
    let now = Utc::now();
    let was = read(&wh.db, co, sources).await;
    let mut runs = tokio::task::JoinSet::new();
    for (source, _, status, synced, tried, _) in &was {
        let old = synced.is_none_or(|t| now - t > stale_after(source));
        // Just tried and failed: not again for a few minutes, or every question would wait for it.
        let tried_now = tried.is_some_and(|t| now - t < Duration::minutes(5));
        if old && !tried_now && !matches!(status.as_str(), "loading_history" | "paused") {
            let (wh, co, source) = (wh.clone(), co.to_owned(), source.clone());
            // Its own task: it finishes, and is there for the next question, when this one stops waiting.
            runs.spawn(async move {
                let r = tokio::spawn(async move { wh.run_sync(&co, &source).await }).await;
                if let Ok(Err(e)) = r {
                    eprintln!("[warehouse] update: {e}");
                }
            });
        }
    }
    let waited = !runs.is_empty();
    if waited {
        let _ =
            tokio::time::timeout(WAIT, async { while runs.join_next().await.is_some() {} }).await;
    }
    let is = if waited {
        read(&wh.db, co, sources).await
    } else {
        was
    };
    say(is, tz)
}

fn say(rows: Vec<Row>, tz: &str) -> Vec<Value> {
    rows.into_iter()
        .map(|(source, name, status, synced, _, error)| {
            let up = synced.is_some_and(|t| Utc::now() - t <= stale_after(&source));
            let mut v = json!({
                "tool": name,
                "lastUpdated": synced.and_then(|t| local(t, tz)),
                "upToDate": up,
            });
            if status == "loading_history" || synced.is_none() {
                v["note"] = json!("Its history is still coming in: earlier days can be missing");
            } else if !up {
                v["note"] = json!(match error {
                    Some(e) => format!("Couldn't be updated now: {}", sync::plain(&e)),
                    None => "Couldn't be updated in time: say when it was last updated".into(),
                });
            }
            v
        })
        .collect()
}

/// "29 Dec 2026, 6:10 PM", where the company is.
fn local(t: DateTime<Utc>, tz: &str) -> Option<String> {
    let ts = jiff::Timestamp::from_millisecond(t.timestamp_millis()).ok()?;
    let off = jiff::tz::TimeZone::get(tz)
        .map(|z| i64::from(z.to_offset(ts).seconds()))
        .unwrap_or(0);
    Some(
        (t + Duration::seconds(off))
            .format("%-d %b %Y, %-I:%M %p")
            .to_string(),
    )
}

/// Read one tool now, whenever it was last read (not twice within a minute). Waits a short time for it.
pub async fn now(wh: &Wh, co: &str, tz: &str, source: &str) -> Option<Value> {
    let row = read(&wh.db, co, &[source]).await.into_iter().next()?;
    if row.4.is_none_or(|t| Utc::now() - t > Duration::minutes(1)) {
        let (w, c, s) = (wh.clone(), co.to_owned(), source.to_owned());
        let run = tokio::spawn(async move { w.run_sync(&c, &s).await });
        let _ = tokio::time::timeout(WAIT, run).await;
    }
    let row = read(&wh.db, co, &[source]).await;
    say(row, tz).into_iter().next()
}

/// Bookings and posts are kept by their own readers: when each was last read. A post's numbers are read once a day
/// (it costs), so a question never reads them again: it says from when they are.
pub async fn calendars_and_posts(db: &PgPool, co: &str, tz: &str, sql: &str) -> Vec<Value> {
    let w = words(sql);
    let mut out = vec![];
    if w.contains("fct_booking") {
        let rows: Vec<(String, DateTime<Utc>, Option<String>)> = sqlx::query_as(
            "select r.source, r.last_at, r.last_error from calendar_reads r join connections c on c.company_id = r.company_id and c.tool_key = r.source and c.status = 'active'
              where r.company_id::text = $1 order by 1",
        )
        .bind(co)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        for (s, at, error) in rows {
            let up = error.is_none() && Utc::now() - at < Duration::hours(1);
            let mut v = json!({ "tool": if s == "calendly" { "Calendly" } else { "Cal.com" }, "lastUpdated": local(at, tz), "upToDate": up });
            if let Some(e) = error {
                v["note"] = json!(e);
            }
            out.push(v);
        }
    }
    if w.contains("fct_post") || w.contains("fct_email_campaign") {
        let rows: Vec<(String, Option<DateTime<Utc>>)> = sqlx::query_as(
            "select platform, max(last_at) from post_accounts where company_id::text = $1 and enabled group by 1 order by 1",
        )
        .bind(co)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        for (p, at) in rows {
            out.push(json!({ "tool": format!("{p} posts"), "lastUpdated": at.and_then(|t| local(t, tz)),
                             "upToDate": at.is_some_and(|t| Utc::now() - t < Duration::hours(26)), "note": "Read once a day" }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_are_the_companys() {
        let t = "2026-12-29T23:10:00Z".parse().expect("time");
        assert_eq!(
            local(t, "America/New_York").as_deref(),
            Some("29 Dec 2026, 6:10 PM")
        );
    }
    #[test]
    fn a_query_says_which_tools_it_needs() {
        assert_eq!(
            sources_of("select sum(spend) from wh_mart.fct_ad_daily"),
            ADS
        );
        assert_eq!(
            sources_of("select * from wh_mart.fct_ad_daily where platform = 'facebook_ads'"),
            ["meta_ads"]
        );
        assert_eq!(
            sources_of(
                "select 1 from wh_mart.fct_session_page v join wh_mart.fct_web_page_daily w using (url_path)"
            ),
            ["google_analytics", "clarity"]
        );
        assert!(sources_of("select * from wh_mart.fct_post").is_empty());
    }
}
