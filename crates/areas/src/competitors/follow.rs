//! The AI follow-ups of competitor research: Ask AI's read and the site-structure read with its
//! takeaways. They were detached tasks: a quit lost them, or left the read or a site's takeaways `writing` for good
//! (a later fill skipped the saved snapshot). Now each is a queue job, and the minute sweep queues again (or ends
//! visibly) whatever a restart left `writing`. Both read from the saved research: nothing is bought again.
use super::Comp;
use serde_json::{Value, json};
use sqlx::PgPool;

pub const TASK: &str = "competitor_followups";
/// Rows `writing` longer than this were left by an interrupted run.
const STALE_MINUTES: i32 = 20;

fn job(company: &str, user: &str, why: &str, part: &str) -> gtm_jobs::NewJob {
    gtm_jobs::NewJob::new(
        TASK,
        json!({ "companyId": company, "userId": user, "why": why, "part": part }),
    )
    .key(format!("followups:{part}:{company}"))
    .max_attempts(3)
}

/// Queue both follow-ups after new research.
pub async fn queue(db: &PgPool, company: &str, user: &str, why: &str) -> Result<(), sqlx::Error> {
    gtm_jobs::route::enqueue_many(
        db,
        vec![
            job(company, user, why, "ask"),
            job(company, user, why, "structure"),
        ],
    )
    .await
}

/// The job: `{companyId, userId, why, part: ask|structure}`.
pub async fn run(c: &Comp, p: &Value) -> Result<(), String> {
    let company = p["companyId"].as_str().unwrap_or("");
    if company.is_empty() {
        return Ok(());
    }
    let user = p["userId"]
        .as_str()
        .filter(|u| !u.is_empty())
        .unwrap_or("system");
    let why = p["why"]
        .as_str()
        .filter(|w| !w.is_empty())
        .unwrap_or("setup");
    if p["part"] == "ask" {
        return crate::search::ask::after_research(c, company, user)
            .await
            .map(|_| ())
            .map_err(|e| e.message());
    }
    super::structure::after_research(c, company, why, Some(user)).await?;
    super::structure::resume_takeaways(c, company, user, STALE_MINUTES).await?;
    Ok(())
}

/// What the queue holds for one follow-up: (runnable or running, used up its tries).
async fn queued(db: &PgPool, key: &str) -> Result<(bool, bool), sqlx::Error> {
    sqlx::query_as(
        "select coalesce(bool_or(attempts < max_attempts or locked_at is not null), false),
                coalesce(bool_or(attempts >= max_attempts and locked_at is null), false)
           from pipeline.job_queue where key = $1",
    )
    .bind(key)
    .fetch_one(db)
    .await
}

/// Reads and takeaways left `writing` by an interrupted run: queued again from the saved research, or, when their
/// job already used up its tries, ended as failed (with the usual "try again" wording) instead of writing for good.
pub async fn requeue_stale(db: &PgPool) -> Result<u64, sqlx::Error> {
    let mut n = 0;
    let asks: Vec<String> = sqlx::query_scalar(
        "select company_id from ask_reads where agent = 'search' and status = 'writing'
            and at < now() - make_interval(mins => $1) limit 100",
    )
    .bind(STALE_MINUTES)
    .fetch_all(db)
    .await?;
    for co in asks {
        let (live, used_up) = queued(db, &format!("followups:ask:{co}")).await?;
        if live {
            continue;
        }
        if used_up {
            sqlx::query(
                "update ask_reads set status = 'failed', error = 'That didn''t work this time. Try again in a few minutes.', at = now()
                  where company_id = $1 and agent = 'search' and status = 'writing'",
            )
            .bind(&co)
            .execute(db)
            .await?;
            sqlx::query(
                "update run_progress set status = 'failed', finished_at = now() where company_id = $1 and kind = 'read' and status = 'running'",
            )
            .bind(&co)
            .execute(db)
            .await?;
        } else {
            gtm_jobs::route::enqueue(db, job(&co, "system", "setup", "ask"), false).await?;
        }
        n += 1;
    }
    let takes: Vec<String> = sqlx::query_scalar(
        "select distinct company_id from competitor_structure where take_status = 'writing'
            and at < now() - make_interval(mins => $1) limit 100",
    )
    .bind(STALE_MINUTES)
    .fetch_all(db)
    .await?;
    for co in takes {
        let (live, used_up) = queued(db, &format!("followups:structure:{co}")).await?;
        if live {
            continue;
        }
        if used_up {
            sqlx::query(
                "update competitor_structure set take_status = 'failed' where company_id = $1 and take_status = 'writing'
                    and at < now() - make_interval(mins => $2)",
            )
            .bind(&co)
            .bind(STALE_MINUTES)
            .execute(db)
            .await?;
        } else {
            gtm_jobs::route::enqueue(db, job(&co, "system", "setup", "structure"), false).await?;
        }
        n += 1;
    }
    Ok(n)
}
