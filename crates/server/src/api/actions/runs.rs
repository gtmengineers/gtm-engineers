//! Runs that can't get stuck, can be stopped, and say what they're doing.
//!
//! - **Leases.** A job claimed to run gets this launch as its owner, a new fence number and a lease of 5 minutes,
//!   renewed every minute while it runs. Every write the run makes at the end matches owner and fence, so a run that
//!   slept past its lease (and whose job was handed on) changes nothing. [`sweep`], at start and every minute, hands
//!   back what a dead launch held: work that is safe to repeat is queued again (twice at most), a chat answer is marked
//!   "Interrupted" with Try again, and a send is marked "may have gone out: check" and never repeated by itself.
//! - **Stop.** `chief.stopAsk` marks the job, wakes the run here at once (or within 2 s from another process), and
//!   asks the AI bridge to stop the CLI's whole process group. A chat answer keeps what it had written and its CLI
//!   session, so Continue picks up from there.
//! - **Events.** `chief.runEvents` reads a run's events after a seq (the screen polls it while an answer is going).
//! - **Approvals** are rows, answered once ([`claim_approval`]); unanswered ones expire after 30 days
//!   and count as "no" (each can be prepared again). Before anything goes out, [`effect_begin`] saves a record and
//!   [`effect_done`] closes it; one left open after a crash becomes "may have gone out: check".
//! - **Schedules** count failures of one kind in a row: signed out or a plan limit backs off 5 minutes doubling to a
//!   day, and 5 in a row pause the schedule with a card saying why.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::jobs::INTERRUPTED;
use gtm_areas::b::runs::{self, Failure};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

pub const NAMES: &[&str] = &["chief.stopAsk", "chief.runEvents"];

/// A lease lasts this long unless renewed.
pub const LEASE_SECS: i64 = gtm_jobs::LEASE_SECS;
/// Jobs that send, post, publish or spend: never run again by themselves after an interruption.
pub use gtm_areas::b::jobs::SENDS;
pub const MAYBE_SENT: &str =
    "Interrupted while sending: some of it may have gone out. Check before trying again.";
/// The most tries for work that is safe to repeat.
pub const MAX_TRIES: i32 = 2;

/// This launch's owner name on leases.
pub fn owner() -> &'static str {
    gtm_jobs::boot_id()
}

/// A claimed job: its fence (writes match it).
pub struct Claim {
    pub fence: i64,
    pub row: sqlx::postgres::PgRow,
}

/// Claim a queued job for this launch.
pub async fn claim(db: &gtm_db::PgPool, id: &str) -> Result<Option<Claim>, sqlx::Error> {
    let row = sqlx::query(&format!(
        "update jobs set state = 'running', started_at = now(), attempts = attempts + 1, lease_owner = $2,
                lease_fence = lease_fence + 1, lease_expires_at = now() + interval '{LEASE_SECS} seconds', heartbeat_at = now()
          where id::text = $1 and state = 'queued'
         returning id::text as id, company_id::text as company_id, kind, why, input, schedule_id, attempts, lease_fence"
    ))
    .bind(id)
    .bind(owner())
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| Claim {
        fence: row.get("lease_fence"),
        row,
    }))
}

/// How a run's watch ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Watch {
    /// Its lease went to someone else (it slept past it): write nothing.
    Lost,
    /// Someone pressed Stop.
    Stopped,
}

static STOPS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Notify>>>> =
    LazyLock::new(Mutex::default);

/// Run-local stop signal (taken off when the guard drops).
pub struct Registered(String);
impl Drop for Registered {
    fn drop(&mut self) {
        if let Ok(mut m) = STOPS.lock() {
            m.remove(&self.0);
        }
    }
}
pub fn register(id: &str) -> (Registered, Arc<tokio::sync::Notify>) {
    let n = Arc::new(tokio::sync::Notify::new());
    if let Ok(mut m) = STOPS.lock() {
        m.insert(id.to_owned(), n.clone());
    }
    (Registered(id.to_owned()), n)
}

/// While a run goes: every 2 s, has Stop been pressed? Every minute, renew the lease (gone: Lost).
pub async fn watch(
    db: &gtm_db::PgPool,
    id: &str,
    fence: i64,
    stop: Arc<tokio::sync::Notify>,
) -> Watch {
    let mut n: u32 = 0;
    loop {
        tokio::select! {
            _ = stop.notified() => return Watch::Stopped,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
        n += 1;
        let asked: Option<bool> = sqlx::query_scalar(
            "select coalesce((progress->>'stopAsked')::boolean, false) from jobs where id::text = $1 and lease_owner = $2 and lease_fence = $3 and state = 'running'",
        )
        .bind(id)
        .bind(owner())
        .bind(fence)
        .fetch_optional(db)
        .await
        .unwrap_or(Some(false));
        match asked {
            None => return Watch::Lost,
            Some(true) => return Watch::Stopped,
            Some(false) => {}
        }
        if n.is_multiple_of(30) {
            let r = sqlx::query(&format!(
                "update jobs set lease_expires_at = now() + interval '{LEASE_SECS} seconds', heartbeat_at = now()
                  where id::text = $1 and lease_owner = $2 and lease_fence = $3 and state = 'running'"
            ))
            .bind(id)
            .bind(owner())
            .bind(fence)
            .execute(db)
            .await;
            if matches!(r, Ok(ref x) if x.rows_affected() == 0) {
                return Watch::Lost;
            }
        }
    }
}

/// Queue a job again (a safe retry) after `delay`, keeping its row: its queue entry is replaced.
pub async fn requeue(
    db: &gtm_db::PgPool,
    id: &str,
    fence: Option<i64>,
    delay: Duration,
    why: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = db.begin().await?;
    let r = sqlx::query(
        "update jobs set state = 'queued', error = null, lease_expires_at = null,
                progress = progress || jsonb_build_object('retry', jsonb_build_object('why', $3::text, 'in_s', $4::int))
          where id::text = $1 and ($2::bigint is null or (lease_owner = $5 and lease_fence = $2))
         returning kind",
    )
    .bind(id)
    .bind(fence)
    .bind(why)
    .bind(i32::try_from(delay.as_secs()).unwrap_or(60))
    .bind(owner())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = r else {
        return Ok(false);
    };
    let kind: String = row.get("kind");
    sqlx::query(
        "update pipeline.job_queue set key = null where key = $1 and locked_at is not null",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into pipeline.job_queue (task, payload, key, max_attempts, priority, run_at)
         values ('b_run', jsonb_build_object('id', $1::text), $1, 1, $2, now() + $3 * interval '1 second')
         on conflict (key) do update set run_at = excluded.run_at, attempts = 0, last_error = null, locked_by = null,
           locked_at = null, lease_expires_at = null, updated_at = now()",
    )
    .bind(id)
    .bind(if kind == "chief.ask" { -10 } else { 0 })
    .bind(delay.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// The worker stopped with these still going (a normal quit). Work that is safe to repeat keeps its try, so quitting
/// often never uses its tries up; the next start queues it again. A chat answer and a send are settled by [`sweep`]
/// then, as after a crash. First a moment for the last text of an answer to be written (events go out in batches).
pub async fn closed(db: &gtm_db::PgPool) -> Result<u64, sqlx::Error> {
    let left: bool = sqlx::query_scalar(
        "select exists (select 1 from jobs where state = 'running' and lease_owner = $1)",
    )
    .bind(owner())
    .fetch_one(db)
    .await?;
    if !left {
        return Ok(0);
    }
    tokio::time::sleep(runs::FLUSH * 2).await;
    let r = sqlx::query(
        "update jobs set attempts = greatest(attempts - 1, 0)
          where state = 'running' and lease_owner = $1 and kind <> 'chief.ask' and kind <> all($2)",
    )
    .bind(owner())
    .bind(SENDS)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// 30–60 s, spread out.
pub fn jitter() -> Duration {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    Duration::from_secs(30 + u64::from(nanos % 31))
}

/// The inputs a Try again runs with: the original ones, minus this run's own key and notes.
pub fn retry_input(input: &Value) -> Value {
    let mut i = if input.is_object() {
        input.clone()
    } else {
        json!({})
    };
    if let Some(m) = i.as_object_mut() {
        for k in ["clientKey", "_late", "resume", "retryOf"] {
            m.remove(k);
        }
    }
    i
}

/// The Work card for a run that stopped: Try again really runs it again, with its original inputs,
/// as the failed run's replacement (`failedJob`: a plan's work stays the plan's).
pub fn failed_card(id: &str, kind: &str, input: &Value, msg: &str, signin: bool) -> Value {
    let head = kind.split('.').next().unwrap_or("");
    // Its name on screen, never the job's own ("keywordResearch").
    let name = gtm_areas::b::schedules::what(kind)
        .map(str::to_owned)
        .unwrap_or_else(|| gtm_areas::b::schedules::plain_kind(kind));
    json!({
        "id": format!("failed:{kind}"), "agent": if head == "chief" { "chief" } else { head }, "grp": "needs",
        "urgent": "stopped", "title": format!("{name} stopped"), "sub": msg,
        "primary": { "label": if signin { "Sign in again, then try again" } else { "Try again" } }, "source": format!("job:{id}"),
        "action": { "kind": "job", "job": kind, "input": retry_input(input), "say": "Started again", "failedJob": id },
    })
}

async fn stopped_card(db: &gtm_db::PgPool, company: &str, id: &str, kind: &str, msg: &str) {
    let input: Value = sqlx::query_scalar("select input from jobs where id::text = $1")
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or(Value::Null);
    let card = failed_card(id, kind, &input, msg, false);
    if let Err(e) = super::work::put_need_db(db, company, &card).await {
        eprintln!("[runs] card {id}: {e}");
    }
}

/// Hand back what dead launches held (expired leases; at start on the desktop, anything another launch held), expire
/// unanswered approvals, flag sends left open, and queue jobs that lost their queue entry. Returns how many jobs were
/// handed back.
pub async fn sweep(db: &gtm_db::PgPool, starting_sole: bool) -> Result<usize, sqlx::Error> {
    let dead = sqlx::query(
        "select id::text as id, company_id::text as company_id, kind, attempts, lease_fence, schedule_id from jobs
          where state = 'running' and (lease_expires_at < now()
                or (lease_expires_at is null and started_at < now() - interval '45 minutes')
                or ($1 and lease_owner is distinct from $2))
          limit 500",
    )
    .bind(starting_sole)
    .bind(owner())
    .fetch_all(db)
    .await?;
    let mut n = 0;
    for r in &dead {
        let (id, co, kind): (String, String, String) =
            (r.get("id"), r.get("company_id"), r.get("kind"));
        let (attempts, fence): (i32, i64) = (r.get("attempts"), r.get("lease_fence"));
        // Fenced on what was read: a run that just renewed keeps its job.
        let still = "id::text = $1 and state = 'running' and lease_fence = $2";
        if kind != "chief.ask" && !SENDS.contains(&kind.as_str()) && attempts < MAX_TRIES {
            let ok = sqlx::query_scalar::<_, String>(&format!(
                "update jobs set lease_owner = $3 where {still} returning id::text"
            ))
            .bind(&id)
            .bind(fence)
            .bind(owner())
            .fetch_optional(db)
            .await?
            .is_some();
            if ok && requeue(db, &id, Some(fence), Duration::ZERO, "interrupted").await? {
                n += 1;
            }
            continue;
        }
        let msg = if SENDS.contains(&kind.as_str()) {
            MAYBE_SENT
        } else {
            INTERRUPTED
        };
        let partial = if kind == "chief.ask" {
            runs::text_so_far(db, &id).await
        } else {
            String::new()
        };
        let done = sqlx::query(&format!(
            "update jobs set state = 'failed', done_at = now(), error = $3, lease_expires_at = null,
                    progress = progress || jsonb_build_object('interrupted', true, 'partial', $4::text)
              where {still}"
        ))
        .bind(&id)
        .bind(fence)
        .bind(msg)
        .bind(&partial)
        .execute(db)
        .await?;
        if done.rows_affected() == 0 {
            continue;
        }
        n += 1;
        runs::Events::open(db, &id).await.close().await;
        let _ = sqlx::query(
            "insert into run_events (run_id, seq, kind, data) select $1::uuid, coalesce(max(seq), 0) + 1, 'failed', jsonb_build_object('message', $2::text, 'interrupted', true) from run_events where run_id = $1::uuid",
        )
        .bind(&id)
        .bind(msg)
        .execute(db)
        .await;
        if kind != "chief.ask" {
            stopped_card(db, &co, &id, &kind, msg).await;
        }
        let schedule: Option<String> = r.get("schedule_id");
        if schedule.is_some() {
            after_schedule_run(db, &id).await;
        }
        super::chat_tools::post_back(db, &id).await;
        super::goal::finished(db, &id).await;
    }
    expire_approvals(db).await?;
    // An external action claimed but never recorded (the app stopped mid-call): uncertain, with a Work card.
    gtm_db::effects::sweep(db, starting_sole).await?;
    // A send whose record was left open: nobody knows if it went. On the desktop at start nothing is in flight.
    let open = sqlx::query(
        "update side_effects set state = 'unknown', done_at = now()
          where state = 'started' and ($1 or started_at < now() - interval '15 minutes')
         returning key, company_id::text as co, job_id::text as job, what",
    )
    .bind(starting_sole)
    .fetch_all(db)
    .await?;
    for r in &open {
        let job: Option<String> = r.get("job");
        if let Some(job) = job {
            let what: String = r.get("what");
            tell_ask(
                db,
                &r.get::<String, _>("co"),
                &job,
                "unknown",
                &format!("{what}: the app stopped while it was going out, so some of it may have gone. Check before trying again."),
            )
            .await;
            // A plan step waiting on it stops there, saying so; it never carries on or runs it again by itself.
            super::goal::finished(db, &job).await;
        }
    }
    if let Err(e) = reconcile_outcomes(db, starting_sole).await {
        eprintln!("[runs] approval outcomes: {e}");
    }
    // Team-chat placeholders whose answer can't come any more say so.
    if let Err(e) = super::chat::mend_placeholders(db).await {
        eprintln!("[runs] chat placeholders: {e}");
    }
    if let Err(e) = gtm_areas::b::jobs::requeue_waiting(db, super::runner::RUST_KINDS).await {
        eprintln!("[runs] waiting jobs: {e}");
    }
    Ok(n)
}

/// Add a line to a chat ask's answer and set its Approve card's state.
pub async fn tell_ask(db: &gtm_db::PgPool, co: &str, ask: &str, state: &str, line: &str) {
    let _ = sqlx::query(
        "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(progress->>'text', '') || $3),
           '{approve,state}', to_jsonb($4::text)) where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress ? 'approve'",
    )
    .bind(co)
    .bind(ask)
    .bind(format!("\n\n{line}"))
    .bind(state)
    .execute(db)
    .await;
}

// ---- approvals ------------------------------------------------------------------------------------------------------

/// How long an Approve card waits for its yes, watched or not, an added tool's too (`mcp_store::log_call`): 30 days. A
/// late yes is checked again before anything runs (recheck.rs).
pub const APPROVAL_WAIT: Duration = Duration::from_secs(30 * 24 * 3600);

/// Keep an Approve card (pending). Asked again with the same id: kept as it was.
pub async fn put_approval(
    db: &gtm_db::PgPool,
    id: &str,
    company: &str,
    job: Option<&str>,
    title: &str,
    action: Option<&Value>,
    attended: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into approvals (id, company_id, job_id, title, action, attended, expires_at)
         values ($1, $2::uuid, $3::uuid, $4, $5::jsonb, $6, now() + $7 * interval '1 second')
         on conflict (id) do nothing",
    )
    .bind(id)
    .bind(company)
    .bind(job)
    .bind(title)
    .bind(action.map(gtm_areas::wh::store::stringify))
    .bind(attended)
    .bind(APPROVAL_WAIT.as_secs_f64())
    .execute(db)
    .await?;
    if let Some(j) = job {
        replace_older(db, company, j).await;
    }
    Ok(())
}

/// A newer version of the same card takes the place of the older one: cards wait 30 days now, so the job a
/// schedule repeats every night would leave thirty of them. The same: this answer's chat, the same action and, in a chat
/// the person talks in, the same title (a scheduled task's own chat holds only that task). A plan's cards are left to
/// the plan (its rounds and tries decide which one is current). `job`: the row the new card is on; the cards of one
/// answer never replace each other.
async fn replace_older(db: &gtm_db::PgPool, company: &str, job: &str) {
    let go = async {
        let older: Vec<String> = sqlx::query_scalar(
            "select a.id from approvals n join jobs nc on nc.id = n.job_id
               join jobs nj on nj.company_id = nc.company_id and nj.id::text = coalesce(nc.input->>'cardOf', nc.id::text)
               join approvals a on a.company_id = n.company_id and a.state = 'pending' and a.id <> n.id
               join jobs oc on oc.id = a.job_id
               join jobs oj on oj.company_id = oc.company_id and oj.id::text = coalesce(oc.input->>'cardOf', oc.id::text)
                 and oj.chat_id = nj.chat_id and oj.id <> nj.id and oj.created_at <= nj.created_at
                 and oj.created_by is not distinct from nj.created_by
              where n.id = $2 and n.company_id = $1::uuid and n.state = 'pending'
                and a.action->>'name' = n.action->>'name' and (a.title = n.title or nj.chat_id like 'task-%')",
        )
        .bind(company)
        .bind(job)
        .fetch_all(db)
        .await?;
        for id in older {
            let mut tx = db.begin().await?;
            if !gtm_engine::work_graph::owners_in(&mut tx, &id)
                .await?
                .is_empty()
            {
                continue;
            }
            let won = sqlx::query("update approvals set state = 'superseded', answered_at = now() where id = $1 and company_id = $2::uuid and state = 'pending'")
                .bind(&id)
                .bind(company)
                .execute(&mut *tx)
                .await?;
            if won.rows_affected() == 1 {
                replaced_card(&mut tx, company, &id).await?;
                tx.commit().await?;
            }
        }
        Ok::<_, sqlx::Error>(())
    };
    if let Err(e) = go.await {
        eprintln!("[approvals] older cards of {job}: {e}");
    }
}

/// The same for an added tool's cards: the same tool asked for again in the same chat (with the same details, or the
/// same scheduled task).
pub(crate) async fn replace_older_call(db: &gtm_db::PgPool, company: &str, call: &str) {
    let go = async {
        let older: Vec<(String, String)> = sqlx::query_as(
            "select o.id::text, o.ask_id from added_tool_calls n
               join added_tool_calls o on o.company_id = n.company_id and o.tool_id = n.tool_id and o.tool = n.tool and o.id <> n.id
                and o.state = 'asked' and o.chat_id is null and o.created_at <= n.created_at
               join jobs nj on nj.id::text = n.ask_id join jobs oj on oj.id::text = o.ask_id and oj.chat_id = nj.chat_id
                and oj.created_by is not distinct from nj.created_by
              where n.company_id = $1::uuid and n.id::text = $2 and n.chat_id is null and (o.args = n.args or nj.chat_id like 'task-%')",
        )
        .bind(company)
        .bind(call)
        .fetch_all(db)
        .await?;
        for (id, ask) in older {
            let mut tx = db.begin().await?;
            if !gtm_engine::work_graph::owners_in(&mut tx, &ask)
                .await?
                .is_empty()
            {
                continue;
            }
            let won = sqlx::query("update added_tool_calls set state = 'declined', error = 'A newer card took its place', done_at = now() where company_id = $1::uuid and id::text = $2 and state = 'asked'")
                .bind(company)
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            if won.rows_affected() == 1 {
                replaced_card(&mut tx, company, &ask).await?;
                tx.commit().await?;
            }
        }
        Ok::<_, sqlx::Error>(())
    };
    if let Err(e) = go.await {
        eprintln!("[approvals] older calls of {call}: {e}");
    }
}

/// An answer's card that a newer one took the place of.
async fn replaced_card(
    c: &mut sqlx::PgConnection,
    company: &str,
    job: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', (progress->'approve') || '{\"state\": \"superseded\", \"changed\": \"A newer card took its place\"}'::jsonb)
          where company_id = $1::uuid and id::text = $2 and progress->'approve'->>'state' = 'asked'",
    )
    .bind(company)
    .bind(job)
    .execute(c)
    .await
    .map(|_| ())
}

/// What keeping a proposed Approve card came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Proposal {
    /// Kept: the job its card is on (the answer, or the later card's own row).
    Kept(String),
    /// The answer already shows this same card (the same action on the same input).
    AlreadyOne,
    /// The run no longer holds its job (Stop asked, lease handed on): nothing kept.
    Stopped,
}

/// A chat answer's Approve card, kept the moment a tool proposes it: the approval row and the answer's card
/// (`progress.approve` + `pending`) in one commit, under the job's row lock and only while the run still holds the job.
/// An answer may propose several: the first is the answer's own; each one after it is a card of its own, a finished
/// `chief.ask` row (`input.cardOf` = the answer) below the answer in the work graph, with its own approval, price, claim
/// and result. So a yes, a no, an expiry and a crash act on that card alone, and a plan's step waits for all of them.
pub async fn put_proposal(
    db: &gtm_db::PgPool,
    company: &str,
    job: &str,
    fence: Option<i64>,
    title: &str,
    line: &str,
    action: &Value,
) -> Result<Proposal, sqlx::Error> {
    let mut tx = db.begin().await?;
    let row: Option<(bool, bool)> = sqlx::query_as(
        "select progress ? 'approve',
                state = 'running' and ($3::bigint is null or lease_fence = $3) and not coalesce((progress->>'stopAsked')::boolean, false)
           from jobs where company_id = $1::uuid and id::text = $2 for update",
    )
    .bind(company)
    .bind(job)
    .bind(fence)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((has, ours)) = row else {
        return Ok(Proposal::Stopped);
    };
    if !ours {
        return Ok(Proposal::Stopped);
    }
    let card_id = if has {
        let same: bool = sqlx::query_scalar(
            "select exists (select 1 from jobs where company_id = $1::uuid and kind = 'chief.ask' and (id::text = $2 or input->>'cardOf' = $2)
                and progress->'pending'->>'name' = $3 and progress->'pending'->'body' = $4::jsonb)",
        )
        .bind(company)
        .bind(job)
        .bind(action["name"].as_str().unwrap_or(""))
        .bind(gtm_areas::wh::store::stringify(&action["body"]))
        .fetch_one(&mut *tx)
        .await?;
        if same {
            return Ok(Proposal::AlreadyOne);
        }
        let id: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, why, state, input, created_by, done_at)
             select company_id, 'chief.ask', 'asked', 'done', jsonb_build_object('cardOf', $2::text, 'agent', input->'agent'), created_by, now()
               from jobs where company_id = $1::uuid and id::text = $2 returning id::text",
        )
        .bind(company)
        .bind(job)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("select job_link($1::uuid, $2::uuid, 'started')")
            .bind(job)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        id
    } else {
        job.to_owned()
    };
    sqlx::query(
        "insert into approvals (id, company_id, job_id, title, action, attended, expires_at)
         values ($1, $2::uuid, $1::uuid, $3, $4::jsonb, true, now() + $5 * interval '1 second')
         on conflict (id) do nothing",
    )
    .bind(&card_id)
    .bind(company)
    .bind(title)
    .bind(gtm_areas::wh::store::stringify(action))
    .bind(APPROVAL_WAIT.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    let card = json!({
        "approve": { "callId": card_id, "title": title, "line": line, "state": "asked", "kind": "action" },
        "pending": action,
    });
    sqlx::query("update jobs set progress = coalesce(progress, '{}'::jsonb) || $2::jsonb where id::text = $1")
        .bind(&card_id)
        .bind(gtm_areas::wh::store::stringify(&card))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    replace_older(db, company, &card_id).await;
    Ok(Proposal::Kept(card_id))
}

/// Answer an approval once: true for the one answer that counts. No row (a card from before approvals were kept):
/// true, the caller's own check decides.
pub async fn claim_approval(
    db: &gtm_db::PgPool,
    id: &str,
    company: &str,
    yes: bool,
    by: Option<&str>,
) -> Result<Result<(), String>, sqlx::Error> {
    let mut c = db.acquire().await?;
    claim_approval_in(&mut c, id, company, yes, by).await
}

/// `claim_approval` inside the caller's transaction (a yes is kept together with what it starts).
pub async fn claim_approval_in(
    c: &mut sqlx::PgConnection,
    id: &str,
    company: &str,
    yes: bool,
    by: Option<&str>,
) -> Result<Result<(), String>, sqlx::Error> {
    let won: Option<String> = sqlx::query_scalar(
        "update approvals set state = $3, answered_by = $4::uuid, answered_at = now()
          where id = $1 and company_id = $2::uuid and state = 'pending' and expires_at > now() returning id",
    )
    .bind(id)
    .bind(company)
    .bind(if yes { "approved" } else { "denied" })
    .bind(by)
    .fetch_optional(&mut *c)
    .await?;
    if won.is_some() {
        return Ok(Ok(()));
    }
    let st: Option<(String, bool)> = sqlx::query_as(
        "select state, expires_at <= now() from approvals where id = $1 and company_id = $2::uuid",
    )
    .bind(id)
    .bind(company)
    .fetch_optional(&mut *c)
    .await?;
    Ok(match st {
        None => Ok(()),
        Some((s, _)) if s == "pending" => {
            Err("Nobody answered in 30 days, so it didn't run".into())
        }
        Some((s, _)) => Err(format!("Already decided: {s}")),
    })
}

/// Unanswered approvals past their time: expired (a "no"), said in their chat. The approval and its answer's card change
/// in one statement: a crash never leaves the approval expired and the card still asking.
pub async fn expire_approvals(db: &gtm_db::PgPool) -> Result<u64, sqlx::Error> {
    let rows = sqlx::query(
        "with gone as (
           update approvals set state = 'expired', answered_at = now() where state = 'pending' and expires_at <= now()
           returning company_id, job_id),
         card as (
           update jobs j set progress = jsonb_set(coalesce(j.progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(j.progress->>'text', '') || $1::text),
                  '{approve,state}', '\"expired\"')
             from gone where j.id = gone.job_id and j.company_id = gone.company_id and j.kind = 'chief.ask'
              and j.progress ? 'approve' and j.progress->'approve'->>'state' = 'asked'
           returning j.id)
         select company_id::text as co, job_id::text as job from gone",
    )
    .bind("\n\nNobody answered in 30 days, so it didn't run.")
    .fetch_all(db)
    .await?;
    for r in &rows {
        if let Some(job) = r.get::<Option<String>, _>("job") {
            // A plan step waiting on it: the same as not now.
            super::goal::finished(db, &job).await;
        }
    }
    let tools = expire_tool_calls(db).await?;
    Ok(rows.len() as u64 + tools)
}

/// What an expired card says in its chat.
const EXPIRED_LINE: &str = "\n\nNobody answered in 30 days, so it didn't run.";

/// Added tools' Approve cards past their time: the call, its answer's card (a chat answer's
/// `progress.approve`, or a team chat message's event) change in one statement, as built-in approvals do; then each
/// plan step waiting on one hears it (the same as not now). A card written after this (its answer was still being
/// written) is mended by `reconcile_outcomes` from the call's state.
pub async fn expire_tool_calls(db: &gtm_db::PgPool) -> Result<u64, sqlx::Error> {
    let rows: Vec<(Option<String>, Option<String>)> = sqlx::query_as(
        "with gone as (
           update added_tool_calls set state = 'expired', error = 'Nobody answered in 30 days', done_at = now()
            where state = 'asked' and expires_at <= now()
           returning company_id, ask_id, chat_id),
         card as (
           update jobs j set progress = jsonb_set(coalesce(j.progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(j.progress->>'text', '') || $1::text),
                  '{approve,state}', '\"expired\"')
             from gone where gone.chat_id is null and j.id::text = gone.ask_id and j.company_id = gone.company_id and j.kind = 'chief.ask'
              and j.progress ? 'approve' and j.progress->'approve'->>'state' = 'asked'
           returning j.id),
         team as (
           update chat_messages m set text = coalesce(m.text, '') || $1::text, event = coalesce(m.event, '{}'::jsonb) || '{\"done\": \"expired\"}'::jsonb
             from gone where gone.chat_id is not null and m.company_id = gone.company_id and m.chat_id = gone.chat_id and m.id = gone.ask_id
              and coalesce(m.event->>'done', '') = ''
           returning m.id)
         select ask_id, chat_id from gone",
    )
    .bind(EXPIRED_LINE)
    .fetch_all(db)
    .await?;
    for (ask, chat) in &rows {
        if let (Some(job), None) = (ask, chat) {
            super::goal::finished(db, job).await;
        }
    }
    Ok(rows.len() as u64)
}

/// Approval outcomes made whole again after a crash, from the records that decide them: an
/// approval answered no, expired or no longer current while its answer's card still asks; an approved action whose
/// record ended (`side_effects` done or failed) while the card still says running; an added tool's call decided or
/// finished while the card still asks, or left running by a stopped app (then `unknown`: it may have run there, the
/// person checks; it never runs again by itself). Each fixed card's plan step is told (`goal::finished`). At the
/// desktop's start everything left running is abandoned; in the minute sweep, after 15 minutes.
pub async fn reconcile_outcomes(
    db: &gtm_db::PgPool,
    starting_sole: bool,
) -> Result<usize, sqlx::Error> {
    let mut fixed: Vec<String> = sqlx::query_scalar(
        "update jobs j set progress = jsonb_set(j.progress, '{approve,state}',
                to_jsonb(case a.state when 'denied' then 'declined' else a.state end))
           from approvals a
          where a.job_id = j.id and a.company_id = j.company_id and j.kind = 'chief.ask'
            and j.progress->'approve'->>'state' = 'asked' and a.state in ('denied', 'expired', 'superseded')
          returning j.id::text",
    )
    .fetch_all(db)
    .await?;
    fixed.extend(
        sqlx::query_scalar::<_, String>(
            "update jobs j set progress = jsonb_set(j.progress, '{approve,state}', to_jsonb(e.state::text))
               from side_effects e
              where e.key = 'approval:' || j.id::text and j.kind = 'chief.ask' and e.state in ('done', 'failed')
                and j.progress->'approve'->>'state' = 'running' and coalesce(e.done_at, now()) < now() - interval '2 minutes'
              returning j.id::text",
        )
        .fetch_all(db)
        .await?,
    );
    // An added tool's call left running: unknown. Then every call whose outcome the card doesn't show yet.
    sqlx::query(
        "update added_tool_calls set state = 'unknown', error = 'The app stopped while it ran: it may have run there', done_at = now()
          where state = 'running' and ($1 or coalesce(started_at, created_at) < now() - interval '15 minutes')",
    )
    .bind(starting_sole)
    .execute(db)
    .await?;
    let calls: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "select j.id::text, j.company_id::text, c.state, c.server_name, c.tool from added_tool_calls c
           join jobs j on j.id::text = c.ask_id and j.company_id = c.company_id and j.kind = 'chief.ask'
          where c.chat_id is null and c.kind = 'change' and c.state in ('done', 'failed', 'declined', 'unknown', 'expired')
            and j.progress->'approve'->>'state' in ('asked', 'running')
            and ($1 or c.state = 'unknown' or coalesce(c.done_at, now()) < now() - interval '1 minute')
          limit 100",
    )
    .bind(starting_sole)
    .fetch_all(db)
    .await?;
    for (job, co, state, server, tool) in calls {
        let line = match state.as_str() {
            "done" => format!("Done in {server} › {tool}."),
            "failed" => format!("{server} › {tool} didn't work."),
            "declined" => "Not run.".to_owned(),
            "expired" => "Nobody answered in 30 days, so it didn't run.".to_owned(),
            _ => format!(
                "{server} › {tool}: the app stopped while it ran, so it may have run there. Check in {server} before asking again."
            ),
        };
        let r = sqlx::query(
            "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(progress->>'text', '') || $3::text),
               '{approve,state}', to_jsonb($4::text))
              where company_id = $1::uuid and id::text = $2 and progress->'approve'->>'state' in ('asked', 'running')",
        )
        .bind(&co)
        .bind(&job)
        .bind(format!("\n\n{line}"))
        .bind(&state)
        .execute(db)
        .await?;
        if r.rows_affected() > 0 {
            fixed.push(job);
        }
    }
    for j in &fixed {
        super::goal::finished(db, j).await;
    }
    Ok(fixed.len())
}

/// Before a send or a spend: a record that it started (false: it already started once; don't do it again).
pub async fn effect_begin(
    db: &gtm_db::PgPool,
    key: &str,
    company: &str,
    job: Option<&str>,
    what: &str,
) -> Result<bool, sqlx::Error> {
    let r = sqlx::query(
        "insert into side_effects (key, company_id, job_id, what) values ($1, $2::uuid, $3::uuid, $4) on conflict do nothing",
    )
    .bind(key)
    .bind(company)
    .bind(job)
    .bind(what)
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// After it: done (or failed, nothing went out).
pub async fn effect_done(db: &gtm_db::PgPool, key: &str, ok: bool) {
    let _ = sqlx::query("update side_effects set state = $2, done_at = now() where key = $1")
        .bind(key)
        .bind(if ok { "done" } else { "failed" })
        .execute(db)
        .await;
}

// ---- schedules ------------------------------------------------------------------------------------------------------

/// After a scheduled run ended: failures of one kind in a row back off (signed out, a limit) and, at 5, pause it.
pub async fn after_schedule_run(db: &gtm_db::PgPool, job: &str) {
    type Row = (String, String, String, Option<String>, String, Value);
    let r: Option<Row> = sqlx::query_as(
        "select j.company_id::text, j.schedule_id, j.state, j.error, j.kind, j.input from jobs j where j.id::text = $1 and j.schedule_id is not null",
    )
    .bind(job)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some((co, sched, state, error, job_kind, job_input)) = r else {
        return;
    };
    if state == "done" {
        let _ = sqlx::query(
            "update agent_schedules set fail_streak = 0, fail_kind = null, last_error = null, backoff_until = null
              where company_id = $1::uuid and id = $2",
        )
        .bind(&co)
        .bind(&sched)
        .execute(db)
        .await;
        return;
    }
    if state != "failed" {
        return;
    }
    let err = error.unwrap_or_default();
    let kind = runs::classify(&err);
    let row: Option<(i32, String)> = sqlx::query_as(
        "update agent_schedules set
            fail_streak = case when fail_kind = $3 then fail_streak + 1 else 1 end,
            fail_kind = $3, last_error = $4,
            backoff_until = case when $3 in ('account', 'limit')
              then now() + least(interval '5 minutes' * power(2, least(case when fail_kind = $3 then fail_streak else 0 end, 10)), interval '24 hours')
              else null end
          where company_id = $1::uuid and id = $2
         returning fail_streak, name",
    )
    .bind(&co)
    .bind(&sched)
    .bind(kind.name())
    .bind(&err)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some((streak, name)) = row else { return };
    if streak >= 5 {
        let _ = sqlx::query(
            "update agent_schedules set enabled = false, paused_reason = 'failing', paused_at = now(), fail_streak = 0
              where company_id = $1::uuid and id = $2",
        )
        .bind(&co)
        .bind(&sched)
        .execute(db)
        .await;
        let card = json!({
            "id": format!("paused:{sched}"), "agent": sched.split('.').next().unwrap_or("chief"), "grp": "needs",
            "urgent": "stopped", "title": format!("{name} paused after 5 failures"),
            "sub": format!("{}. Fix it, then switch the schedule back on.", err.trim_end_matches('.')),
            "primary": { "label": "Try again" }, "source": format!("job:{job}"),
            "action": { "kind": "job", "job": job_kind, "input": retry_input(&job_input), "say": "Started again", "failedJob": job },
        });
        if let Err(e) = super::work::put_need_db(db, &co, &card).await {
            eprintln!("[schedules] paused card: {e}");
        }
    }
}

// ---- actions --------------------------------------------------------------------------------------------------------

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let id = sv(g(b, "id"));
    let row: Option<(String, Option<String>, String, Option<String>)> = sqlx::query_as(
        "select j.state, j.created_by::text, j.kind, coalesce(j.chat_id, j.input->>'chatId', p.chat_id, p.input->>'chatId')
           from jobs j left join jobs p on p.company_id = j.company_id and p.id::text = j.input->>'cardOf'
          where j.company_id = $1::uuid and j.id::text = $2",
    )
    .bind(cx.co())
    .bind(&id)
    .fetch_optional(cx.db())
    .await?;
    let Some((state, by, kind, chat)) = row else {
        return Err(bad(cx.tr("That's gone", &[])));
    };
    // Another member's private chat answer: as if it didn't exist (its id shows on company-wide cards). An editor may still Stop anyone's work, but sees nothing of it.
    let mine = by.as_deref() == Some(cx.s.user.id.as_str());
    let visible = gtm_areas::b::chat_store::may_see_job(
        cx.db(),
        cx.co(),
        chat.as_deref(),
        by.as_deref(),
        &cx.s.user.id,
    )
    .await?;
    if !visible && (name == "chief.runEvents" || cx.s.role < gtm_areas::b::Role::Editor) {
        return Err(bad(cx.tr("That's gone", &[])));
    }
    match name {
        "chief.runEvents" => {
            let after = g(b, "after").as_i64().unwrap_or(0);
            let events = runs::after(cx.db(), &id, after).await?;
            // The site text the run's tools returned (for checking where a quoted fact came from).
            let reads: Option<Value> = sqlx::query_scalar(
                "select progress->'reads' from jobs where company_id = $1::uuid and id::text = $2",
            )
            .bind(cx.co())
            .bind(&id)
            .fetch_optional(cx.db())
            .await?
            .flatten();
            Ok(
                json!({ "state": state, "events": events, "reads": reads.unwrap_or_else(|| json!([])) }),
            )
        }
        "chief.stopAsk" => {
            // Your own answer, or an editor's call on anyone's work.
            if !mine && cx.s.role < gtm_areas::b::Role::Editor {
                return Err(bad(cx.tr("You can look but not change things here", &[])));
            }
            let mut state = state;
            if state == "queued" {
                let msg = if kind == "chief.ask" {
                    "Stopped."
                } else {
                    "Stopped by you."
                };
                let stopped: Option<String> = sqlx::query_scalar(
                    "update jobs set state = $3, done_at = now(), error = case when $3 = 'failed' then $4 end,
                            progress = progress || jsonb_build_object('stopped', true, 'text', $4::text)
                      where company_id = $1::uuid and id::text = $2 and state = 'queued' returning state",
                )
                .bind(cx.co())
                .bind(&id)
                .bind(if kind == "chief.ask" { "done" } else { "failed" })
                .bind(msg)
                .fetch_optional(cx.db())
                .await?;
                if stopped.is_some() {
                    return Ok(json!({ "ok": true }));
                }
                // The worker claimed it between the read and the update: stop it as running.
                state = sqlx::query_scalar(
                    "select state from jobs where company_id = $1::uuid and id::text = $2",
                )
                .bind(cx.co())
                .bind(&id)
                .fetch_optional(cx.db())
                .await?
                .unwrap_or_default();
            }
            if state != "running" {
                return Ok(if visible {
                    json!({ "ok": true, "already": state })
                } else {
                    json!({ "ok": true })
                });
            }
            sqlx::query("update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where company_id = $1::uuid and id::text = $2")
                .bind(cx.co())
                .bind(&id)
                .execute(cx.db())
                .await?;
            // The run here: at once. The CLI on this computer: through the bridge (its whole process group).
            let here = STOPS.lock().ok().and_then(|m| m.get(&id).cloned());
            if let Some(n) = here {
                n.notify_one();
            }
            stop_cli(&id).await;
            Ok(json!({ "ok": true }))
        }
        _ => Err(bad(format!("No action {name}"))),
    }
}

/// Ask the AI bridge to stop a run's CLI (nothing when there is no bridge).
pub async fn stop_cli(run: &str) {
    let base = std::env::var("AI_BASE_URL").unwrap_or_default();
    if base.is_empty() || std::env::var("GTM_DESKTOP").as_deref() != Ok("1") {
        return;
    }
    let key = std::env::var("AI_API_KEY").unwrap_or_default();
    let _ = gtm_providers::http()
        .post(format!("{}/runs/{run}/stop", base.trim_end_matches('/')))
        .bearer_auth(key)
        .timeout(Duration::from_secs(5))
        .send()
        .await;
}

/// Failure kind of a message (for the runner).
pub fn kind_of(msg: &str) -> Failure {
    runs::classify(msg)
}
