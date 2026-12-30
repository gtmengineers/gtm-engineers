//! Answer first, update behind. A question about the numbers names its tables; what is saved answers at once, with when
//! each tool was last updated, and the tools last read a while ago are read again behind it ([`answer_first`]). Only a
//! tool with nothing saved yet is waited for, a short time. Where nobody could be told of a change afterwards, old tools
//! are read again before the answer instead ([`update`]). A tool that can't be read never stops the answer.

use super::{Wh, sync};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

const ADS: &[&str] = &["google_ads", "linkedin_ads", "meta_ads"];
const CRM: &[&str] = &["hubspot", "zoho_crm", "salesforce"];
const SEARCH: &[&str] = &["search_console", "bing_webmaster"];

/// The tools a table's rows come from.
const FROM: &[(&str, &[&str])] = &[
    (
        "fct_daily_number",
        &[
            "google_ads",
            "linkedin_ads",
            "meta_ads",
            "search_console",
            "bing_webmaster",
            "google_analytics",
            "clarity",
            "hubspot",
            "zoho_crm",
            "salesforce",
        ],
    ),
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

/// The other tools a query on their records is about: the ones it names, or all of them when they are few.
pub async fn app_sources(db: &PgPool, co: &str, sql: &str) -> Vec<String> {
    if !words(sql).contains("fct_tool_record") {
        return vec![];
    }
    let all: Vec<(String, String)> = sqlx::query_as(
        "select s.source, d.source_name from wh.sources s join wh_mart.dim_source d on d.company_id = s.company_id and d.source = s.source
          where s.company_id::text = $1 and s.enabled and (s.source like 'app:%' or s.source in ('hubspot', 'zoho_crm', 'salesforce')) order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .unwrap_or_else(|e| {
        eprintln!("[warehouse] other tools {co}: {e}");
        vec![]
    });
    let q = sql.to_lowercase();
    let named: Vec<String> = all
        .iter()
        .filter(|(s, n)| q.contains(&n.to_lowercase()) || q.contains(s.as_str()))
        .map(|x| x.0.clone())
        .collect();
    // Each update uses the company's calls: a question about none in particular reads three at most.
    if named.is_empty() && all.len() <= 3 {
        return all.into_iter().map(|x| x.0).collect();
    }
    named
}

/// Read again after this long: tools with today's numbers sooner than those that count a day at a time.
fn stale_after(source: &str) -> Duration {
    if ADS.contains(&source) || CRM.contains(&source) {
        Duration::minutes(10)
    } else {
        Duration::minutes(60)
    }
}

type Row = (
    String,
    String,
    String,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<String>,
    bool,
);
/// Source, name, status, last updated, last tried, last error, whether it is being read now.
async fn read(db: &PgPool, co: &str, sources: &[&str]) -> Vec<Row> {
    sqlx::query_as(
        "select s.source, d.source_name, s.status, s.last_sync_at,
                (select max(r.started_at) from wh.sync_runs r where r.company_id = s.company_id and r.source = s.source), s.last_error,
                coalesce(s.lease_until > now(), false)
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
pub async fn update(wh: &Wh, co: &str, tz: &str, sources: &[&str]) -> Vec<Value> {
    go(wh, co, tz, sources, false).await.0
}

/// Say when each tool was last updated, from what is saved, and read the old ones again behind the answer: those come
/// back too, for [`since`] to tell when they're done.
pub async fn answer_first(
    wh: &Wh,
    co: &str,
    tz: &str,
    sources: &[&str],
) -> (Vec<Value>, Vec<String>) {
    go(wh, co, tz, sources, true).await
}

async fn go(
    wh: &Wh,
    co: &str,
    tz: &str,
    sources: &[&str],
    behind_it: bool,
) -> (Vec<Value>, Vec<String>) {
    if sources.is_empty() {
        return (vec![], vec![]);
    }
    let now = Utc::now();
    let was = read(&wh.db, co, sources).await;
    let mut runs = tokio::task::JoinSet::new();
    let mut behind = vec![];
    for (source, _, status, synced, tried, _, running) in &was {
        let old = synced.is_none_or(|t| now - t > stale_after(source));
        // Just tried and failed: not again for a few minutes, or every question would wait for it.
        let tried_now = tried.is_some_and(|t| now - t < Duration::minutes(5));
        let start = old
            && !tried_now
            && !running
            && !matches!(status.as_str(), "loading_history" | "paused");
        if !start && !(old && *running) {
            continue;
        }
        if behind_it && synced.is_some() {
            // The source's own booked job, now: it carries on whatever happens to this answer.
            if start && let Err(e) = sync::book(&wh.db, co, source, now).await {
                eprintln!("[warehouse] update {source}: {e}");
                continue;
            }
            behind.push(source.clone());
            continue;
        }
        let (wh, co, source, running) = (wh.clone(), co.to_owned(), source.clone(), *running);
        // Its own task: it finishes, and is there for the next question, when this one stops waiting.
        runs.spawn(async move {
            if running {
                return ended(&wh.db, &co, &source).await;
            }
            let r = tokio::spawn(async move { wh.run_sync(&co, &source).await }).await;
            if let Ok(Err(e)) = r {
                eprintln!("[warehouse] update: {e}");
            }
        });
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
    let mut said = say(is, tz, &behind);
    for l in still_coming(&wh.db, co).await {
        for v in said.iter_mut().filter(|v| v["tool"] == l["tool"]) {
            v["notAllIn"] = l["say"].clone();
        }
    }
    (said, behind)
}

/// Large CRMs whose older records aren't in: how many of how many are, whether the rest is being copied, waits for next
/// month's free calls, was left out, or waits for the person to choose; and the calls it needs.
pub async fn still_coming(db: &PgPool, co: &str) -> Vec<Value> {
    type Large = (String, Value, Option<String>, bool, i64, i64, bool);
    let rows: Result<Vec<Large>, _> = sqlx::query_as(
        "select s.source, s.cursor->'rest', s.older, coalesce((s.cursor->>'paused')::boolean, false),
                (select count(*) from wh.raw r where r.company_id = s.company_id and r.source = s.source and r.object = 'company'),
                (select count(*) from wh.raw r where r.company_id = s.company_id and r.source = s.source and r.object = 'contact'),
                coalesce((s.cursor->>'direct')::boolean, false)
           from wh.sources s where s.company_id::text = $1 and s.enabled and s.cursor ? 'rest'",
    )
    .bind(co)
    .fetch_all(db)
    .await;
    let rows = rows.unwrap_or_else(|e| {
        eprintln!("[warehouse] still coming {co}: {e}");
        vec![]
    });
    let mut out = vec![];
    for (source, rest, chose, paused, companies, contacts, direct) in rows {
        let Some(rest) = rest.as_object() else {
            continue;
        };
        let calls = super::connectors::hubspot::calls_left(rest);
        let few = calls + rest.get("pages").and_then(Value::as_i64).unwrap_or(0)
            <= super::connectors::hubspot::OLDER_CALLS;
        let state = match chose.as_deref() {
            Some("recent") => "recent",
            None if direct => "copying",
            None if !few => "ask",
            _ if paused => "paused",
            _ => "copying",
        };
        for what in rest["list"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let have = if what == "companies" {
                companies
            } else {
                contacts
            };
            let total = rest["totals"][what].as_i64().unwrap_or(have).max(have);
            let older = match state {
                "copying" => "The older ones are being copied now.",
                "paused" => {
                    "The older ones go on next month: half of this month's free Composio calls are used."
                }
                _ => {
                    "The older ones aren't copied: Data in the app shows what that takes and has the choice."
                }
            };
            out.push(json!({ "source": source, "tool": "HubSpot", "what": what, "have": have, "total": total, "state": state, "calls": calls,
                "say": format!("HubSpot has {total} {what}; {have} are in, those active in the last 3 months first. {older} Never give {have} as how many {what} there are, and say an answer about {what} is based on the ones that are in") }));
        }
    }
    out
}

/// Waits until a source another run is reading now has been read.
async fn ended(db: &PgPool, co: &str, source: &str) {
    while read(db, co, &[source]).await.iter().any(|r| r.6) {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

/// What came of a source's update behind an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Since {
    /// Updated: its name and when.
    Updated(String, DateTime<Utc>),
    /// Still on its way.
    Going,
    /// It couldn't be read, or isn't connected any more.
    Not,
}
/// What came of `source`'s update since `at`.
pub async fn since(db: &PgPool, co: &str, source: &str, at: DateTime<Utc>) -> Since {
    let Some((_, name, _, synced, ..)) = read(db, co, &[source]).await.into_iter().next() else {
        return Since::Not;
    };
    if let Some(t) = synced.filter(|t| *t > at) {
        return Since::Updated(name, t);
    }
    let failed: bool = sqlx::query_scalar(
        "select exists (select 1 from wh.sync_runs where company_id::text = $1 and source = $2 and status = 'failed' and finished_at >= $3)",
    )
    .bind(co)
    .bind(source)
    .bind(at)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    if failed { Since::Not } else { Since::Going }
}

/// Said with a tool being read again behind the answer.
const UPDATING: &str = "An update is running now: these are the numbers from lastUpdated. If they change, the person is told here by itself";

fn say(rows: Vec<Row>, tz: &str, behind: &[String]) -> Vec<Value> {
    rows.into_iter()
        .map(|(source, name, status, synced, _, error, _)| {
            let up = synced.is_some_and(|t| Utc::now() - t <= stale_after(&source));
            let mut v = json!({
                "tool": name,
                "lastUpdated": synced.and_then(|t| local(t, tz)),
                "upToDate": up,
            });
            if behind.contains(&source) {
                v["updating"] = json!(true);
                v["note"] = json!(UPDATING);
            } else if status == "loading_history" || (synced.is_none() && error.is_none()) {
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
pub fn local(t: DateTime<Utc>, tz: &str) -> Option<String> {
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
    say(row, tz, &[]).into_iter().next()
}

/// The signed-in calendars and what is known of each: its source, name, when it was last read, and whether it has been
/// read at all. (`last_at` is set as a read starts.)
async fn calendars(db: &PgPool, co: &str) -> Vec<(String, Option<DateTime<Utc>>, bool, bool)> {
    sqlx::query_as(
        "select c.tool_key, r.last_at, r.covers_from is not null, r.last_error is not null
           from connections c left join calendar_reads r on r.company_id = c.company_id and r.source = c.tool_key
          where c.company_id::text = $1 and c.tool_key in ('calendly', 'cal-com') and c.status = 'active' order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .unwrap_or_else(|e| {
        eprintln!("[warehouse] calendars {co}: {e}");
        vec![]
    })
}
/// The calendars to read again behind an answer, last read longer ago than `old`; None when one has nothing saved yet,
/// so they're read before it.
pub async fn calendars_behind(db: &PgPool, co: &str, old: Duration) -> Option<Vec<String>> {
    let all = calendars(db, co).await;
    let due = |at: &Option<DateTime<Utc>>| at.is_none_or(|t| Utc::now() - t >= old);
    if all.iter().any(|(_, at, saved, _)| !saved && due(at)) {
        return None;
    }
    Some(all.into_iter().filter(|c| due(&c.1)).map(|c| c.0).collect())
}
/// What came of a calendar's read since `at` (asked once the read is over).
pub async fn calendar_since(db: &PgPool, co: &str, source: &str, at: DateTime<Utc>) -> Since {
    match calendars(db, co).await.into_iter().find(|c| c.0 == source) {
        Some((_, Some(t), _, false)) if t > at => Since::Updated(calendar_name(source).into(), t),
        _ => Since::Not,
    }
}
pub fn is_calendar(source: &str) -> bool {
    matches!(source, "calendly" | "cal-com")
}
fn calendar_name(source: &str) -> &'static str {
    if source == "calendly" {
        "Calendly"
    } else {
        "Cal.com"
    }
}
/// The calendars among `said` that are being read again behind the answer say so.
pub fn mark_calendars(said: &mut [Value], behind: &[String]) {
    for v in said {
        if behind.iter().any(|b| v["tool"] == calendar_name(b)) {
            v["updating"] = json!(true);
            v["note"] = json!(UPDATING);
        }
    }
}

/// Bookings and posts are kept by their own readers: when each was last read. A post's numbers are read once a day
/// (it costs), so a question never reads them again: it says from when they are.
pub async fn calendars_and_posts(db: &PgPool, co: &str, tz: &str, sql: &str) -> Vec<Value> {
    let w = words(sql);
    let mut out = vec![];
    if w.contains("fct_booking") || w.contains("fct_daily_number") {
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
            let mut v =
                json!({ "tool": calendar_name(&s), "lastUpdated": local(at, tz), "upToDate": up });
            if let Some(e) = error {
                v["note"] = json!(e);
            }
            out.push(v);
        }
    }
    if w.contains("fct_post") || w.contains("fct_email_campaign") || w.contains("fct_daily_number")
    {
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
