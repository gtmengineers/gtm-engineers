//! Durable jobs (Node `pipeline/jobs/durable.ts`): long work (an AI writing, pictures being made) is a row in
//! `durable_jobs`, never only in this process's memory, so a restart doesn't leave the screen saying "Making…" forever.
//!
//!   [`start`]   saves the input (never a secret: a customer's own key is read again when the job runs) and runs it here
//!   [`Ctx::save`] the runner records its progress as it goes; the screen reads it, and a resumed run reuses it
//!   beat        every 30 s while this process runs it
//!   [`resume`]  the worker's minute: a job nobody has beaten for 3 minutes (its process was replaced) is claimed once and
//!               run again with the progress it had, also after days with the app closed (up to 30); one that keeps
//!               stopping again right after it starts says it stopped instead ([`MAX_TRIES`]), its hold settled
//!
//! A kind's runner for resuming is registered with [`define`] (the worker does it at start, from the environment); a
//! job started here runs the runner it was started with.
use serde_json::Value;
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};

pub const BEAT_SECS: u64 = 30;
pub const STALE_SECS: i64 = 3 * 60;
/// The app may be closed for days: whatever saved its progress carries on for this long after it last ran.
pub const KEEP_DAYS: i32 = 30;
/// Tries in a row that each stopped within minutes: then something is wrong with the job itself, and it says so.
pub const MAX_TRIES: i32 = 10;
/// A run that lasted this many beats (5 minutes) wasn't stopped by the job itself: the tries start over.
const STEADY_BEATS: u32 = 10;
pub const STOPPED: &str = "It stopped before it finished. Start it again.";
const GENERIC: &str = "Something went wrong. Start it again.";

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;
/// A runner: its final progress (merged over what's saved), or a plain message to show. A message that starts with
/// `\0` (or is empty) is a code error: logged, and the screen gets the generic line.
pub type Runner = Arc<dyn Fn(Ctx) -> BoxFut<Result<Option<Value>, String>> + Send + Sync>;

static RUNNERS: LazyLock<Mutex<HashMap<String, Runner>>> = LazyLock::new(Default::default);
/// Jobs this process is running right now (never the source of truth: the table is).
static HERE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// A runner from an async closure.
pub fn runner<F, Fut>(f: F) -> Runner
where
    F: Fn(Ctx) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<Option<Value>, String>> + Send + 'static,
{
    Arc::new(move |c| Box::pin(f(c)))
}

/// Is a job of this kind running for this owner (here, or carried on by the worker)? `input_match` is an extra SQL
/// condition on `input` with `$3` bound to `arg` (e.g. `lower(input->>'topic') = lower($3)`).
pub async fn busy(db: &PgPool, kind: &str, owner: &str, input_match: &str, arg: &str) -> bool {
    sqlx::query_scalar::<_, i32>(&format!(
        "select 1 from durable_jobs where kind = $1 and owner = $2 and state = 'running' and {input_match} limit 1"
    ))
    .bind(kind)
    .bind(owner)
    .bind(arg)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .is_some()
}

/// Register the runner the worker uses to carry a job of this kind on.
pub fn define(kind: &str, run: Runner) {
    RUNNERS
        .lock()
        .expect("runners")
        .insert(kind.to_owned(), run);
}
pub fn running_here(id: &str) -> bool {
    HERE.lock().expect("here").contains(id)
}

/// One job as the runner sees it.
#[derive(Clone)]
pub struct Ctx {
    pub id: String,
    pub owner: String,
    pub input: Value,
    progress: Arc<Mutex<Value>>,
    /// True when this run carries on after a restart.
    pub resumed: bool,
    db: PgPool,
}
impl Ctx {
    pub fn progress(&self) -> Value {
        self.progress.lock().expect("progress").clone()
    }
    /// Record progress (merged into what's saved). The screen sees it at the next look; a resumed run starts from it.
    pub async fn save(&self, p: Value) {
        let cur = {
            let mut cur = self.progress.lock().expect("progress");
            merge(&mut cur, p);
            cur.clone()
        };
        if let Err(e) =
            sqlx::query("update durable_jobs set progress = $2::jsonb, beat = now() where id = $1")
                .bind(&self.id)
                .bind(&cur)
                .execute(&self.db)
                .await
        {
            eprintln!("durable save {}: {e}", self.id);
        }
    }
}
fn merge(cur: &mut Value, p: Value) {
    match (cur.as_object_mut(), p) {
        (Some(c), Value::Object(p)) => c.extend(p),
        (_, p) => *cur = p,
    }
}

/// One saved job.
#[derive(Debug, Clone)]
pub struct JobRow {
    pub id: String,
    pub kind: String,
    pub owner: String,
    /// running | done | failed
    pub state: String,
    pub input: Value,
    pub progress: Value,
    pub error: Option<String>,
    pub runs: i32,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..16].to_owned()
}

/// Start a job: saved first, then run in this process with `run`. Returns its id at once.
pub async fn start(
    db: &PgPool,
    kind: &str,
    owner: &str,
    input: Value,
    progress: Value,
    id: Option<String>,
    run: Runner,
) -> Result<String, sqlx::Error> {
    let id = id.unwrap_or_else(new_id);
    // The job its paid work is for, kept with it: a restart carries on spending for that job and its plan, never for no
    // one.
    let mut input = input;
    if let (Some(j), Some(o)) = (gtm_engine::ledger::current_job(), input.as_object_mut()) {
        o.entry("_forJob").or_insert(Value::String(j.to_string()));
    }
    // And whose budget pays for it.
    let who = gtm_providers::spend::who();
    if let Some(o) = input.as_object_mut() {
        if let Some(p) = who.person {
            o.entry("_person").or_insert(Value::String(p));
        }
        if let Some(p) = gtm_engine::budgets::payer() {
            o.entry("_paysFrom")
                .or_insert(serde_json::json!([p.budget_id, p.by]));
        }
    }
    sqlx::query("insert into durable_jobs (id, kind, owner, input, progress) values ($1, $2, $3, $4::jsonb, $5::jsonb)")
        .bind(&id)
        .bind(kind)
        .bind(owner)
        .bind(&input)
        .bind(&progress)
        .execute(db)
        .await?;
    spawn(
        db.clone(),
        id.clone(),
        kind.to_owned(),
        owner.to_owned(),
        input,
        progress,
        false,
        run,
    );
    Ok(id)
}

/// One job, only for its owner. A running job nobody has beaten for 30 days reads as stopped.
pub async fn get(db: &PgPool, kind: &str, id: &str, owner: &str) -> Option<JobRow> {
    let ok_id = (6..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !ok_id {
        return None;
    }
    let (mut r, stale): (JobRow, bool) = sqlx::query_as::<_, (String, String, String, String, Value, Value, Option<String>, i32, bool)>(
        "select id, kind, owner, state, input, progress, error, runs, beat < now() - make_interval(days => $4) from durable_jobs where id = $1 and kind = $2 and owner = $3",
    )
    .bind(id)
    .bind(kind)
    .bind(owner)
    .bind(KEEP_DAYS)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .map(|(id, kind, owner, state, input, progress, error, runs, stale)| {
        (JobRow { id, kind, owner, state, input, progress, error, runs }, stale)
    })?;
    if r.state == "running" && stale && !running_here(id) {
        r.state = "failed".into();
        r.error = Some(STOPPED.into());
    }
    Some(r)
}

#[allow(clippy::too_many_arguments)]
fn spawn(
    db: PgPool,
    id: String,
    kind: String,
    owner: String,
    input: Value,
    progress: Value,
    resumed: bool,
    run: Runner,
) {
    HERE.lock().expect("here").insert(id.clone());
    let ctx = Ctx {
        id: id.clone(),
        owner,
        input,
        progress: Arc::new(Mutex::new(if progress.is_null() {
            Value::Object(Default::default())
        } else {
            progress
        })),
        resumed,
        db: db.clone(),
    };
    tokio::spawn(gtm_engine::spend::carry(async move {
        let beat_db = db.clone();
        let beat_id = id.clone();
        let beat = tokio::spawn(async move {
            let mut t = tokio::time::interval(std::time::Duration::from_secs(BEAT_SECS));
            t.tick().await;
            let mut beats = 0u32;
            loop {
                t.tick().await;
                beats = beats.saturating_add(1);
                let _ = sqlx::query(
                    "update durable_jobs set beat = now(), runs = case when $2 then 1 else runs end where id = $1 and state = 'running'",
                )
                .bind(&beat_id)
                .bind(beats == STEADY_BEATS)
                .execute(&beat_db)
                .await;
            }
        });
        // Its paid work is for the job, the person and the budget that started it (080).
        let mut who = gtm_providers::spend::who();
        if let Some(p) = ctx.input["_person"].as_str() {
            who.person = Some(p.to_owned());
        }
        if let Ok(p) = serde_json::from_value(ctx.input["_paysFrom"].clone()) {
            who.pays_from = Some(p);
        }
        let work = run(ctx.clone());
        let out = match ctx.input["_forJob"].as_str().map(str::to_owned) {
            Some(j) => {
                let work = gtm_engine::ledger::for_job(&j, work);
                Box::pin(gtm_providers::spend::for_who(who, work)).await
            }
            None => Box::pin(gtm_providers::spend::for_who(who, work)).await,
        };
        beat.abort();
        let (state, error) = match out {
            Ok(p) => {
                if let Some(p) = p {
                    merge(&mut ctx.progress.lock().expect("progress"), p);
                }
                ("done", None)
            }
            Err(e) => {
                let plain = !e.is_empty() && !e.starts_with('\u{0}');
                if !plain {
                    eprintln!("durable job {kind} {id}: {}", e.trim_start_matches('\u{0}'));
                }
                (
                    "failed",
                    Some(if plain {
                        crate::toolkit::js::slice(&e, 300)
                    } else {
                        GENERIC.to_owned()
                    }),
                )
            }
        };
        let cur = ctx.progress();
        let _ = sqlx::query("update durable_jobs set state = $2, progress = $3::jsonb, error = $4, done_at = now(), beat = now() where id = $1")
            .bind(&id)
            .bind(state)
            .bind(&cur)
            .bind(error)
            .execute(&db)
            .await;
        HERE.lock().expect("here").remove(&id);
    }));
}

/// The worker's minute: carry on every job whose process was replaced. Returns how many it picked up. Kinds with no
/// runner registered here are left for a process that has one.
pub async fn resume(db: &PgPool) -> Result<usize, sqlx::Error> {
    give_up(db).await?;
    let kinds: Vec<String> = RUNNERS.lock().expect("runners").keys().cloned().collect();
    if kinds.is_empty() {
        return Ok(0);
    }
    let stale: Vec<(String, String, String, Value, Value)> = sqlx::query_as(
        "select id, kind, owner, input, progress from durable_jobs where state = 'running' and kind = any($1) and beat < now() - make_interval(secs => $2) order by started_at limit 20",
    )
    .bind(&kinds)
    .bind(STALE_SECS as f64)
    .fetch_all(db)
    .await?;
    let mut n = 0;
    for (id, kind, owner, input, progress) in stale {
        if running_here(&id) {
            continue;
        }
        // Claimed once: only while nobody has beaten it for 3 minutes (a second claimer sees our fresh beat).
        let got = sqlx::query("update durable_jobs set beat = now(), runs = runs + 1 where id = $1 and state = 'running' and beat < now() - make_interval(secs => $2)")
            .bind(&id)
            .bind(STALE_SECS as f64)
            .execute(db)
            .await?
            .rows_affected();
        if got == 0 {
            continue;
        }
        let Some(run) = RUNNERS.lock().expect("runners").get(&kind).cloned() else {
            continue;
        };
        spawn(db.clone(), id, kind, owner, input, progress, true, run);
        n += 1;
    }
    Ok(n)
}

/// Jobs that stopped again and again, or weren't carried on for 30 days: they say so, and the money is settled first
/// (what they already spent is recorded, the rest of their hold goes back).
async fn give_up(db: &PgPool) -> Result<(), sqlx::Error> {
    let over: Vec<(String, Value, Value)> = sqlx::query_as(
        "select id, input, progress from durable_jobs where state = 'running' and beat < now() - make_interval(secs => $1)
            and (runs >= $2 or beat < now() - make_interval(days => $3)) limit 100",
    )
    .bind(STALE_SECS as f64)
    .bind(MAX_TRIES)
    .bind(KEEP_DAYS)
    .fetch_all(db)
    .await?;
    for (id, input, progress) in over {
        if running_here(&id) {
            continue;
        }
        let mut holds: Vec<String> = sqlx::query_scalar(
            "select v->>'hold' from ad_jobs, jsonb_array_elements(case when jsonb_typeof(versions) = 'array' then versions else '[]'::jsonb end) v
              where id = $1 and v->>'hold' is not null",
        )
        .bind(&id)
        .fetch_all(db)
        .await?;
        holds.extend(
            [&input["costRow"], &progress["hold"]]
                .into_iter()
                .filter_map(|h| h.as_str().map(str::to_owned)),
        );
        let spent = progress["paid"]["spent"].as_f64().unwrap_or(0.);
        for h in holds {
            // Paid requests inside a hold keep their own rows; one that may have gone out unanswered keeps its hold.
            let r = if spent > 0. {
                gtm_engine::ledger::settle(
                    db,
                    &h,
                    spent,
                    None,
                    Some("Stopped; charged for what it had already read"),
                    None,
                    Default::default(),
                )
                .await
            } else {
                gtm_engine::ledger::refund(db, &h).await
            };
            if let Err(e) = r {
                eprintln!("durable job {id}: its hold {h}: {e}");
            }
        }
        sqlx::query("update durable_jobs set state = 'failed', error = $2, done_at = now() where id = $1 and state = 'running'")
            .bind(&id)
            .bind(STOPPED)
            .execute(db)
            .await?;
    }
    Ok(())
}

/// Finished jobs are kept 7 days (the screen may look once more), then removed.
pub async fn sweep(db: &PgPool) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "delete from durable_jobs where state <> 'running' and done_at < now() - interval '7 days'",
    )
    .execute(db)
    .await?
    .rows_affected())
}
