//! Recovery for long-running, multi-stage work.
//!
//! - [`Op`]: a paid multi-stage run (competitor research, the site-structure read) keeps its hold and what it finished
//!   in `op_holds`, in the same commit as the hold. Only one run of an operation goes at a time (a session lock that is
//!   released on every exit). The run after a restart adopts the hold and skips the finished units; [`sweep`] settles a
//!   hold nobody resumed: the finished part's cost, or refunded when nothing finished.
//! - [`sweep`] (every minute on the worker): also ends Search jobs nothing is left to run, and queues the AI follow-ups
//!   (Ask AI's read, site-structure takeaways) a restart left `writing`.

use gtm_db::lock::SessionLock;
use gtm_engine::ledger::{self, Credits, Reserve};
use serde_json::{Value, json};
use sqlx::PgPool;

/// One paid multi-stage operation in progress.
pub struct Op {
    pub op: String,
    /// The open hold this run charges (adopted after a restart, or made by [`Op::hold_new`]).
    pub hold: Option<String>,
    /// What the finished units cost so far, across restarts, for `hold`.
    pub usd_done: f64,
    /// The day it started: what it asks for keeps its name when it's carried on another day.
    pub day: String,
    /// The finished units (e.g. "market|domain"), across restarts.
    pub done: Vec<String>,
    company: String,
    kind: String,
    lock: SessionLock,
    db: PgPool,
}

impl Op {
    /// Start or resume `op`. `None` when the same operation is running now.
    pub async fn begin(
        db: &PgPool,
        op: &str,
        company: &str,
        kind: &str,
    ) -> Result<Option<Op>, sqlx::Error> {
        let Some(lock) = SessionLock::try_take(db, format!("op:{op}")).await? else {
            return Ok(None);
        };
        #[allow(clippy::type_complexity)]
        let row: Option<(Option<String>, f64, Value, Option<String>, String)> = sqlx::query_as(
            "select o.hold_id::text, o.usd_done, o.done, l.status, to_char(o.created_at at time zone 'utc', 'YYYY-MM-DD') from op_holds o left join ledger l on l.id = o.hold_id
              where o.op = $1",
        )
        .bind(op)
        .fetch_optional(db)
        .await?;
        let day = row
            .as_ref()
            .map_or_else(crate::competitors::net::today, |r| r.4.clone());
        let (hold, usd_done, done): (Option<String>, f64, Vec<String>) = match row {
            None => (None, 0.0, vec![]),
            Some((hold, usd, done, status, _)) => {
                let done: Vec<String> = done
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect();
                if status.as_deref() == Some("reserved") {
                    (hold, usd, done)
                } else {
                    // Its hold was settled (by the sweep) or never made: the finished units still count.
                    (None, 0.0, done)
                }
            }
        };
        // The adopted hold is the parent of what this run buys, like the one it was made for.
        if let Some(h) = &hold {
            gtm_engine::spend::resume(company, h);
        }
        Ok(Some(Op {
            op: op.to_owned(),
            hold,
            usd_done,
            day,
            done,
            company: company.to_owned(),
            kind: kind.to_owned(),
            lock,
            db: db.clone(),
        }))
    }

    pub fn is_done(&self, unit: &str) -> bool {
        self.done.iter().any(|d| d == unit)
    }

    /// A new hold for the rest of the work, in one commit with the operation's row.
    pub async fn hold_new(
        &mut self,
        r: Reserve<'_>,
        c: Credits,
    ) -> Result<String, gtm_engine::Error> {
        let mut tx = self.db.begin().await?;
        let h = ledger::reserve_in(&self.db, &mut tx, r, c).await?;
        sqlx::query(
            "insert into op_holds (op, company_id, kind, hold_id, usd_done, done) values ($1, $2, $3, $4, 0, $5)
             on conflict (op) do update set hold_id = excluded.hold_id, usd_done = 0, updated_at = now()",
        )
        .bind(&self.op)
        .bind(&self.company)
        .bind(&self.kind)
        .bind(h.id)
        .bind(json!(self.done))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        let id = h.id.to_string();
        self.hold = Some(id.clone());
        self.usd_done = 0.0;
        Ok(id)
    }

    /// A unit finished (or a paid attempt that found nothing, with `unit` None): its cost, saved before the next.
    pub async fn progress(&mut self, usd: f64, unit: Option<&str>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "update op_holds set usd_done = usd_done + $2,
                    done = case when $3::text is null then done else done || jsonb_build_array($3::text) end, updated_at = now()
              where op = $1",
        )
        .bind(&self.op)
        .bind(usd)
        .bind(unit)
        .execute(&self.db)
        .await?;
        self.usd_done += usd;
        if let Some(u) = unit {
            self.done.push(u.to_owned());
        }
        Ok(())
    }

    /// The run ended (its hold settled or refunded by the caller): forget the operation and let go of it.
    pub async fn finish(self) {
        let _ = sqlx::query("delete from op_holds where op = $1")
            .bind(&self.op)
            .execute(&self.db)
            .await;
        self.lock.release().await;
    }

    /// The run stopped early (an error): the row stays, so a retry adopts the hold and skips the finished units.
    pub async fn pause(self) {
        // What this task buys next isn't part of it.
        if let Some(h) = &self.hold {
            gtm_providers::spend::closed(h);
        }
        self.lock.release().await;
    }
}

/// The month a run belongs to: last month's when that same run was left unfinished there in the last 10 days (the app
/// was closed over the turn of the month), else this month.
pub async fn period_for(db: &PgPool, key: impl Fn(&str) -> String) -> Result<String, sqlx::Error> {
    let now = crate::competitors::net::period();
    let before = crate::competitors::net::prev_period(&now);
    let left: bool = sqlx::query_scalar(
        "select exists (select 1 from op_holds where op = $1 and hold_id is not null and updated_at > now() - interval '10 days')",
    )
    .bind(key(&before))
    .fetch_one(db)
    .await?;
    Ok(if left { before } else { now })
}

/// Holds of operations nobody will resume: settled for the finished part, or refunded when nothing finished. The app
/// may have been closed for days, so hours on the clock don't count: this process must have been `up` for two hours
/// without the operation moving, and nothing queued that would carry it on (30 days settles it whatever happens). Only the operation's own hold: a request inside it that may have gone out without
/// an answer keeps its hold (it may have been charged; the spending guard's rule), and what its answered
/// requests cost stays counted. The finished units are kept for a day, so a retry still skips them.
pub async fn sweep_ops(
    db: &PgPool,
    c: Credits,
    up: std::time::Duration,
) -> Result<u64, sqlx::Error> {
    sqlx::query(
        "delete from op_holds o where o.updated_at < now() - interval '1 day'
            and not exists (select 1 from ledger l where l.id = o.hold_id and l.status = 'reserved')",
    )
    .execute(db)
    .await?;
    let rows: Vec<(String, Option<String>, f64, Option<String>)> = sqlx::query_as(
        "select o.op, o.hold_id::text, o.usd_done, l.status from op_holds o left join ledger l on l.id = o.hold_id
          where o.hold_id is not null and (o.updated_at < now() - interval '30 days'
             or ($1 and o.updated_at < now() - interval '2 hours' and not exists (
                  select 1 from pipeline.job_queue q where q.task in ('competitor_research', 'competitor_structure', 'competitor_followups')
                     and q.payload->>'companyId' = o.company_id and (q.attempts < q.max_attempts or q.locked_at is not null))))
          limit 100",
    )
    .bind(up >= std::time::Duration::from_secs(2 * 3600))
    .fetch_all(db)
    .await?;
    let mut n = 0;
    for (op, hold, usd, status) in rows {
        let Some(lock) = SessionLock::try_take(db, format!("op:{op}")).await? else {
            continue;
        };
        if let (Some(h), Some("reserved")) = (&hold, status.as_deref()) {
            let r = if usd > 0.0 {
                ledger::settle(
                    db,
                    h,
                    usd,
                    None,
                    Some("Interrupted; charged for the part that finished"),
                    None,
                    c,
                )
                .await
            } else {
                ledger::refund(db, h).await
            };
            if let Err(e) = r {
                eprintln!("op hold {op}: {e}");
                lock.release().await;
                continue;
            }
            n += 1;
        }
        let _ = sqlx::query("update op_holds set hold_id = null, usd_done = 0 where op = $1")
            .bind(&op)
            .execute(db)
            .await;
        lock.release().await;
    }
    Ok(n)
}

/// AI work run as an in-process task after a request (no queue entry): an Ask AI answer, an ABM page or asset draft,
/// a keyword plan's background step. A quit ended it, but its row said `pending`/`writing`/`busy` for good, and some
/// screens refused a new try while it did (Ask AI took no new question). Rows untouched for `minutes` (0 at the
/// desktop's start, when nothing from before can still be running) end as failed with the usual "try again" words.
pub async fn stale_ai_work(db: &PgPool, minutes: i32) -> Result<u64, sqlx::Error> {
    let mut n = 0;
    n += sqlx::query(
        "update ask_threads t set messages = (
            select jsonb_agg(case when e.m->>'pending' = 'true'
                    then jsonb_build_object('id', e.m->'id', 'role', 'ai', 'text', 'That didn''t work this time. Ask again in a moment.',
                                            'at', e.m->'at', 'error', true)
                    else e.m end order by e.i)
              from jsonb_array_elements(t.messages) with ordinality as e(m, i)), updated_at = now()
          where jsonb_typeof(t.messages) = 'array' and t.messages @> '[{\"pending\": true}]'
            and t.updated_at < now() - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(db)
    .await?
    .rows_affected();
    // The LinkedIn and CMO reads written after a LinkedIn read (Search's own read is queued again instead, by
    // `competitors::follow`).
    n += sqlx::query(
        "update ask_reads set status = 'failed', error = 'That didn''t work this time. Try again in a few minutes.', at = now()
          where status = 'writing' and agent <> 'search' and at < now() - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(db)
    .await?
    .rows_affected();
    for table in ["abm_page_versions", "abm_assets"] {
        n += sqlx::query(&format!(
            "update {table} set draft_state = 'failed', draft_error = 'That didn''t work this time. Try again.', updated_at = now()
              where draft_state = 'writing' and updated_at < now() - make_interval(mins => $1)"
        ))
        .bind(minutes)
        .execute(db)
        .await?
        .rows_affected();
    }
    // A keyword plan being built (its hold made when it started): failed, and a hold no running plan of the company
    // can still settle is refunded.
    n += sqlx::query(
        "update ads_keyword_plans set state = 'failed', error = 'Couldn''t build the plan · try again', updated_at = now()
          where state = 'running' and updated_at < now() - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(db)
    .await?
    .rows_affected();
    let holds: Vec<String> = sqlx::query_scalar(
        "select l.id::text from ledger l
          where l.action_key = 'ads.keyword_plan' and l.status = 'reserved' and l.parent_id is null and l.at < now() - make_interval(mins => $1)
            and not exists (select 1 from ads_keyword_plans p where p.company_id = l.company_id::text and p.state = 'running')",
    )
    .bind(minutes)
    .fetch_all(db)
    .await?;
    for h in holds {
        if let Err(e) = ledger::refund(db, &h).await {
            eprintln!("keyword plan hold {h}: {e}");
        }
    }
    n += sqlx::query(
        "update ads_keyword_plans set result = (result - 'busy') || jsonb_build_object('jobError', 'Couldn''t finish · try again'), updated_at = now()
          where result ? 'busy' and updated_at < now() - make_interval(mins => $1)",
    )
    .bind(minutes)
    .execute(db)
    .await?
    .rows_affected();
    Ok(n)
}

/// The desktop's start (it is the only process on its database): in-process AI work from before is gone.
pub async fn at_start(db: &PgPool) -> u64 {
    match stale_ai_work(db, 0).await {
        Ok(n) => n,
        Err(e) => {
            eprintln!("interrupted AI work: {e}");
            0
        }
    }
}

fn credits_from_env() -> Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| Credits::new(v).ok())
        .unwrap_or_default()
}

/// Every minute on the worker: end stranded Search jobs, settle abandoned operation holds, queue interrupted AI
/// follow-ups. Each part's error is logged and the rest still run.
pub async fn sweep(db: &PgPool) -> u64 {
    // When this process started looking (its first minute).
    static UP: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    let mut n = 0;
    // Jobs run in this process (QUEUE_MODE=inline: local dev, tests) have no queue entry to look for.
    if std::env::var("QUEUE_MODE").as_deref() != Ok("inline") {
        match crate::search::jobs::reconcile(db).await {
            Ok(k) => n += k,
            Err(e) => eprintln!("search jobs recovery: {e}"),
        }
    }
    match sweep_ops(db, credits_from_env(), UP.elapsed()).await {
        Ok(k) => n += k,
        Err(e) => eprintln!("held charges recovery: {e}"),
    }
    match crate::competitors::follow::requeue_stale(db).await {
        Ok(k) => n += k,
        Err(e) => eprintln!("follow-ups recovery: {e}"),
    }
    // Elsewhere (several server processes) an hour without a change means its task is gone.
    match stale_ai_work(db, 60).await {
        Ok(k) => n += k,
        Err(e) => eprintln!("interrupted AI work: {e}"),
    }
    n
}
