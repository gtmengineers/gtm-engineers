//! Schedules: Node's 25 crontab lines (plus Rust's own: suggest_tick) (`pipeline/worker.ts`), same UTC times, run by one instance.
//!
//! Differences from graphile-worker, on purpose (cleanup.md 4.1):
//! - A schedule whose last run is still running is skipped, never started twice at once.
//! - After downtime (or the computer asleep), a schedule with a fill window runs once for the latest missed slot, not
//!   once per missed slot, and not at all past the window. The daily jobs at fixed UTC hours have a 12-hour window, so
//!   a laptop asleep at 02:25 UTC still gets its warehouse sync when it wakes that day.
//!
//! Only the instance holding the cron advisory lock adds scheduled jobs; the others take over if it goes away.

use crate::NewJob;
use chrono::{DateTime, Datelike, Duration as Span, DurationRound, Timelike, Utc};
use serde_json::json;
use sqlx::PgPool;

/// Node's crontab, line for line. `?fill=` is graphile's backfill window.
pub const CRONTAB: &str = "\
* * * * * minute_tick
* * * * * b_tick
*/10 * * * * b_health
25 * * * * page_watch_tick
* * * * * ad_writes_tick
35 * * * * ad_buyer_tick
10 7 * * 2 pr_guest_links
*/10 * * * * capi_tick
25 2 * * * wh_daily ?fill=12h
*/30 * * * * connections_refresh
*/15 * * * * schedules_tick ?fill=1h
*/5 * * * * table_sources
20 * * * * table_refresh
7,22,37,52 * * * * sender_poll
*/5 * * * * outbound_reply_poll
5 7 * * * outbound_rules ?fill=12h
0 6 * * * outbound_ramp ?fill=12h
30 5 * * * outbound_health ?fill=12h
30 6 * * * abm_ads_sync ?fill=12h
35 * * * * abm_provider_sync
10 2 * * * abm_score ?fill=12h
0 5 * * 1 abm_signals_refresh ?fill=12h
20 * * * * pr_rescan
40 6 * * * pr_angles ?fill=12h
15 9 * * * pr_followups ?fill=12h
0 8 * * 1 pr_coverage ?fill=12h
*/15 * * * * abm_programs
*/5 * * * * abm_flow_sync
*/30 * * * * suggest_tick
10,40 * * * * posts_tick
";

const LOCK: i64 = 8_190_190;

#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub task: String,
    fields: [Vec<u32>; 5], // minute, hour, day of month, month, day of week (0 = Sunday)
    pub fill: Option<Span>,
}

impl Schedule {
    pub fn parse(line: &str) -> Result<Schedule, String> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [mi, h, dom, mo, dow, task, rest @ ..] = parts.as_slice() else {
            return Err(format!("cron line needs 5 fields and a task: {line}"));
        };
        let fill = match rest {
            [] => None,
            [opt] => Some(parse_span(
                opt.strip_prefix("?fill=")
                    .ok_or_else(|| format!("unknown option {opt}"))?,
            )?),
            _ => return Err(format!("too many parts: {line}")),
        };
        let dow: Vec<u32> = field(dow, 0, 7)?.into_iter().map(|d| d % 7).collect();
        Ok(Schedule {
            task: (*task).into(),
            fields: [
                field(mi, 0, 59)?,
                field(h, 0, 23)?,
                field(dom, 1, 31)?,
                field(mo, 1, 12)?,
                dow,
            ],
            fill,
        })
    }

    pub fn matches(&self, t: DateTime<Utc>) -> bool {
        let [mi, h, dom, mo, dow] = &self.fields;
        mi.contains(&t.minute())
            && h.contains(&t.hour())
            && dom.contains(&t.day())
            && mo.contains(&t.month())
            && dow.contains(&t.weekday().num_days_from_sunday())
    }

    /// The latest matching minute in (after, upto], if any (searches at most the fill window).
    fn latest_in(&self, after: DateTime<Utc>, upto: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let mut t = minute(upto);
        while t > after {
            if self.matches(t) {
                return Some(t);
            }
            t -= Span::minutes(1);
        }
        None
    }
}

fn field(s: &str, lo: u32, hi: u32) -> Result<Vec<u32>, String> {
    let mut out = vec![];
    for part in s.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, st)) => (
                r,
                st.parse::<u32>().map_err(|_| format!("bad step {part}"))?,
            ),
            None => (part, 1),
        };
        let (a, b) = match range {
            "*" => (lo, hi),
            r => match r.split_once('-') {
                Some((a, b)) => (num(a)?, num(b)?),
                None => (num(r)?, num(r)?),
            },
        };
        if a < lo || b > hi || a > b || step == 0 {
            return Err(format!("out of range: {part}"));
        }
        out.extend((a..=b).step_by(step as usize));
    }
    Ok(out)
}

fn num(s: &str) -> Result<u32, String> {
    s.parse().map_err(|_| format!("not a number: {s}"))
}

fn parse_span(s: &str) -> Result<Span, String> {
    let (n, unit) = s.split_at(s.len().saturating_sub(1));
    let n: i64 = n.parse().map_err(|_| format!("bad fill {s}"))?;
    match unit {
        "m" => Ok(Span::minutes(n)),
        "h" => Ok(Span::hours(n)),
        "d" => Ok(Span::days(n)),
        _ => Err(format!("bad fill unit {s}")),
    }
}

fn minute(t: DateTime<Utc>) -> DateTime<Utc> {
    t.duration_trunc(Span::minutes(1)).unwrap_or(t)
}

pub fn crontab() -> Result<Vec<Schedule>, String> {
    CRONTAB
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(Schedule::parse)
        .collect()
}

/// What to run at `now`: schedules matching this minute that haven't run for it, plus (on start-up) each fill
/// schedule's latest missed slot inside its window. Pure, so a fake clock can test it.
pub fn due<'a>(
    schedules: &'a [Schedule],
    last_run: &dyn Fn(&str) -> Option<DateTime<Utc>>,
    now: DateTime<Utc>,
    starting: bool,
) -> Vec<(&'a Schedule, DateTime<Utc>)> {
    let now = minute(now);
    schedules
        .iter()
        .filter_map(|s| {
            let last = last_run(&s.task);
            if s.matches(now) && last.is_none_or(|l| l < now) {
                return Some((s, now));
            }
            if starting && let Some(fill) = s.fill {
                let from = last.map_or(now - fill, |l| l.max(now - fill));
                return s.latest_in(from, now - Span::minutes(1)).map(|t| (s, t));
            }
            None
        })
        .collect()
}

/// The scheduler loop: holds the cron lock (or waits for it), and once a minute adds what's due as jobs. A database
/// error never ends it: it is logged, the loop waits (1 s doubling to 60 s), takes the lock again and carries on. A
/// gap of more than 2 minutes between ticks (the computer slept) counts as a start: each schedule with a fill window
/// runs once for its latest missed slot (never once per missed slot, never past the window).
pub async fn run(
    db: PgPool,
    schedules: Vec<Schedule>,
    stop: tokio::sync::watch::Receiver<bool>,
) -> Result<(), sqlx::Error> {
    let mut stop = stop;
    let mut backoff = std::time::Duration::from_secs(1);
    let mut last_tick: Option<DateTime<Utc>> = None;
    while !*stop.borrow() {
        match hold(&db, &schedules, &mut stop, &mut last_tick).await {
            Ok(()) => break,
            Err(e) => {
                eprintln!(
                    "gtm cron: database error, trying again in {} s: {e}",
                    backoff.as_secs()
                );
                tokio::select! {
                    _ = tokio::time::sleep(backoff) => {}
                    _ = stop.changed() => break,
                }
                backoff = (backoff * 2).min(std::time::Duration::from_secs(60));
            }
        }
    }
    Ok(())
}

/// Take the lock on one connection and tick every minute until stopped (Ok) or a database error (Err).
async fn hold(
    db: &PgPool,
    schedules: &[Schedule],
    stop: &mut tokio::sync::watch::Receiver<bool>,
    last_tick: &mut Option<DateTime<Utc>>,
) -> Result<(), sqlx::Error> {
    // The lock's connection is closed on an early `?` (a tick's database error) or a cancel, never pooled holding it
    //.
    let held = loop {
        if let Some(l) = gtm_db::lock::SessionLock::try_take(db, LOCK).await? {
            break l;
        }
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(60)) => {}
            _ = stop.changed() => return Ok(()),
        }
    };
    loop {
        let now = Utc::now();
        let starting = last_tick.is_none_or(|t| now - t > Span::minutes(2));
        tick(db, schedules, now, starting).await?;
        *last_tick = Some(now);
        let now = Utc::now();
        let next = minute(now) + Span::minutes(1);
        let wait = (next - now).to_std().unwrap_or_default() + std::time::Duration::from_millis(50);
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = stop.changed() => break,
        }
    }
    held.release().await;
    Ok(())
}

/// One minute: add a job for each due schedule unless its previous run is still running.
pub async fn tick(
    db: &PgPool,
    schedules: &[Schedule],
    now: DateTime<Utc>,
    starting: bool,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String, DateTime<Utc>)> =
        sqlx::query_as("select name, last_run_at from pipeline.cron_runs")
            .fetch_all(db)
            .await?;
    let last = |task: &str| rows.iter().find(|(n, _)| n == task).map(|(_, t)| *t);
    // During the move Node's own crontab schedules the tasks Node runs: only Rust's are scheduled here.
    let node_owned: Vec<String> =
        sqlx::query_scalar("select task from pipeline.task_owner where owner = 'node'")
            .fetch_all(db)
            .await?;
    let schedules: Vec<Schedule> = schedules
        .iter()
        .filter(|s| !node_owned.contains(&s.task))
        .cloned()
        .collect();
    let schedules = &schedules[..];
    let mut added = vec![];
    for (s, slot) in due(schedules, &last, now, starting) {
        let busy: bool = sqlx::query_scalar(
            "select exists (select 1 from pipeline.job_queue where task = $1 and locked_at is not null)",
        )
        .bind(&s.task)
        .fetch_one(db)
        .await?;
        if !busy {
            crate::add(
                db,
                NewJob::new(&s.task, json!({ "_cron": { "ts": slot.to_rfc3339_opts(chrono::SecondsFormat::Millis, true), "backfilled": slot < minute(now) } }))
                    .key(format!("cron:{}", s.task)),
            )
            .await?;
            added.push(s.task.clone());
        }
        sqlx::query(
            "insert into pipeline.cron_runs (name, last_run_at) values ($1, $2)
             on conflict (name) do update set last_run_at = greatest(cron_runs.last_run_at, excluded.last_run_at)",
        )
        .bind(&s.task)
        .bind(slot)
        .execute(db)
        .await?;
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::collections::HashMap;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0)
            .single()
            .expect("time")
    }

    #[test]
    fn parses_all_30_lines() {
        let c = crontab().expect("crontab");
        assert_eq!(c.len(), 30);
        assert_eq!(c.iter().filter(|s| s.fill.is_some()).count(), 11);
    }

    #[test]
    fn one_simulated_week_fires_every_schedule_at_its_times() {
        let c = crontab().expect("crontab");
        let mut last: HashMap<String, DateTime<Utc>> = HashMap::new();
        let mut fired: HashMap<String, Vec<DateTime<Utc>>> = HashMap::new();
        // Monday 14 Dec 2026 00:00 UTC to the next Monday.
        let mut t = at(2026, 12, 14, 0, 0);
        let end = t + Span::days(7);
        while t < end {
            let snapshot = last.clone();
            for (s, slot) in due(&c, &|k| snapshot.get(k).copied(), t, false) {
                fired.entry(s.task.clone()).or_default().push(slot);
                last.insert(s.task.clone(), slot);
            }
            t += Span::minutes(1);
        }
        let n = |k: &str| fired.get(k).map_or(0, Vec::len);
        assert_eq!(n("minute_tick"), 7 * 24 * 60);
        assert_eq!(n("b_tick"), 7 * 24 * 60);
        assert_eq!(n("capi_tick"), 7 * 24 * 6);
        assert_eq!(n("schedules_tick"), 7 * 24 * 4);
        assert_eq!(n("sender_poll"), 7 * 24 * 4);
        assert_eq!(n("connections_refresh"), 7 * 24 * 2);
        assert_eq!(n("ad_buyer_tick"), 7 * 24);
        assert_eq!(n("wh_daily"), 7);
        assert_eq!(fired["wh_daily"][0], at(2026, 12, 14, 2, 25));
        assert_eq!(
            fired["pr_coverage"],
            vec![at(2026, 12, 14, 8, 0)],
            "Mondays 08:00"
        );
        assert_eq!(
            fired["abm_signals_refresh"],
            vec![at(2026, 12, 14, 5, 0)],
            "Mondays 05:00"
        );
        assert_eq!(
            fired["pr_guest_links"],
            vec![at(2026, 12, 15, 7, 10)],
            "Tuesdays 07:10"
        );
        assert_eq!(
            fired["sender_poll"][..4],
            [
                at(2026, 12, 14, 0, 7),
                at(2026, 12, 14, 0, 22),
                at(2026, 12, 14, 0, 37),
                at(2026, 12, 14, 0, 52)
            ]
        );
        assert_eq!(n("page_watch_tick"), 7 * 24);
        assert_eq!(n("b_health"), 7 * 24 * 6);
        assert_eq!(n("suggest_tick"), 7 * 24 * 2);
        assert_eq!(n("posts_tick"), 7 * 24 * 2);
        assert_eq!(fired.len(), 30, "every schedule fired");
    }

    #[test]
    fn after_downtime_fill_schedules_run_once_others_wait() {
        let c = crontab().expect("crontab");
        // Down from Monday 04:00 to 09:30: pr_coverage (Mon 08:00, fill 12h) missed once, schedules_tick (every 15
        // min, fill 1h) missed many times; wh_daily (no fill) not affected; minute_tick runs for this minute only.
        let down = at(2026, 12, 14, 4, 0);
        let now = at(2026, 12, 14, 9, 31);
        let d = due(&c, &|_| Some(down), now, true);
        let names: Vec<&str> = d.iter().map(|(s, _)| s.task.as_str()).collect();
        assert_eq!(names.iter().filter(|n| **n == "pr_coverage").count(), 1);
        assert_eq!(
            names.iter().filter(|n| **n == "schedules_tick").count(),
            1,
            "once, not once per missed slot"
        );
        assert!(
            d.iter()
                .any(|(s, t)| s.task == "pr_coverage" && *t == at(2026, 12, 14, 8, 0))
        );
        assert!(
            d.iter()
                .any(|(s, t)| s.task == "abm_signals_refresh" && *t == at(2026, 12, 14, 5, 0))
        );
        assert!(
            names.contains(&"outbound_ramp"),
            "06:00 daily: one catch-up inside its 12 h window"
        );
        // Asleep past the window: the daily job is skipped (its deadline passed), not run late.
        let late = at(2026, 12, 14, 19, 1);
        let d = due(&c, &|_| Some(down), late, true);
        assert!(!d.iter().any(|(s, _)| s.task == "outbound_ramp"));
        // Already run for this slot: nothing again.
        assert!(due(&c, &|_| Some(now), now, true).is_empty());
    }
}
