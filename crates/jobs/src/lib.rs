//! gtm-jobs: the background job runner, replacing graphile-worker.
//!
//! - One way to add work: [`add`] / [`add_many`] (one statement for any number of jobs; Node made one call per job
//!   and created a new graphile client per enqueue in 13 places, cleanup.md 4.4–4.5).
//! - Workers claim due jobs with `FOR UPDATE SKIP LOCKED`, wake on `LISTEN pipeline_jobs`, and poll every 30 s only
//!   as a fallback. Success deletes the row; failure sets the next try `e^attempts` seconds later (graphile's rule)
//!   until `max_attempts`, then the row stays with its error.
//! - A claimed job has a lease: its owner (this launch's [`boot_id`] or the worker's id), a fence number and an end
//!   [`LEASE_SECS`] ahead, renewed every [`HEARTBEAT`]. Finishing writes only while owner and fence still match, so a
//!   worker that slept past its lease changes nothing. A sweep every [`SWEEP`] hands expired leases back (the try not
//!   counted; after 3 interruptions the job stops for good). The single desktop worker also hands back, at start,
//!   every job an earlier launch held (it is gone).
//! - A database error never ends the worker: it is logged, the worker waits (1 s doubling to 30 s) and carries on;
//!   [`health`] says "restarting" meanwhile (the menu bar shows it).
//! - Shutdown stops claiming, gives running jobs [`Runner::grace`] to finish, then releases what's left (attempt
//!   not counted) so the next launch picks it up. While something is on its way out (a send, a post, a payment:
//!   [`hold`]) it waits longer, up to [`HOLD`].

pub mod cron;
pub mod route;

use futures_util::future::BoxFuture;
use serde_json::Value;
use sqlx::{PgPool, Row, postgres::PgListener};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Notify, Semaphore};

/// Rows locked before leases (no lease end) count as dead after this.
pub const STALE: &str = "4 hours";
const POLL: Duration = Duration::from_secs(30);
/// A lease runs this long unless renewed.
pub const LEASE_SECS: i64 = 300;
/// Leases are renewed this often.
pub const HEARTBEAT: Duration = Duration::from_secs(60);
/// Expired leases are looked for this often.
pub const SWEEP: Duration = Duration::from_secs(60);
/// Running jobs get this long to finish when the worker stops.
pub const GRACE: Duration = Duration::from_secs(15);
/// The grace on the desktop's quit: short jobs end, long ones are handed back at once and carry on at the next launch.
pub const GRACE_DESKTOP: Duration = Duration::from_secs(1);
/// The most a stop waits for something on its way out ([`hold`]).
pub const HOLD: Duration = Duration::from_secs(8);
/// After this many interruptions a job is not handed back again.
pub const MAX_INTERRUPTED: i32 = 3;

/// This launch's id: the owner on every lease it takes.
pub fn boot_id() -> &'static str {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        format!("boot-{}-{:x}", std::process::id(), nanos & 0xffff_ffff_ffff)
    })
}

static HEALTH: AtomicU8 = AtomicU8::new(0);
static HEALTH_AT: AtomicI64 = AtomicI64::new(0);
static BUSY: AtomicUsize = AtomicUsize::new(0);
const H_STOPPED: u8 = 0;
const H_RUNNING: u8 = 1;
const H_RESTARTING: u8 = 2;

fn set_health(h: u8) {
    HEALTH.store(h, Ordering::SeqCst);
    HEALTH_AT.store(chrono::Utc::now().timestamp(), Ordering::SeqCst);
}

/// The worker's state for the menu bar: "running", "restarting" (a database error; it is trying again) or "stopped"
/// (not started, or ended).
pub fn health() -> &'static str {
    match HEALTH.load(Ordering::SeqCst) {
        H_RUNNING => "running",
        H_RESTARTING => "restarting",
        _ => "stopped",
    }
}

/// How many jobs this process is running now (the updater waits for 0).
pub fn busy() -> usize {
    BUSY.load(Ordering::SeqCst)
}

/// Mark the worker restarting (its supervisor starts it again).
pub fn mark_restarting() {
    set_health(H_RESTARTING);
}

/// Mark the worker stopped (a caller whose worker ended).
pub fn mark_stopped() {
    set_health(H_STOPPED);
}

/// A running task's work.
pub type Work = BoxFuture<'static, Result<(), String>>;

/// What work hands on to the jobs it queues (the spending guard sets it: the job and operation a paid request is
/// for). `pack` reads it where a job is added; `run` puts it back around the job when it runs.
pub struct Carry {
    /// Given the payload it would travel with; None: nothing to add.
    pub pack: fn(&Value) -> Option<Value>,
    pub run: fn(Option<Value>, &Value, Work) -> Work,
}
static CARRY: OnceLock<Carry> = OnceLock::new();
/// The payload key it travels under (taken out before the task sees its payload).
pub const CARRIED: &str = "_carried";

/// Set the process's [`Carry`]. Later calls keep the first.
pub fn set_carry(c: Carry) {
    let _ = CARRY.set(c);
}

/// A job to add.
#[derive(Debug, Clone, Default)]
pub struct NewJob {
    pub task: String,
    pub payload: Value,
    /// De-duplication: a waiting job with this key is replaced; a running one keeps running and this one follows.
    pub key: Option<String>,
    pub run_at: Option<chrono::DateTime<chrono::Utc>>,
    pub priority: i32,
    pub max_attempts: Option<i32>,
}

impl NewJob {
    pub fn new(task: &str, payload: Value) -> Self {
        NewJob {
            task: task.into(),
            payload,
            ..Default::default()
        }
    }
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn run_at(mut self, at: chrono::DateTime<chrono::Utc>) -> Self {
        self.run_at = Some(at);
        self
    }
    pub fn max_attempts(mut self, n: i32) -> Self {
        self.max_attempts = Some(n);
        self
    }
}

pub async fn add(db: &PgPool, job: NewJob) -> Result<(), sqlx::Error> {
    add_many(db, vec![job]).await
}

/// Any number of jobs in one round trip. Keys: a running job with the key lets go of it first.
pub async fn add_many(db: &PgPool, jobs: Vec<NewJob>) -> Result<(), sqlx::Error> {
    if jobs.is_empty() {
        return Ok(());
    }
    let mut jobs = jobs;
    if let Some(c) = CARRY.get() {
        // A job due later (a schedule's next run) is its own work, not part of what is going on now.
        let soon = chrono::Utc::now() + chrono::Duration::minutes(10);
        for j in &mut jobs {
            if j.run_at.is_none_or(|t| t <= soon)
                && let Some(ctx) = (c.pack)(&j.payload)
                && let Some(o) = j.payload.as_object_mut()
            {
                o.entry(CARRIED).or_insert(ctx);
            }
        }
    }
    let mut tx = db.begin().await?;
    add_many_in(&mut tx, jobs).await?;
    tx.commit().await
}

/// `add_many` in the caller's transaction: the work's own row and its queue entry commit together.
pub async fn add_many_in(
    tx: &mut sqlx::PgConnection,
    jobs: Vec<NewJob>,
) -> Result<(), sqlx::Error> {
    if jobs.is_empty() {
        return Ok(());
    }
    let keys: Vec<String> = jobs.iter().filter_map(|j| j.key.clone()).collect();
    if !keys.is_empty() {
        sqlx::query(
            "update pipeline.job_queue set key = null where key = any($1) and locked_at is not null",
        )
        .bind(&keys)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "insert into pipeline.job_queue (task, payload, key, run_at, priority, max_attempts)
         select t, p, k, coalesce(r, now()), pr, coalesce(m, 25)
           from unnest($1::text[], $2::jsonb[], $3::text[], $4::timestamptz[], $5::int[], $6::int[]) as x(t, p, k, r, pr, m)
         on conflict (key) do update set task = excluded.task, payload = excluded.payload, run_at = excluded.run_at,
           priority = excluded.priority, max_attempts = excluded.max_attempts, attempts = 0, last_error = null,
           updated_at = now()",
    )
    .bind(jobs.iter().map(|j| j.task.clone()).collect::<Vec<_>>())
    .bind(jobs.iter().map(|j| j.payload.clone()).collect::<Vec<_>>())
    .bind(jobs.iter().map(|j| j.key.clone()).collect::<Vec<_>>())
    .bind(jobs.iter().map(|j| j.run_at).collect::<Vec<_>>())
    .bind(jobs.iter().map(|j| j.priority).collect::<Vec<_>>())
    .bind(jobs.iter().map(|j| j.max_attempts).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// What a task sees about its job.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: i64,
    pub task: String,
    pub payload: Value,
    pub attempts: i32,
    pub max_attempts: i32,
    /// The lease's fence: a later claim of the same row has a bigger one.
    pub fence: i64,
}

impl Job {
    /// The last allowed try (Node's run_cell marks the cell failed for good then).
    pub fn is_final(&self) -> bool {
        self.attempts >= self.max_attempts
    }
}

pub type TaskFn = Arc<dyn Fn(Job) -> BoxFuture<'static, Result<(), String>> + Send + Sync>;

/// The tasks this worker runs, each with a time limit.
#[derive(Default, Clone)]
pub struct Tasks(HashMap<String, (TaskFn, Duration)>, HashSet<String>);

impl Tasks {
    pub fn add<F, Fut>(&mut self, name: &str, limit: Duration, f: F) -> &mut Self
    where
        F: Fn(Job) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        self.0
            .insert(name.into(), (Arc::new(move |j| Box::pin(f(j))), limit));
        self
    }
    pub fn names(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
    /// Tasks a stop lets finish ([`hold`]): they send, post or pay.
    pub fn finish_first(&mut self, names: &[&str]) -> &mut Self {
        self.1.extend(names.iter().map(|n| (*n).to_owned()));
        self
    }
    /// Keep only the named tasks (a test run of a few tasks against a shared database).
    pub fn only(&mut self, names: &[&str]) -> &mut Self {
        self.0.retain(|k, _| names.contains(&k.as_str()));
        self
    }
}

/// Paused: runners claim no new jobs (running ones finish). The desktop app sets it when the disk is nearly full, so
/// agents stop writing before Postgres runs out of room, and clears it once there is space again.
static PAUSED: AtomicBool = AtomicBool::new(false);

pub fn set_paused(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

pub fn paused() -> bool {
    PAUSED.load(Ordering::SeqCst)
}

static HOLDS: AtomicUsize = AtomicUsize::new(0);

/// Something is on its way out (a send, a post, a payment) until this is dropped: a stop lets it finish first, so it
/// isn't cut between going out and being written down.
#[must_use]
pub struct Hold(());
pub fn hold() -> Hold {
    HOLDS.fetch_add(1, Ordering::SeqCst);
    Hold(())
}
impl Drop for Hold {
    fn drop(&mut self) {
        HOLDS.fetch_sub(1, Ordering::SeqCst);
    }
}
/// Is anything on its way out now?
pub fn held() -> bool {
    HOLDS.load(Ordering::SeqCst) > 0
}

pub struct Runner {
    pub db: PgPool,
    pub tasks: Tasks,
    pub concurrency: usize,
    pub worker_id: String,
    pub grace: Duration,
    /// The only worker on this database (the desktop app): at start, jobs held by any other owner are handed back.
    pub sole: bool,
    stop: Arc<AtomicBool>,
    wake: Arc<Notify>,
}

impl Runner {
    pub fn new(db: PgPool, tasks: Tasks, concurrency: usize, worker_id: &str) -> Self {
        Runner {
            db,
            tasks,
            concurrency: concurrency.max(1),
            worker_id: worker_id.into(),
            grace: GRACE,
            sole: false,
            stop: Arc::default(),
            wake: Arc::default(),
        }
    }

    /// A handle that stops the runner (it finishes or releases running jobs, then `run` returns).
    pub fn stopper(&self) -> impl Fn() + Send + Sync + 'static {
        let (stop, wake) = (self.stop.clone(), self.wake.clone());
        move || {
            stop.store(true, Ordering::SeqCst);
            wake.notify_one();
        }
    }

    /// Wait `d`, or less if stopped or woken.
    async fn pause(&self, d: Duration) {
        tokio::select! {
            _ = tokio::time::sleep(d) => {}
            _ = self.wake.notified() => {}
        }
    }

    /// Runs until stopped. Database errors are logged and waited out; they never end it.
    pub async fn run(&self) -> Result<(), sqlx::Error> {
        let names = self.tasks.names();
        let slots = Arc::new(Semaphore::new(self.concurrency));
        let mut listener: Option<PgListener> = None;
        let mut running = tokio::task::JoinSet::new();
        let mut backoff = Duration::from_secs(1);
        let mut beat_at = Instant::now();
        let mut swept_at: Option<Instant> = None;
        let mut first = true;
        set_health(H_RUNNING);
        while !self.stop.load(Ordering::SeqCst) {
            let step: Result<bool, sqlx::Error> = async {
                if listener.is_none() {
                    let mut l = PgListener::connect_with(&self.db).await?;
                    l.listen("pipeline_jobs").await?;
                    listener = Some(l);
                }
                if first && self.sole {
                    let n = self.release_others().await?;
                    if n > 0 {
                        eprintln!("gtm jobs: {n} jobs an earlier launch held were handed back");
                    }
                }
                first = false;
                if swept_at.is_none_or(|t| t.elapsed() >= SWEEP) {
                    let n = sweep(&self.db).await?;
                    if n > 0 {
                        eprintln!("gtm jobs: {n} jobs with an expired lease handed back");
                    }
                    swept_at = Some(Instant::now());
                }
                if beat_at.elapsed() >= HEARTBEAT {
                    self.heartbeat().await?;
                    beat_at = Instant::now();
                }
                // Paused (low disk): nothing new starts; running work finishes.
                let free = if paused() {
                    0
                } else {
                    slots.available_permits()
                };
                let mut claimed = 0;
                if free > 0 {
                    for mut job in self.claim(&names, free).await? {
                        claimed += 1;
                        let Ok(permit) = slots.clone().acquire_owned().await else {
                            break;
                        };
                        let Some((f, limit)) = self.tasks.0.get(&job.task).cloned() else {
                            continue;
                        };
                        let db = self.db.clone();
                        let wake = self.wake.clone();
                        let me = self.worker_id.clone();
                        let out_going = self.tasks.1.contains(&job.task).then(hold);
                        BUSY.fetch_add(1, Ordering::SeqCst);
                        running.spawn(async move {
                            let (id, task, fence) = (job.id, job.task.clone(), job.fence);
                            let carried =
                                job.payload.as_object_mut().and_then(|o| o.remove(CARRIED));
                            let work = match CARRY.get() {
                                Some(c) => {
                                    let payload = job.payload.clone();
                                    (c.run)(carried, &payload, f(job))
                                }
                                None => f(job),
                            };
                            let out = match tokio::time::timeout(limit, work).await {
                                Ok(r) => r,
                                Err(_) => Err(format!("timed out after {} s", limit.as_secs())),
                            };
                            gtm_telemetry::count_job(&task, out.is_ok());
                            match finish(&db, id, &me, fence, out).await {
                                Ok(false) => eprintln!(
                                    "gtm jobs: {task} {id} lost its lease; its result was dropped"
                                ),
                                Err(e) => eprintln!("gtm jobs: {task} {id} finish: {e}"),
                                Ok(true) => {}
                            }
                            BUSY.fetch_sub(1, Ordering::SeqCst);
                            drop(out_going);
                            drop(permit);
                            wake.notify_one();
                        });
                    }
                }
                Ok(claimed > 0 && claimed == free)
            }
            .await;
            while running.try_join_next().is_some() {}
            match step {
                // A full batch means more may be waiting: look again straight away.
                Ok(true) => {
                    backoff = Duration::from_secs(1);
                    set_health(H_RUNNING);
                    continue;
                }
                Ok(false) => {
                    backoff = Duration::from_secs(1);
                    set_health(H_RUNNING);
                }
                Err(e) => {
                    eprintln!(
                        "gtm jobs: database error, trying again in {} s: {e}",
                        backoff.as_secs()
                    );
                    set_health(H_RESTARTING);
                    listener = None;
                    self.pause(backoff).await;
                    backoff = (backoff * 2).min(Duration::from_secs(30));
                    continue;
                }
            }
            // Otherwise sleep until: a new job (NOTIFY), a slot frees up, stop, the next job's time (a retry or a
            // job added for later), the next heartbeat or sweep, or the fallback poll.
            let next = self
                .next_due(&names)
                .await
                .unwrap_or(POLL)
                .min(POLL)
                .min(HEARTBEAT.saturating_sub(beat_at.elapsed()))
                .max(Duration::from_millis(10));
            let recv = async {
                match listener.as_mut() {
                    Some(l) => l.recv().await.map(|_| ()),
                    None => std::future::pending().await,
                }
            };
            let mut lost = false;
            tokio::select! {
                n = recv => { if n.is_err() { lost = true; } }
                _ = self.wake.notified() => {}
                _ = tokio::time::sleep(next) => {}
            }
            if lost {
                listener = None;
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        // Shutting down: let running jobs finish within the grace time, then hand the rest back.
        let since = Instant::now();
        loop {
            while running.try_join_next().is_some() {}
            let most = if held() {
                self.grace.max(HOLD)
            } else {
                self.grace
            };
            if running.is_empty() || since.elapsed() >= most {
                break;
            }
            let _ = tokio::time::timeout(Duration::from_millis(50), running.join_next()).await;
        }
        let left = running.len();
        running.abort_all();
        BUSY.fetch_sub(left.min(BUSY.load(Ordering::SeqCst)), Ordering::SeqCst);
        let r = sqlx::query(
            "update pipeline.job_queue set locked_by = null, locked_at = null, lease_expires_at = null,
                    attempts = greatest(attempts - 1, 0)
              where locked_by = $1",
        )
        .bind(&self.worker_id)
        .execute(&self.db)
        .await;
        set_health(H_STOPPED);
        r.map(|_| ())
    }

    /// Renew every lease this worker holds.
    async fn heartbeat(&self) -> Result<(), sqlx::Error> {
        sqlx::query(&format!(
            "update pipeline.job_queue set lease_expires_at = now() + interval '{LEASE_SECS} seconds'
              where locked_by = $1 and locked_at is not null"
        ))
        .bind(&self.worker_id)
        .execute(&self.db)
        .await
        .map(|_| ())
    }

    /// The sole worker at start: every job another owner holds is from a launch that is gone.
    async fn release_others(&self) -> Result<u64, sqlx::Error> {
        sqlx::query(
            "update pipeline.job_queue set locked_by = null, locked_at = null, lease_expires_at = null,
                    attempts = greatest(attempts - 1, 0), interrupted = interrupted + 1,
                    last_error = 'Interrupted (the app closed or restarted)', updated_at = now()
              where locked_at is not null and locked_by is distinct from $1",
        )
        .bind(&self.worker_id)
        .execute(&self.db)
        .await
        .map(|r| r.rows_affected())
    }

    /// How long until the earliest waiting job is due (None: nothing waiting).
    async fn next_due(&self, names: &[String]) -> Option<Duration> {
        let secs: Option<f64> = sqlx::query_scalar(
            "select extract(epoch from min(run_at) - now())::float8 from pipeline.job_queue
              where task = any($1) and locked_at is null and attempts < max_attempts",
        )
        .bind(names)
        .fetch_one(&self.db)
        .await
        .ok()
        .flatten();
        secs.map(|s| Duration::from_secs_f64(s.max(0.0) + 0.01))
    }

    async fn claim(&self, names: &[String], n: usize) -> Result<Vec<Job>, sqlx::Error> {
        let rows = sqlx::query(&format!(
            "update pipeline.job_queue j set locked_by = $1, locked_at = now(), attempts = j.attempts + 1, updated_at = now(),
                    fence = j.fence + 1, lease_expires_at = now() + interval '{LEASE_SECS} seconds'
               from (select id from pipeline.job_queue
                      where task = any($2) and run_at <= now() and attempts < max_attempts
                        and (locked_at is null or lease_expires_at < now()
                             or (lease_expires_at is null and locked_at < now() - interval '{STALE}'))
                      order by priority, run_at, id
                      limit $3 for update skip locked) due
              where j.id = due.id
             returning j.id, j.task, j.payload, j.attempts, j.max_attempts, j.fence"
        ))
        .bind(&self.worker_id)
        .bind(names)
        .bind(i64::try_from(n).unwrap_or(i64::MAX))
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .iter()
            .map(|r| Job {
                id: r.get("id"),
                task: r.get("task"),
                payload: r.get("payload"),
                attempts: r.get("attempts"),
                max_attempts: r.get("max_attempts"),
                fence: r.get("fence"),
            })
            .collect())
    }
}

/// Expired leases (a worker that crashed, quit without handing back, or slept): handed back with the try not counted,
/// or, after [`MAX_INTERRUPTED`] interruptions, stopped for good with that said. Returns how many were handed back.
pub async fn sweep(db: &PgPool) -> Result<u64, sqlx::Error> {
    let dead = format!(
        "locked_at is not null and (lease_expires_at < now() or (lease_expires_at is null and locked_at < now() - interval '{STALE}'))"
    );
    sqlx::query(&format!(
        "update pipeline.job_queue set locked_by = null, locked_at = null, lease_expires_at = null, attempts = max_attempts,
                last_error = 'Interrupted {MAX_INTERRUPTED} times; not tried again', updated_at = now()
          where {dead} and interrupted + 1 >= {MAX_INTERRUPTED}"
    ))
    .execute(db)
    .await?;
    let r = sqlx::query(&format!(
        "update pipeline.job_queue set locked_by = null, locked_at = null, lease_expires_at = null,
                attempts = greatest(attempts - 1, 0), interrupted = interrupted + 1,
                last_error = 'Interrupted (the app closed, restarted or slept)', updated_at = now()
          where {dead}"
    ))
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

/// Done: delete. Failed: next try after e^attempts seconds (capped at a day), or kept with its error for good. Only
/// while `worker` still holds the lease with `fence`: false when it was lost (nothing written).
async fn finish(
    db: &PgPool,
    id: i64,
    worker: &str,
    fence: i64,
    out: Result<(), String>,
) -> Result<bool, sqlx::Error> {
    let r = match out {
        Ok(()) => {
            sqlx::query(
                "delete from pipeline.job_queue where id = $1 and locked_by = $2 and fence = $3",
            )
            .bind(id)
            .bind(worker)
            .bind(fence)
            .execute(db)
            .await?
        }
        Err(e) => {
            sqlx::query(
                "update pipeline.job_queue set locked_by = null, locked_at = null, lease_expires_at = null, last_error = $4,
                        updated_at = now(), run_at = now() + least(exp(least(attempts, 12)), 86400) * interval '1 second'
                  where id = $1 and locked_by = $2 and fence = $3",
            )
            .bind(id)
            .bind(worker)
            .bind(fence)
            .bind(e)
            .execute(db)
            .await?
        }
    };
    Ok(r.rows_affected() > 0)
}
