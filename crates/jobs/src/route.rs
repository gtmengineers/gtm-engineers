//! The one enqueue for any task during the move: a task Rust owns goes to `pipeline.job_queue`, any other to
//! graphile-worker through its own `add_job` function, so Node's worker runs it. Owners: `pipeline.task_owner`
//! (from contracts/tasks.csv). A task that isn't listed is Rust's (new tasks are Rust-only).

use crate::NewJob;
use sqlx::PgPool;

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    Rust,
    Node,
    /// `once`: one is already waiting or running.
    Skipped,
}

/// Add `job` where its owner runs it. With `once`, nothing is added while a job with the same key is waiting or
/// running (the minute tick uses this so one area is never run twice at once).
pub async fn enqueue(db: &PgPool, job: NewJob, once: bool) -> Result<Added, sqlx::Error> {
    let owner: Option<String> =
        sqlx::query_scalar("select owner from pipeline.task_owner where task = $1")
            .bind(&job.task)
            .fetch_optional(db)
            .await?;
    let on_node = owner.as_deref() == Some("node");
    if once && let Some(key) = &job.key {
        let sql = if on_node {
            "select exists (select 1 from graphile_worker._private_jobs where key = $1)"
        } else {
            "select exists (select 1 from pipeline.job_queue where key = $1 and attempts < max_attempts)"
        };
        if sqlx::query_scalar::<_, bool>(sql)
            .bind(key)
            .fetch_one(db)
            .await?
        {
            return Ok(Added::Skipped);
        }
    }
    if !on_node {
        crate::add(db, job).await?;
        return Ok(Added::Rust);
    }
    sqlx::query(
        "select graphile_worker.add_job($1, $2::json, run_at => $3, max_attempts => $4, job_key => $5, priority => $6)",
    )
    .bind(&job.task)
    .bind(&job.payload)
    .bind(job.run_at)
    .bind(job.max_attempts)
    .bind(&job.key)
    .bind(job.priority)
    .execute(db)
    .await?;
    Ok(Added::Node)
}

/// `enqueue` (without `once`) in the caller's transaction, so the queue entry commits with the work it runs
///.
pub async fn enqueue_in(tx: &mut sqlx::PgConnection, job: NewJob) -> Result<Added, sqlx::Error> {
    let owner: Option<String> =
        sqlx::query_scalar("select owner from pipeline.task_owner where task = $1")
            .bind(&job.task)
            .fetch_optional(&mut *tx)
            .await?;
    if owner.as_deref() != Some("node") {
        crate::add_many_in(tx, vec![job]).await?;
        return Ok(Added::Rust);
    }
    sqlx::query(
        "select graphile_worker.add_job($1, $2::json, run_at => $3, max_attempts => $4, job_key => $5, priority => $6)",
    )
    .bind(&job.task)
    .bind(&job.payload)
    .bind(job.run_at)
    .bind(job.max_attempts)
    .bind(&job.key)
    .bind(job.priority)
    .execute(&mut *tx)
    .await?;
    Ok(Added::Node)
}

/// Many jobs, each where its owner runs it (one owner lookup for all; Rust's in one round trip). Every enqueue from
/// app code goes through here or `enqueue`: adding to `pipeline.job_queue` directly would strand a task Node still owns
///.
pub async fn enqueue_many(db: &PgPool, jobs: Vec<NewJob>) -> Result<(), sqlx::Error> {
    if jobs.is_empty() {
        return Ok(());
    }
    let mut tasks: Vec<String> = jobs.iter().map(|j| j.task.clone()).collect();
    tasks.sort();
    tasks.dedup();
    let node: Vec<String> = sqlx::query_scalar(
        "select task from pipeline.task_owner where task = any($1) and owner = 'node'",
    )
    .bind(&tasks)
    .fetch_all(db)
    .await?;
    let (to_node, to_rust): (Vec<NewJob>, Vec<NewJob>) =
        jobs.into_iter().partition(|j| node.contains(&j.task));
    crate::add_many(db, to_rust).await?;
    for job in to_node {
        sqlx::query(
            "select graphile_worker.add_job($1, $2::json, run_at => $3, max_attempts => $4, job_key => $5, priority => $6)",
        )
        .bind(&job.task)
        .bind(&job.payload)
        .bind(job.run_at)
        .bind(job.max_attempts)
        .bind(&job.key)
        .bind(job.priority)
        .execute(db)
        .await?;
    }
    Ok(())
}
