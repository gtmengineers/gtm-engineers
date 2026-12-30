//! The warehouse sync engine (Node `pipeline/wh/sync.ts`). Each company's source syncs as a job booked for its next
//! time (`wh_sync`, one job per company + source by its key), never a minute-by-minute check. A run: load where it
//! left off, ask the connector for the next page(s), write rows, save the cursor, book the next run. History loads
//! first, in chunks, then only what changed. A tool saying "slow down" waits and retries; anything else marks the
//! source failing with a plain reason and tries again later, backing off.

use super::{Meta, RunCtx, SyncError, Wh};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// Minutes: 15, 60, 4 h, 12 h.
const FAIL_BACKOFF: [i64; 4] = [15, 60, 240, 720];
/// Every hour, 6 hours, 12 hours, day, 2 days, week.
pub const EVERY_CHOICES: [i64; 6] = [60, 360, 720, 1440, 2880, 10080];

/// A refusal in the words the screen shows, or the database failing.
#[derive(Debug)]
pub enum Error {
    Say(String),
    Db(sqlx::Error),
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Db(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Say(s) => f.write_str(s),
            Error::Db(sqlx::Error::Database(d)) => f.write_str(d.message()),
            Error::Db(e) => write!(f, "{e}"),
        }
    }
}
fn say<T>(s: impl Into<String>) -> Result<T, Error> {
    Err(Error::Say(s.into()))
}

fn meta_of(metas: &[Meta], source: &str) -> Option<Meta> {
    if super::connectors::apps::is_app(source) {
        return Some(super::connectors::apps::META);
    }
    metas.iter().find(|m| m.source == source).copied()
}

/// The first day of the history window: `setUTCMonth(month - n)` (a day past the month's end rolls into the next
/// month, as JavaScript does), then the 1st.
pub fn history_from(now: DateTime<Utc>, months: u32) -> NaiveDate {
    let d = now.date_naive();
    let total = d.year() * 12 + d.month0() as i32 - months as i32;
    let (y, m0) = (total.div_euclid(12), total.rem_euclid(12) as u32);
    let first = NaiveDate::from_ymd_opt(y, m0 + 1, 1).unwrap_or(d);
    let len = (first + chrono::Months::new(1) - first).num_days() as u32;
    if d.day() > len {
        first + chrono::Months::new(1)
    } else {
        first
    }
}

/// Turn a source on for a company (idempotent) and book its first run now.
pub async fn enable_source(
    db: &PgPool,
    metas: &[Meta],
    company: &str,
    source: &str,
    connection: Option<&str>,
) -> Result<(), Error> {
    let Some(c) = meta_of(metas, source) else {
        return say(format!("Unknown source {source}"));
    };
    let from = history_from(Utc::now(), c.history_months);
    sqlx::query(
        "insert into wh.sources (company_id, source, connection, history_from, status, next_run_at) values ($1::uuid, $2, $3, $4, 'new', now())
         on conflict (company_id, source) do update set enabled = true, connection = coalesce(excluded.connection, wh.sources.connection)",
    )
    .bind(company)
    .bind(source)
    .bind(connection)
    .bind(from)
    .execute(db)
    .await?;
    book(db, company, source, Utc::now()).await?;
    Ok(())
}

pub async fn disable_source(db: &PgPool, company: &str, source: &str) -> Result<(), Error> {
    sqlx::query("update wh.sources set enabled = false, status = 'paused' where company_id::text = $1 and source = $2")
        .bind(company)
        .bind(source)
        .execute(db)
        .await?;
    Ok(())
}

/// Book (or move) this source's single job.
pub async fn book(
    db: &PgPool,
    company: &str,
    source: &str,
    at: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    gtm_jobs::route::enqueue_many(
        db,
        vec![
            gtm_jobs::NewJob::new("wh_sync", json!({ "companyId": company, "source": source }))
                .key(format!("wh:{company}:{source}"))
                .run_at(at)
                .max_attempts(1),
        ],
    )
    .await?;
    sqlx::query(
        "update wh.sources set next_run_at = $3 where company_id::text = $1 and source = $2",
    )
    .bind(company)
    .bind(source)
    .bind(at)
    .execute(db)
    .await?;
    Ok(())
}

fn every_ms_for(c: &Meta, minutes: Option<i64>) -> i64 {
    match minutes {
        Some(m) if m != 0 => m * 60_000,
        _ => c.every_ms,
    }
}

const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

/// Every connected source with its rhythm, last and next sync (the order and keys Node sends).
pub async fn schedules(db: &PgPool, metas: &[Meta], company: &str) -> Result<Vec<Value>, Error> {
    type Row = (
        String,
        Option<i32>,
        Option<String>,
        Option<String>,
        String,
        bool,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "select source, every_minutes, to_char(last_sync_at at time zone 'UTC', {ISO}), to_char(next_run_at at time zone 'UTC', {ISO}),
                status, enabled, last_error
           from wh.sources where company_id::text = $1 order by source"
    ))
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(source, every, last, next, status, enabled, err)| {
            let c = meta_of(metas, &source)?;
            let def = crate::toolkit::js::round(c.every_ms as f64 / 60_000.) as i64;
            Some(json!({
                "source": source, "everyMinutes": every.map_or(def, i64::from), "isDefault": every.is_none(),
                "defaultMinutes": def, "lastSyncAt": last, "nextRunAt": next, "status": status, "enabled": enabled,
                "lastError": err,
            }))
        })
        .collect())
}

/// Change how often; the next run moves to the new rhythm (counted from the last sync, never in the past).
pub async fn set_every(
    db: &PgPool,
    metas: &[Meta],
    company: &str,
    source: &str,
    minutes: Option<f64>,
) -> Result<Vec<Value>, Error> {
    if let Some(m) = minutes
        && !EVERY_CHOICES.iter().any(|c| *c as f64 == m)
    {
        return say("Pick every hour, 6 hours, 12 hours, day, 2 days or week");
    }
    let minutes = minutes.map(|m| m as i64);
    let Some(c) = meta_of(metas, source) else {
        return say("Unknown source");
    };
    let r: Option<(Option<DateTime<Utc>>, String)> = sqlx::query_as(
        "update wh.sources set every_minutes = $3 where company_id::text = $1 and source = $2 returning last_sync_at, status",
    )
    .bind(company)
    .bind(source)
    .bind(minutes.map(|m| m as i32))
    .fetch_optional(db)
    .await?;
    let Some((last, status)) = r else {
        return say("That source isn't connected");
    };
    if status != "loading_history" {
        let now = Utc::now();
        let from = last.unwrap_or(now);
        let at = (now + Duration::milliseconds(30_000))
            .max(from + Duration::milliseconds(every_ms_for(&c, minutes)));
        book(db, company, source, at).await?;
    }
    schedules(db, metas, company).await
}

/// Sync now: runs within seconds; the rhythm carries on from there.
pub async fn sync_now(
    db: &PgPool,
    metas: &[Meta],
    company: &str,
    source: &str,
) -> Result<Vec<Value>, Error> {
    let on: Option<i32> = sqlx::query_scalar(
        "select 1 from wh.sources where company_id::text = $1 and source = $2 and enabled",
    )
    .bind(company)
    .bind(source)
    .fetch_optional(db)
    .await?;
    if on.is_none() {
        return say("That source isn't connected or is paused");
    }
    book(
        db,
        company,
        source,
        Utc::now() + Duration::milliseconds(5_000),
    )
    .await?;
    schedules(db, metas, company).await
}

static SECRET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"sk-[\w-]+|Bearer\s+\S+").expect("re"));
static INNER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""message"\s*:\s*"([^"]{3,200})""#).expect("re"));
static HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<!DOCTYPE html|<html").expect("re"));
static SIGNED_OUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)401|unauthori[sz]ed|invalid.?grant|expired").expect("re"));
static NO_PERMISSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)403|forbidden|permission").expect("re"));
static TIMEOUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)timeout|ETIMEDOUT|ECONNRESET|fetch failed").expect("re"));

/// Plain words for an error: no stack traces, supplier codes or tokens.
pub fn plain(m: &str) -> String {
    let mut m = SECRET.replace_all(m, "…").into_owned();
    if let Some(c) = INNER.captures(&m) {
        m = c[1].to_owned();
    }
    if HTML.is_match(&m) {
        return "The tool didn't answer · trying again later".into();
    }
    if SIGNED_OUT.is_match(&m) {
        return "Signed out · connect it again".into();
    }
    if NO_PERMISSION.is_match(&m) {
        return "No permission to read this · check the account's access".into();
    }
    if TIMEOUT.is_match(&m) {
        return "The tool didn't answer · trying again later".into();
    }
    crate::toolkit::js::slice(&m, 160)
}

impl Wh {
    /// One run (the `wh_sync` task). Never two at once for the same source (a lease on its row). Returns rows written.
    pub async fn run_sync(&self, company: &str, source: &str) -> Result<i64, sqlx::Error> {
        let Some(c) = self.connector(source) else {
            return Ok(0);
        };
        let meta = c.meta();
        let db = &self.db;
        type Row = (Value, Option<String>, Option<String>, bool, Option<i32>);
        let s: Option<Row> = sqlx::query_as(
            "select cursor, history_from::text, connection, enabled, every_minutes from wh.sources where company_id::text = $1 and source = $2",
        )
        .bind(company)
        .bind(source)
        .fetch_optional(db)
        .await?;
        let Some((cursor, hist, connection, enabled, every)) = s else {
            return Ok(0);
        };
        if !enabled {
            return Ok(0);
        }
        // One run at a time: a 20-minute lease on the row (a crashed run frees it on expiry). Busy → try again in a
        // minute, so the chain never stops.
        let got = sqlx::query(
            "update wh.sources set lease_until = now() + interval '20 minutes' where company_id::text = $1 and source = $2
               and (lease_until is null or lease_until < now())",
        )
        .bind(company)
        .bind(source)
        .execute(db)
        .await?
        .rows_affected()
            > 0;
        if !got {
            book(
                db,
                company,
                source,
                Utc::now() + Duration::milliseconds(60_000),
            )
            .await?;
            return Ok(0);
        }
        let out = self
            .run_leased(&*c, &meta, company, source, cursor, hist, connection, every)
            .await;
        let _ = sqlx::query(
            "update wh.sources set lease_until = null where company_id::text = $1 and source = $2",
        )
        .bind(company)
        .bind(source)
        .execute(db)
        .await;
        out
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_leased(
        &self,
        c: &dyn super::Connector,
        meta: &Meta,
        company: &str,
        source: &str,
        cursor: Value,
        hist: Option<String>,
        connection: Option<String>,
        every: Option<i32>,
    ) -> Result<i64, sqlx::Error> {
        let db = &self.db;
        // A run with no cursor is a first load or a re-sync: its rows are history, not news (proactive
        // suggestions stay quiet on that source for a day).
        let first = cursor.as_object().is_none_or(|m| m.is_empty());
        let run: i64 = sqlx::query_scalar(
            "insert into wh.sync_runs (company_id, source, full_load) values ($1::uuid, $2, $3) returning id",
        )
        .bind(company)
        .bind(source)
        .bind(first)
        .fetch_one(db)
        .await?;
        let now = Utc::now();
        let room = gtm_connections::usage::room(db, company, source).await;
        let older: Option<String> = sqlx::query_scalar(
            "select older from wh.sources where company_id::text = $1 and source = $2",
        )
        .bind(company)
        .bind(source)
        .fetch_optional(db)
        .await?
        .flatten();
        let ctx = RunCtx {
            room,
            older,
            company: company.into(),
            source: source.into(),
            cursor: match cursor {
                Value::Object(mut m) => {
                    m.remove("paused");
                    m
                }
                _ => Map::new(),
            },
            history_from: hist.unwrap_or_else(|| super::iso(now.date_naive())),
            connection,
            now,
        };
        let (ran, calls) = gtm_connections::usage::counted(c.run(self, ctx)).await;
        sqlx::query("update wh.sync_runs set calls = $2 where id = $1")
            .bind(run)
            .bind(calls as i32)
            .execute(db)
            .await?;
        match ran {
            Ok(r) => {
                // More of a first load to come. A tool that has been read whole once is only being updated.
                let paused = r.cursor["paused"] == true;
                // The older part of a large CRM, behind what is already in and kept up to date.
                let older = r.cursor.get("rest").is_some();
                let history = (r.more || paused)
                    && !older
                    && !(super::connectors::apps::is_app(source)
                        && r.cursor.get("last").is_some_and(|x| !x.is_null()));
                sqlx::query(
                    "update wh.sources set cursor = $3::jsonb, status = $4, last_sync_at = now(), last_rows = $5, last_error = null
                      where company_id::text = $1 and source = $2",
                )
                .bind(company)
                .bind(source)
                .bind(&r.cursor)
                .bind(if history { "loading_history" } else { "ok" })
                .bind(r.rows as i32)
                .execute(db)
                .await?;
                // A history chunk with more to come is a backfill too.
                sqlx::query("update wh.sync_runs set finished_at = now(), rows_in = $2, status = 'done', full_load = full_load or $3 where id = $1")
                    .bind(run)
                    .bind(r.rows as i32)
                    .bind(history || (older && r.more))
                    .execute(db)
                    .await?;
                // New data: the agents look at it soon (proactive suggestions; database reads only).
                if r.rows > 0
                    && let Err(e) = crate::b::suggest::queue_pass(db, company).await
                {
                    eprintln!("[suggest] queue {company}: {e}");
                }
                // History: a short pause between chunks. After that: the company's own choice, or the default.
                let wait = if r.more && r.cursor["direct"] == true {
                    1_000
                } else if r.more {
                    30_000
                } else {
                    every_ms_for(meta, every.map(i64::from))
                };
                book(
                    db,
                    company,
                    source,
                    Utc::now() + Duration::milliseconds(wait),
                )
                .await?;
                Ok(r.rows)
            }
            Err(SyncError::RateLimited(wait)) => {
                sqlx::query("update wh.sync_runs set finished_at = now(), status = 'waiting', error = 'rate limited' where id = $1")
                    .bind(run)
                    .execute(db)
                    .await?;
                // Waiting isn't failing: clear an earlier failure so the source doesn't show a stale error.
                sqlx::query(
                    "update wh.sources set status = case when status = 'failing' then (case when cursor = '{}'::jsonb then 'new' else 'loading_history' end) else status end,
                       last_error = null where company_id::text = $1 and source = $2",
                )
                .bind(company)
                .bind(source)
                .execute(db)
                .await?;
                book(
                    db,
                    company,
                    source,
                    Utc::now() + Duration::milliseconds(wait.max(5_000)),
                )
                .await?;
                Ok(0)
            }
            Err(e) => {
                let msg = match e {
                    SyncError::NotConnected => "Not connected · connect it again".to_owned(),
                    SyncError::Failed(m) => plain(&m),
                    SyncError::RateLimited(_) => unreachable!("handled above"),
                };
                let fails: i32 = sqlx::query_scalar(
                    "select count(*)::int from (select status from wh.sync_runs where company_id::text = $1 and source = $2 order by started_at desc limit 4) x where status = 'failed'",
                )
                .bind(company)
                .bind(source)
                .fetch_one(db)
                .await?;
                sqlx::query("update wh.sources set status = 'failing', last_error = $3 where company_id::text = $1 and source = $2")
                    .bind(company)
                    .bind(source)
                    .bind(&msg)
                    .execute(db)
                    .await?;
                sqlx::query("update wh.sync_runs set finished_at = now(), status = 'failed', error = $2 where id = $1")
                    .bind(run)
                    .bind(&msg)
                    .execute(db)
                    .await?;
                let back = FAIL_BACKOFF[(fails as usize).min(FAIL_BACKOFF.len() - 1)];
                book(db, company, source, Utc::now() + Duration::minutes(back)).await?;
                Ok(0)
            }
        }
    }
}

/// Daily safety net: every enabled source has a booked job.
pub async fn reconcile(db: &PgPool) -> Result<usize, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select s.company_id::text, s.source from wh.sources s
          where s.enabled and not exists (select 1 from pipeline.job_queue j where j.key = 'wh:' || s.company_id || ':' || s.source)",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for (c, s) in &rows {
        book(db, c, s, Utc::now()).await?;
    }
    Ok(rows.len())
}

/// The `wh_daily` task: partitions ahead, old Search Console detail rolled into weeks, missing jobs booked.
pub async fn daily(db: &PgPool) -> Result<(), sqlx::Error> {
    super::store::ensure_partitions(db, 25, 3).await?;
    super::store::rollup(db).await?;
    super::link::sync_all(db).await?;
    reconcile(db).await?;
    Ok(())
}
