//! The chat-first app's jobs (its `pipeline/b/jobs.ts`): a row in `pipeline.jobs` plus a `b_run` run on the queue,
//! added in one transaction, so it's never lost and never runs twice. The same work (kind and input, see
//! `NOT_THE_WORK`) once per company at a time unless `many` (each chat answer); other work of a kind queues on its own. A job whose lease ran out (its app closed or slept) never blocks a new one. A send that
//! carries the screen's key (`input.clientKey`) is queued once, however often it arrives; a chat runs one answer at a
//! time (`input.chatId`, a partial unique index).
use super::{Error, R};
use serde_json::Value;
use sqlx::PgPool;

/// Every kind the app's worker knows (its `pipeline/b/kinds.ts`). Asking for another is refused.
pub const KINDS: &[&str] = &[
    "abm.airCover",
    "abm.launchAirCover",
    "abm.draftRepEmail",
    "chief.brief",
    "chief.chatAnswer",
    "chief.ask",
    "chief.weekly",
    "ads.brandCheck",
    "creatives.make",
    "goal.plan",
    "goal.approvePlan",
    "goal.review",
    "goal.moveBudget",
    "goal.boost",
    "goal.addDrafts",
    "goal.findLaunches",
    "goal.readBoosters",
    "goal.rateBatch",
    "goal.sendEmails",
    "goal.pick",
    "search.readCompetitors",
    "linkedin.publishDue",
    "newsletter.send",
    "pr.checkCoverage",
    "outbound.enrich",
    "outbound.send",
    "outbound.pollReplies",
    "abm.findBuyingGroup",
    "outbound.find",
    "linkedin.planWeek",
    "linkedin.writePost",
    "pr.findIdeas",
    "pr.findJournalists",
    "pr.findPodcasts",
    "newsletter.plan",
    "pages.check",
    "site.readRest",
    "playbook.test",
    "playbook.run",
    "search.rankCheck",
    "search.aiAnswers",
    "search.keywordResearch",
    "search.gscSync",
    "search.brief",
    "search.draft",
    "search.publish",
    "slack.reply",
    "slack.decide",
    "slack.need",
    "slack.needDone",
    "slack.workDecide",
    "chief.teamReview",
    "triggers.match",
    "trigger.ask",
    // The Chief runs a goal: start the next step, a scheduled run of the plan, a scheduled hand-off.
    "plan.advance",
    "plan.round",
    "plan.task",
];

/// Work that sends, posts, publishes or spends outside the app: never run twice, never tried again by itself.
pub const SENDS: &[&str] = &[
    "outbound.send",
    "newsletter.send",
    "linkedin.publishDue",
    "search.publish",
    "goal.sendEmails",
    "goal.moveBudget",
    "goal.boost",
    "abm.launchAirCover",
    "slack.reply",
    "slack.need",
    "slack.decide",
    "slack.workDecide",
];

/// Kinds that are the app talking or keeping itself, not agent work: chat answers, the briefs and reviews, trigger
/// matching. The job log the chat reads, the morning brief's "N tasks finished" and "what the agents did lately" all
/// leave these out, so they always agree.
pub const NOT_WORK: &[&str] = &[
    "chief.ask",
    "plan.advance",
    "plan.round",
    "plan.task",
    "chief.chatAnswer",
    "chief.brief",
    "chief.weekly",
    "chief.teamReview",
    "triggers.match",
    "trigger.ask",
];

/// SQL: `col` (a job's kind) is agent work (see NOT_WORK).
pub fn is_work(col: &str) -> String {
    let list = NOT_WORK
        .iter()
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{col} not in ({list})")
}

#[derive(Debug, Clone, Default)]
pub struct Opts<'a> {
    /// asked | schedule | event (default asked).
    pub why: Option<&'a str>,
    pub schedule_id: Option<&'a str>,
    pub user_id: Option<&'a str>,
    pub many: bool,
}

/// A chat already answering.
pub const BUSY_CHAT: &str = "Still answering your last message: wait for it, or press Stop.";
/// A run that stopped because its app closed, restarted or slept.
pub const INTERRUPTED: &str =
    "Interrupted: the app closed or the computer slept before it finished.";
/// SQL: a job that is queued, or running with a live lease (or, from before leases, started under 45 minutes ago).
pub const LIVE: &str = "(state = 'queued' or (state = 'running' and (lease_expires_at > now() or (lease_expires_at is null and started_at > now() - interval '45 minutes'))))";

/// Queue a job: `(id, existing)`; a second ask while one of its kind is queued or running gets that one.
pub async fn enqueue(
    db: &PgPool,
    company: &str,
    kind: &str,
    input: &Value,
    o: Opts<'_>,
) -> R<(String, bool)> {
    if !KINDS.contains(&kind) {
        return Err(Error::Bad(format!("No job called {kind}")));
    }
    let mut tx = db.begin().await?;
    let r = enqueue_in(&mut tx, company, kind, input, o).await?;
    tx.commit().await?;
    Ok(r)
}

tokio::task_local! {
    /// The chat answer whose Approve card was said yes to, while the approved action runs (`for_approved`), and
    /// whether its job was queued yet.
    static APPROVED_ASK: (String, std::sync::atomic::AtomicBool, Option<f64>);
}

/// Run `f` (an approved action) so that the job it queues carries the answer it came from (`input.askJob`) in its own
/// insert: a plan step waiting on that answer hears the job's end however fast it is, and a crash
/// can't leave the job without its link. Only the first new job (the action's own, as the old after-the-fact link
/// had it), so helper jobs don't post into the chat or settle the step.
///
/// `est`: the price the yes approved, kept on that job as `input.estUsd` (unless the action set
/// its own): the plan's monthly limit holds it while the job waits or runs uncharged, and the job checks it again
/// against the limit when it starts.
pub async fn for_approved<F: std::future::Future>(ask: &str, est: Option<f64>, f: F) -> F::Output {
    // What the action itself charges is kept with the answer said yes to.
    APPROVED_ASK
        .scope(
            (
                ask.to_owned(),
                std::sync::atomic::AtomicBool::new(false),
                est,
            ),
            gtm_engine::ledger::for_job(ask, f),
        )
        .await
}

/// Input keys that say who asked, from where, or what it may cost: not what the work is. Two jobs of a kind whose
/// inputs differ only in these are the same work.
pub const NOT_THE_WORK: &[&str] = &[
    "askJob",
    "tellAsk",
    "clientKey",
    "userId",
    "estUsd",
    "attempt",
    "startedBy",
    "payFrom",
    "fromSuggestion",
    "after",
    "maxUsd",
    "retryOf",
];

/// Kinds that are never a child in the work graph: a plan's own moves (start the next step, a scheduled run) start
/// steps, they aren't work of the job that queued them.
pub const NOT_LINKED: &[&str] = &["plan.advance", "plan.round"];

/// The job that is queueing work now, and how: an approved yes being carried out
/// (`approved`, its answer), else a chat tool call (`started`, its answer), else a running job handing work on
/// (`handed`: a brief's draft, a scheduled hand-off's answer). The innermost wins.
fn parent_now() -> Option<(String, &'static str)> {
    APPROVED_ASK
        .try_with(|(ask, _, _)| ask.clone())
        .ok()
        .map(|a| (a, "approved"))
        .or_else(|| super::runs::guard().map(|g| (g.job, "started")))
        .or_else(|| super::runs::current().map(|r| (r.id, "handed")))
        .filter(|(p, _)| uuid::Uuid::parse_str(p).is_ok())
}

/// The new or shared job `child` gets the job queueing it as one more parent in the work graph (a shared job keeps
/// every parent), and takes its plan step when it has none. A step's own answer (it carries its attempt) and a plan's
/// own moves are roots, never children.
async fn link_in(
    c: &mut sqlx::PgConnection,
    kind: &str,
    input: &Value,
    child: &str,
) -> Result<(), sqlx::Error> {
    if NOT_LINKED.contains(&kind) || input["attempt"].is_string() {
        return Ok(());
    }
    let Some((parent, how)) = parent_now() else {
        return Ok(());
    };
    sqlx::query("select job_link($1::uuid, $2::uuid, $3)")
        .bind(&parent)
        .bind(child)
        .bind(how)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// A job tried again (`input.retryOf`: the one that stopped) is the same plan's work: it takes that job's plan step and
/// every parent it has in the work graph, in its own insert's transaction, so it counts toward the plan's limit and
/// stops at it. Not already linked by its input: work a chat tool started or a job handed on.
async fn retried_in(
    c: &mut sqlx::PgConnection,
    company: &str,
    input: &Value,
    new: &str,
) -> Result<(), sqlx::Error> {
    let Some(old) = input["retryOf"]
        .as_str()
        .filter(|o| uuid::Uuid::parse_str(o).is_ok())
    else {
        return Ok(());
    };
    sqlx::query(
        "insert into job_links (parent_job, child_job, kind)
         select l.parent_job, $2::uuid, l.kind from job_links l join jobs o on o.id = l.child_job
          where l.child_job = $1::uuid and o.company_id = $3::uuid on conflict do nothing",
    )
    .bind(old)
    .bind(new)
    .bind(company)
    .execute(&mut *c)
    .await?;
    sqlx::query(
        "update jobs j set plan_id = o.plan_id, plan_round = o.plan_round, plan_step = o.plan_step, plan_attempt = o.plan_attempt
           from jobs o where j.id = $2::uuid and o.id = $1::uuid and o.company_id = $3::uuid and j.plan_id is null and o.plan_id is not null",
    )
    .bind(old)
    .bind(new)
    .bind(company)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// `enqueue` inside the caller's transaction (the schedules tick queues its due runs in the one it locked them in).
pub async fn enqueue_in(
    c: &mut sqlx::PgConnection,
    company: &str,
    kind: &str,
    input: &Value,
    o: Opts<'_>,
) -> R<(String, bool)> {
    if !KINDS.contains(&kind) {
        return Err(Error::Bad(format!("No job called {kind}")));
    }
    // Started by a chat tool: only while that run still holds its job (checked in this transaction).
    super::runs::owned_in(&mut *c).await?;
    // The same send again (a double click, a second window, a retry after a lost reply): the job it queued.
    let client_key = input["clientKey"]
        .as_str()
        .filter(|k| !k.is_empty())
        .map(|k| k.chars().take(120).collect::<String>());
    if let Some(k) = &client_key {
        let same: Option<String> = sqlx::query_scalar(
            "select id::text from jobs where company_id = $1::uuid and client_key = $2",
        )
        .bind(company)
        .bind(k)
        .fetch_optional(&mut *c)
        .await?;
        if let Some(id) = same {
            link_in(&mut *c, kind, input, &id).await?;
            return Ok((id, true));
        }
    }
    if !o.many {
        // The same work already queued or running (a double click, two windows): that job. Only the same work: a job
        // of this kind for other inputs (research on another topic, another page's brief) is queued on its own, never
        // answered with the other one. A running one counts only while its lease is alive (or,
        // from before leases, for the longest a run may take).
        let open: Option<String> = sqlx::query_scalar(&format!(
            "select id::text from jobs where company_id = $1::uuid and kind = $2 and {LIVE}
               and (coalesce(input, '{{}}'::jsonb) - $4::text[]) = (coalesce($3::jsonb, '{{}}'::jsonb) - $4::text[])
             order by created_at limit 1"
        ))
        .bind(company)
        .bind(kind)
        .bind(if input.is_null() {
            "{}".to_owned()
        } else {
            crate::wh::store::stringify(input)
        })
        .bind(NOT_THE_WORK.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>())
        .fetch_optional(&mut *c)
        .await?;
        if let Some(id) = open {
            // Shared: it gains this parent too, so whoever waits on this work waits on that job.
            link_in(&mut *c, kind, input, &id).await?;
            return Ok((id, true));
        }
    }
    let mut input = if input.is_null() {
        serde_json::json!({})
    } else {
        input.clone()
    };
    let approved = APPROVED_ASK
        .try_with(|(ask, used, est)| {
            (!used.load(std::sync::atomic::Ordering::SeqCst)).then(|| (ask.clone(), *est))
        })
        .ok()
        .flatten();
    if let (Some((ask, est)), Some(m)) = (&approved, input.as_object_mut()) {
        m.entry("askJob").or_insert(Value::String(ask.clone()));
        if let Some(u) = est.filter(|u| *u > 0.0) {
            m.entry("estUsd").or_insert(serde_json::json!(u));
            // The most it may charge: the price the yes approved, enforced before each paid call.
            m.entry("maxUsd").or_insert(serde_json::json!(u));
        }
    }
    let chat_id = (kind == "chief.ask")
        .then(|| input["chatId"].as_str().filter(|c| !c.is_empty()))
        .flatten()
        .map(str::to_owned);
    if let Some(chat) = &chat_id {
        // An answer in this chat whose app went away doesn't hold the chat.
        sqlx::query(&format!(
            "update jobs set state = 'failed', done_at = now(), error = $3,
                    progress = progress || '{{\"interrupted\": true}}'::jsonb
              where company_id = $1::uuid and chat_id = $2 and kind = 'chief.ask' and state = 'running' and not {LIVE}"
        ))
        .bind(company)
        .bind(chat)
        .bind(INTERRUPTED)
        .execute(&mut *c)
        .await?;
    }
    let id: Option<String> = sqlx::query_scalar(
        "insert into jobs (company_id, kind, why, schedule_id, input, created_by, client_key, chat_id)
         values ($1::uuid, $2, $3, $4, $5::jsonb, $6::uuid, $7, $8)
         on conflict do nothing returning id::text",
    )
    .bind(company)
    .bind(kind)
    .bind(o.why.unwrap_or("asked"))
    .bind(o.schedule_id)
    .bind(crate::wh::store::stringify(&input))
    .bind(o.user_id.filter(|u| *u != "demo"))
    .bind(&client_key)
    .bind(&chat_id)
    .fetch_optional(&mut *c)
    .await?;
    let Some(id) = id else {
        // Lost a race with the same key, or the chat already has an answer running.
        if let Some(k) = &client_key {
            let same: Option<String> = sqlx::query_scalar(
                "select id::text from jobs where company_id = $1::uuid and client_key = $2",
            )
            .bind(company)
            .bind(k)
            .fetch_optional(&mut *c)
            .await?;
            if let Some(id) = same {
                link_in(&mut *c, kind, &input, &id).await?;
                return Ok((id, true));
            }
        }
        return Err(Error::Bad(BUSY_CHAT.into()));
    };
    link_in(&mut *c, kind, &input, &id).await?;
    retried_in(&mut *c, company, &input, &id).await?;
    if approved.is_some() {
        let _ = APPROVED_ASK
            .try_with(|(_, used, _)| used.store(true, std::sync::atomic::Ordering::SeqCst));
    }
    // Someone waiting on a chat answer goes ahead of background work (lower runs first).
    sqlx::query(
        "insert into pipeline.job_queue (task, payload, key, max_attempts, priority) values ('b_run', jsonb_build_object('id', $1::text), $1, 1, $2)",
    )
    .bind(&id)
    .bind(if kind == "chief.ask" { -10 } else { 0 })
    .execute(&mut *c)
    .await?;
    Ok((id, false))
}

/// Who pays for the charges made inside a run: kept where the spending guard reads it.
pub use gtm_engine::budgets::{Payer, payer, paying_from};

/// Jobs still queued whose kind this worker can now run but that have no queue entry (they waited for their runner,
/// or a queue entry was lost): give each one back to the queue. Returns how many.
pub async fn requeue_waiting(db: &PgPool, kinds: &[&str]) -> R<u64> {
    let r = sqlx::query(
        "insert into pipeline.job_queue (task, payload, key, max_attempts, priority)
         select 'b_run', jsonb_build_object('id', j.id::text), j.id::text, 1, case when j.kind = 'chief.ask' then -10 else 0 end
           from jobs j
          where j.state = 'queued' and j.kind = any($1)
            and not exists (select 1 from pipeline.job_queue q where q.key = j.id::text)
         on conflict do nothing",
    )
    .bind(kinds.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>())
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}
