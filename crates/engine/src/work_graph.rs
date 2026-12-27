//! The work graph (migration 0105): every job keeps the plan step it works for
//! (`jobs.plan_id`, `plan_round`, `plan_step`, `plan_attempt`) and who started it (`job_links`, any number of parents per
//! child). Completion, approvals and spend walk this one graph; nothing else infers it from input fields.
//!
//! Spending is enforced here per paid call ([`allow_in`]): before a charge is made, the job's own maximum (the most its
//! card allowed, `input.maxUsd`) and every owning plan's monthly allowance are checked on the locked plan rows, in the
//! transaction that makes the charge. This is the one place that decides whether money may be spent for a plan.
use crate::{Result, bad, budgets::MONTH_START_SQL};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

/// A plan step a job works for: (plan, round, step, attempt).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Owner {
    pub plan: String,
    pub round: i32,
    pub step: i32,
    pub attempt: i32,
}

/// The plan steps `job` works for: its own, and those of every job above it in the graph (a shared job has more than
/// one). Sorted, so plan rows are always locked in the same order.
pub async fn owners_in(
    c: &mut PgConnection,
    job: &str,
) -> std::result::Result<Vec<Owner>, sqlx::Error> {
    let rows: Vec<(String, i32, i32, i32)> = sqlx::query_as(
        "with recursive up (id) as (
           select id from jobs where id::text = $1
           union select l.parent_job from job_links l join up on l.child_job = up.id)
         select distinct plan_id::text, coalesce(plan_round, 1), coalesce(plan_step, 0), coalesce(plan_attempt, 0)
           from jobs where id in (select id from up) and plan_id is not null order by 1, 2, 3, 4",
    )
    .bind(job)
    .fetch_all(&mut *c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(plan, round, step, attempt)| Owner {
            plan,
            round,
            step,
            attempt,
        })
        .collect())
}

/// SQL: the ids of every job of plan `$2` in company `$1`: the jobs it owns and every job below them in the graph.
pub const PLAN_WORK: &str = "with recursive work (id) as (
    select id from jobs where company_id = $1::uuid and plan_id = $2::uuid
    union select l.child_job from job_links l join work w on l.parent_job = w.id)";

/// SQL: what a job may spend at most: the maximum its card allowed (`maxUsd`, else its held price `estUsd`). Own-key
/// pictures and videos made before the spending guard (no own-key ledger row) hold nothing here (their listed price
/// counts below); each own-key request holds its listed price in the ledger like any other.
const CAP: &str =
    "case when j.kind = 'creatives.make' and coalesce(j.input->>'pay', '') in ('fal', 'higgsfield')
          and not exists (select 1 from ledger o where o.job_id = j.id and o.own_key) then 0
     else coalesce((j.input->>'maxUsd')::float8, (j.input->>'estUsd')::float8, 0) end";

/// Money a plan's work spent this month, by WHEN it was charged. Every job of the
/// plan ([`PLAN_WORK`]) counts the larger of: its ledger charges (its own `job_id`, and its ad job's by ref) settled this
/// month (New York's, as the budgets'; by `settled_at`) plus every hold still open, whatever month it was made in; its own `cost_usd` when it ended
/// this month or is still going (less what was charged before this month); and, while it is queued or running, the
/// rest of the most its card allowed (holds stay until the job finishes). Own-key pictures and videos
/// count their listed price in the month they ended. A yes still being carried out (its `side_effects` row queued or
/// started, no job queued from it yet) counts its card's price. The person's own metered AI (`writing.ai`) is added on
/// top: no card's maximum includes it. `credit_usd`: one credit in dollars.
pub async fn spent_this_month_in(
    c: &mut PgConnection,
    co: &str,
    plan: &str,
    credit_usd: f64,
) -> std::result::Result<f64, sqlx::Error> {
    sqlx::query_scalar(&format!(
        "{PLAN_WORK},
         w as (
           select j.id, j.kind, j.state, j.input, coalesce(j.progress, '{{}}'::jsonb) as progress, coalesce(j.cost_usd, 0)::float8 as cost,
                  coalesce(j.done_at, now()) >= {MONTH_START_SQL} as this_month,
                  j.state in ('queued', 'running') as live, ({CAP}) as cap
             from jobs j where j.id in (select id from work)),
         costed as (
           select w.*,
                  coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end)
                              from ledger l where l.company_id = $1::uuid
                               and (l.status = 'reserved' or l.status = 'settled' and coalesce(l.settled_at, l.at) >= {MONTH_START_SQL})
                               and l.action_key <> 'writing.ai' and (l.job_id = w.id or (w.progress->>'adJob' is not null and l.ref like 'ad:' || (w.progress->>'adJob') || ':%'))), 0)::float8 as charged,
                  coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end)
                              from ledger l where l.company_id = $1::uuid and l.status = 'settled' and coalesce(l.settled_at, l.at) < {MONTH_START_SQL}
                               and l.action_key <> 'writing.ai' and (l.job_id = w.id or (w.progress->>'adJob' is not null and l.ref like 'ad:' || (w.progress->>'adJob') || ':%'))), 0)::float8 as before
             from w),
         held as (
           select coalesce(sum((e.action->>'estUsd')::float8), 0)::float8 as usd from side_effects e
            where e.company_id = $1::uuid and e.key like 'approval:%' and e.state in ('queued', 'started')
              and e.job_id in (select id from work) and jsonb_typeof(e.action->'estUsd') = 'number'
              and not exists (select 1 from job_links k where k.parent_job = e.job_id and k.kind = 'approved'))
         select (select usd from held)
              + (select coalesce(sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end), 0)::float8 from ledger l
                  where l.company_id = $1::uuid and l.action_key = 'writing.ai' and l.job_id in (select id from work)
                    and (l.status = 'reserved' or l.status = 'settled' and coalesce(l.settled_at, l.at) >= {MONTH_START_SQL}))
              + coalesce(sum(
                  greatest(charged, case when this_month then cost - before else 0 end, case when live then cap - before else 0 end)
                + case when kind = 'creatives.make' and coalesce(input->>'pay', '') in ('fal', 'higgsfield')
                            and not exists (select 1 from ledger o where o.job_id = costed.id and o.own_key)
                            and not (state = 'failed' and not (progress ? 'adJob')) and this_month
                         then coalesce((input->>'estUsd')::float8, 0)
                       else 0 end), 0)::float8 from costed"
    ))
    .bind(co)
    .bind(plan)
    .bind(credit_usd)
    .fetch_one(&mut *c)
    .await
}

/// "$0.04", "$1.20", "$0.005".
fn money(x: f64) -> String {
    if x > 0.0 && x < 0.01 {
        format!("${x:.3}")
    } else {
        format!("${x:.2}")
    }
}

/// May `cost_usd` more be charged for `job` now? Called in the transaction that makes the charge, before the paid call
/// (`ledger::reserve`, the data engine's managed calls). Refused (Err, in words) when:
/// - the job would pass the most its card allowed (`input.maxUsd`, else `estUsd`): an approved batch never grows;
/// - any plan the job works for (its own step and every job above it) isn't running, or this charge would take the
///   plan past its monthly limit, counting every hold of its other work. The plan rows are locked `for update`, so two
///   charges for one plan are decided one after the other.
///
/// A charge outside any job (no `job`), or for a job no plan owns and no card capped, is allowed.
pub async fn allow_in(
    c: &mut PgConnection,
    company: Uuid,
    job: Option<Uuid>,
    cost_usd: f64,
    credit_usd: f64,
) -> Result<()> {
    allow_as(c, company, job, cost_usd, credit_usd, false).await
}

/// [`allow_in`]; `writing`: a call on the person's own metered AI (`gtm_providers::spend::WRITING`). It counts against
/// its plans (their state and monthly limit), not against the job's card, whose price never included it.
pub async fn allow_as(
    c: &mut PgConnection,
    company: Uuid,
    job: Option<Uuid>,
    cost_usd: f64,
    credit_usd: f64,
    writing: bool,
) -> Result<()> {
    let Some(job) = job else { return Ok(()) };
    if cost_usd <= 0.0 {
        return Ok(());
    }
    let job_s = job.to_string();
    let owners = owners_in(c, &job_s).await?;
    // What the job has charged: in all (for its maximum), this month and before (for the plan's month).
    let row = sqlx::query(&format!(
        "select ({CAP})::float8 as cap,
                coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end) from ledger l
                           where l.company_id = $2 and l.status in ('reserved', 'settled')
                             and l.action_key <> 'writing.ai' and (l.job_id = j.id or (j.progress->>'adJob' is not null and l.ref like 'ad:' || (j.progress->>'adJob') || ':%'))), 0)::float8 as total,
                coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end) from ledger l
                           where l.company_id = $2 and l.status = 'settled' and coalesce(l.settled_at, l.at) < {MONTH_START_SQL}
                             and l.action_key <> 'writing.ai' and (l.job_id = j.id or (j.progress->>'adJob' is not null and l.ref like 'ad:' || (j.progress->>'adJob') || ':%'))), 0)::float8 as before
           from jobs j where j.id = $1"
    ))
    .bind(job)
    .bind(company)
    .bind(credit_usd)
    .fetch_optional(&mut *c)
    .await?;
    let Some(row) = row else { return Ok(()) };
    let cap: f64 = row.try_get("cap")?;
    let total: f64 = row.try_get("total")?;
    let before: f64 = row.try_get("before")?;
    if !writing && cap > 0.0 && total + cost_usd > cap + 1e-9 {
        return Err(bad(format!(
            "This would pass the most its card allowed ({}; {} charged so far), so it stopped. Ask again for a new price.",
            money(cap),
            money(total)
        )));
    }
    let mut plans: Vec<&str> = owners.iter().map(|o| o.plan.as_str()).collect();
    plans.dedup();
    for plan in plans {
        let (title, limit) = running_in(c, plan).await?;
        let spent = spent_this_month_in(c, &company.to_string(), plan, credit_usd).await?;
        // This job's share of `spent` now, and with the charge: the larger of what it charged this month and the
        // rest of its maximum (held while it runs).
        let this_month = (total - before).max(0.0);
        let held = (cap - before).max(0.0);
        let extra = if writing {
            cost_usd
        } else {
            ((this_month + cost_usd).max(held) - this_month.max(held)).max(0.0)
        };
        if spent + extra > limit + 1e-9 {
            return Err(bad(format!(
                "“{title}” has {} of its {} monthly limit left, so this charge ({}) didn't run. {RAISE}",
                money((limit - spent).max(0.0)),
                money(limit),
                money(cost_usd)
            )));
        }
    }
    Ok(())
}

/// Said when a plan's monthly limit stops a charge (see [`is_limit`]).
const RAISE: &str = "Raise the limit to carry on.";
/// These words are a plan's monthly limit saying no: a higher limit lets it carry on.
pub fn is_limit(msg: &str) -> bool {
    msg.contains("monthly limit") && msg.contains(RAISE)
}
/// These words are a plan that isn't running saying no: nothing that settles meanwhile changes it.
pub fn is_stopped(msg: &str) -> bool {
    msg.contains("so nothing more is spent for it") && !is_limit(msg)
}

/// May `job` go on buying under a hold it already has? What it held was let through and is counted already, so nothing
/// is added: refused only when an owning plan was stopped since, or its month is past the limit as it is now (lowered
/// meanwhile). Asked before every request that uses its operation's hold.
pub async fn still_in(
    c: &mut PgConnection,
    company: Uuid,
    job: Option<Uuid>,
    credit_usd: f64,
) -> Result<()> {
    let Some(job) = job else { return Ok(()) };
    let owners = owners_in(c, &job.to_string()).await?;
    let mut plans: Vec<&str> = owners.iter().map(|o| o.plan.as_str()).collect();
    plans.dedup();
    for plan in plans {
        let (title, limit) = running_in(c, plan).await?;
        let spent = spent_this_month_in(c, &company.to_string(), plan, credit_usd).await?;
        if spent > limit + 1e-9 {
            return Err(bad(format!(
                "“{title}” is past its {} monthly limit ({} spent or held), so nothing more is spent for it. {RAISE}",
                money(limit),
                money(spent)
            )));
        }
    }
    Ok(())
}

/// The plan's title and monthly limit, its row locked. Refused when it is gone or isn't running.
async fn running_in(c: &mut PgConnection, plan: &str) -> Result<(String, f64)> {
    let p = sqlx::query(
        "select title, state, limit_usd::float8 as limit_usd from goal_plans where id::text = $1 for update",
    )
    .bind(plan)
    .fetch_optional(&mut *c)
    .await?;
    let Some(p) = p else {
        return Err(bad("Its plan is gone, so nothing more is spent for it"));
    };
    let (title, state): (String, String) = (p.try_get("title")?, p.try_get("state")?);
    if state != "running" {
        return Err(bad(format!(
            "“{title}” is {state}, so nothing more is spent for it"
        )));
    }
    Ok((title, p.try_get("limit_usd")?))
}

/// How much more may be charged for `job` now, at most: the rest of its card's maximum and of every owning plan's
/// monthly limit (the smallest), counted as [`allow_in`] counts them. None: no limit (no job, or no plan and no cap).
/// Zero when a plan isn't running. The spending guard gives a paid request no larger ceiling than this.
pub async fn headroom_in(
    c: &mut PgConnection,
    company: Uuid,
    job: Option<Uuid>,
    credit_usd: f64,
) -> Result<Option<f64>> {
    let Some(job) = job else { return Ok(None) };
    let job_s = job.to_string();
    let owners = owners_in(c, &job_s).await?;
    let row = sqlx::query(&format!(
        "select ({CAP})::float8 as cap,
                coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end) from ledger l
                           where l.company_id = $2 and l.status in ('reserved', 'settled')
                             and l.action_key <> 'writing.ai' and (l.job_id = j.id or (j.progress->>'adJob' is not null and l.ref like 'ad:' || (j.progress->>'adJob') || ':%'))), 0)::float8 as total,
                coalesce((select sum(case when l.usd_cost > 0 then l.usd_cost else l.credits * $3 end) from ledger l
                           where l.company_id = $2 and l.status = 'settled' and coalesce(l.settled_at, l.at) < {MONTH_START_SQL}
                             and l.action_key <> 'writing.ai' and (l.job_id = j.id or (j.progress->>'adJob' is not null and l.ref like 'ad:' || (j.progress->>'adJob') || ':%'))), 0)::float8 as before
           from jobs j where j.id = $1"
    ))
    .bind(job)
    .bind(company)
    .bind(credit_usd)
    .fetch_optional(&mut *c)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let cap: f64 = row.try_get("cap")?;
    let total: f64 = row.try_get("total")?;
    let before: f64 = row.try_get("before")?;
    let mut room: Option<f64> = (cap > 0.).then(|| (cap - total).max(0.));
    let mut plans: Vec<&str> = owners.iter().map(|o| o.plan.as_str()).collect();
    plans.dedup();
    for plan in plans {
        let p = sqlx::query(
            "select state, limit_usd::float8 as limit_usd from goal_plans where id::text = $1 for update",
        )
        .bind(plan)
        .fetch_optional(&mut *c)
        .await?;
        let Some(p) = p else { return Ok(Some(0.)) };
        let (state, limit): (String, f64) = (p.try_get("state")?, p.try_get("limit_usd")?);
        if state != "running" {
            return Ok(Some(0.));
        }
        let spent = spent_this_month_in(c, &company.to_string(), plan, credit_usd).await?;
        let this_month = (total - before).max(0.);
        let held = (cap - before).max(0.);
        // The largest charge x with spent + max(this_month + x, held) - max(this_month, held) <= limit.
        let r = ((limit - spent) + this_month.max(held) - this_month).max(0.);
        room = Some(room.map_or(r, |x| x.min(r)));
    }
    Ok(room)
}
