//! "Spend up to $X a month without asking", per plan (migration 0140). Spending only, per
//! plan, off by default.
//!
//! While a plan's switch is on, a paid card proposed inside the plan's work (the work graph says which plan owns the
//! answer) is approved automatically, as the person who switched it on, when its price fits both $X (what the plan spent
//! this month plus this price) and the plan's monthly allowance. The switch only decides whether a person is asked: the
//! allowance is the spending guard's own question (`gtm_engine::spend::may_spend` is `work_graph::allow_in` in a
//! transaction of its own; here `allow_in` is asked in the yes's transaction, so the answer and the hold are one step),
//! and every request the work makes is still held and checked by the guard.
//!
//! The decision is made on the locked plan rows (`chat_tools::decide_in`), so the switch turned off, or two cards at
//! once, are decided one after the other, each seeing what the one before holds. Past $X or the allowance the card
//! stays a normal Approve card with a line saying the limit is reached. The switch and $X are read again when the
//! approved action is carried out and when its work starts ([`still_on_in`], [`at_run`]).
//!
//! Only the kinds in [`AUTO`]; everything else asks, a new paid action too until it is put there on purpose. Anything
//! that sends, posts, publishes or changes something outside the app asks, paid or not (gifts, mail, ad spend).
use super::chat_tools::{self, PAID_ACTIONS, price_of};
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::goal_plans as gp;
use serde_json::{Value, json};
use sqlx::Row;

pub const NAMES: &[&str] = &["chief.planAutoSpend"];

/// The paid actions the switch covers: paid data, research, pictures and videos, whose result stays in the app.
pub const AUTO: &[&str] = &[
    "outbound.findLeads",
    "search.run",
    "search.write",
    "pr.findJournalists",
    "pr.findIdeas",
    "creatives.make",
];

/// Paid actions that never run without a yes, even with the switch on: running a schedule now (it may send, post or
/// publish) and the brand-bidding check (it also starts a weekly paid check outside the plan).
pub const NEVER_AUTO: &[&str] = &["frame.runSchedule", "chief.brandCheck"];

/// May this card's action be approved automatically at all (before any price or plan is looked at)? Only a paid action
/// (paid data, pictures, videos, research) that doesn't send, post, publish or change anything outside the app.
pub fn kind_may_auto(pending: &Value) -> bool {
    let name = pending["name"].as_str().unwrap_or("");
    AUTO.contains(&name)
        && PAID_ACTIONS.contains(&name)
        && !NEVER_AUTO.contains(&name)
        && !super::runs::SENDS.contains(&name)
}

/// "$5", "$5.50", "$0.005": a plan's $X in a line.
pub fn dollars(x: f64) -> String {
    gp::dollars(x)
}

const LIMIT_REACHED: &str =
    "The plan's monthly limit is reached, so this one needs your yes. Raise the limit to run it.";

/// What the switch says about one card.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// Not something the switch covers (sends, free, no plan): a normal card, no extra line.
    Never,
    /// The plan's switch is off: a normal card.
    Off,
    /// The switch is on but this would pass $X or the plan's allowance: a normal card with this line.
    Full(String),
    /// Approve it automatically, within this $X.
    Yes(f64),
}

/// The switch's verdict on `ask`'s card, in the yes's own transaction: every plan that owns the answer (work graph) is
/// locked for update and must have its switch on; the price must fit each plan's $X (spent this month plus this price)
/// and `work_graph::allow_in` (the plan's monthly allowance, every hold counted); then the monthly budget that would pay
/// for it as `user` must have room.
pub async fn verdict_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    ask: &str,
    user: &str,
    pending: &Value,
) -> Result<Verdict, sqlx::Error> {
    if !kind_may_auto(pending) {
        return Ok(Verdict::Never);
    }
    let Some(est) = price_of(pending).filter(|u| *u > 0.0) else {
        return Ok(Verdict::Never);
    };
    let (Ok(company), Ok(job)) = (uuid::Uuid::parse_str(co), uuid::Uuid::parse_str(ask)) else {
        return Ok(Verdict::Never);
    };
    let owners = gtm_engine::work_graph::owners_in(c, ask).await?;
    let mut plans: Vec<String> = owners.into_iter().map(|o| o.plan).collect();
    plans.dedup();
    if plans.is_empty() {
        return Ok(Verdict::Never);
    }
    let mut within = f64::INFINITY;
    for plan in &plans {
        let r = sqlx::query(
            "select state, auto_spend, least(coalesce(auto_usd, limit_usd), limit_usd)::float8 as x,
                    limit_usd::float8 as limit_usd from goal_plans
              where company_id = $1::uuid and id::text = $2 for update",
        )
        .bind(co)
        .bind(plan)
        .fetch_optional(&mut *c)
        .await?;
        let Some(r) = r else { return Ok(Verdict::Off) };
        // A plan that isn't running spends nothing, asked or not (the yes itself says so).
        if !r.get::<bool, _>("auto_spend") || r.get::<String, _>("state") != "running" {
            return Ok(Verdict::Off);
        }
        let (x, limit): (f64, f64) = (r.get("x"), r.get("limit_usd"));
        let Ok(spent) = gp::spent_this_month_in(c, co, plan).await else {
            return Ok(Verdict::Full(
                "What the plan spent this month couldn't be read, so this one needs your yes."
                    .into(),
            ));
        };
        if spent + est > limit + 1e-9 {
            return Ok(Verdict::Full(LIMIT_REACHED.into()));
        }
        if spent + est > x + 1e-9 {
            return Ok(Verdict::Full(format!(
                "Your {}/month without asking is reached ({} spent this month), so this one needs your yes.",
                dollars(x),
                gp::money(spent)
            )));
        }
        within = within.min(x);
    }
    // The allowance, decided by the one guard for plan spending: never looser than it.
    if gtm_engine::work_graph::allow_in(c, company, Some(job), est, gp::credit_usd())
        .await
        .is_err()
    {
        return Ok(Verdict::Full(LIMIT_REACHED.into()));
    }
    // A used-up or paused budget would stop the work anyway: the person hears it on the card, before a yes.
    let area = pending["name"].as_str().unwrap_or("");
    let charge = gtm_engine::budgets::Charge {
        company,
        job: Some(job),
        user,
        agent: area.split('.').next().unwrap_or(""),
    };
    if let Err(e) = gtm_engine::spend::charge_in(c, &charge, est, gp::credit_usd()).await {
        return Ok(Verdict::Full(e.to_string()));
    }
    Ok(Verdict::Yes(within))
}

/// Does the automatic yes on `ask`'s card still hold, now that its work is about to start? Read on the locked rows of
/// the plans it was given for: each still runs, its switch is still on, and an $X lowered since still covers what the
/// plan spent (this card's price is held in it). None: a person's yes, or it still holds. Some: why it doesn't.
pub async fn still_on_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    ask: &str,
) -> Result<Option<String>, sqlx::Error> {
    let auto: Option<f64> = sqlx::query_scalar(
        "select (progress->'approve'->>'auto')::float8 from jobs where company_id = $1::uuid and id::text = $2",
    )
    .bind(co)
    .bind(ask)
    .fetch_optional(&mut *c)
    .await?
    .flatten();
    let Some(given) = auto else { return Ok(None) };
    let owners = gtm_engine::work_graph::owners_in(c, ask).await?;
    let mut plans: Vec<String> = owners.into_iter().map(|o| o.plan).collect();
    plans.dedup();
    if plans.is_empty() {
        return Ok(Some("Its plan is gone, so this didn't run.".into()));
    }
    for plan in &plans {
        let r = sqlx::query(
            "select title, state, auto_spend, least(coalesce(auto_usd, limit_usd), limit_usd)::float8 as x,
                    limit_usd::float8 as limit_usd from goal_plans
              where company_id = $1::uuid and id::text = $2 for update",
        )
        .bind(co)
        .bind(plan)
        .fetch_optional(&mut *c)
        .await?;
        let Some(r) = r else {
            return Ok(Some("Its plan is gone, so this didn't run.".into()));
        };
        let (title, state): (String, String) = (r.get("title"), r.get("state"));
        if state != "running" {
            return Ok(Some(format!("“{title}” is {state}, so this didn't run.")));
        }
        if !r.get::<bool, _>("auto_spend") {
            return Ok(Some(format!(
                "Spending without asking was turned off for “{title}” before this started, so it needs your yes."
            )));
        }
        let (x, limit): (f64, f64) = (r.get("x"), r.get("limit_usd"));
        let Ok(spent) = gp::spent_this_month_in(c, co, plan).await else {
            return Ok(Some(
                "What the plan spent this month couldn't be read, so this didn't run.".into(),
            ));
        };
        // Within the $X it was given for, a later yes by a person may have used the room: that doesn't undo this one.
        if spent > limit + 1e-9 || (x < given - 1e-9 && spent > x + 1e-9) {
            return Ok(Some(format!(
                "“{title}” may now spend {}/month without asking and this would pass it, so it needs your yes.",
                dollars(x)
            )));
        }
    }
    Ok(None)
}

/// Work about to start (`runner::run_kind`): when only automatic yeses started it, they must still hold (the switch, $X;
/// the plan's state and limit are `goal::limit_at_run`'s too). Work a person also approved, or tried again, is theirs.
pub async fn at_run(db: &gtm_db::PgPool, job: &str) -> Result<(), String> {
    let words = |e: sqlx::Error| super::public_message(&e.to_string());
    let r: Option<(String, String)> = sqlx::query_as(
        "select j.company_id::text, a.id::text from jobs j
           join job_links l on l.child_job = j.id and l.kind = 'approved'
           join jobs a on a.id = l.parent_job
          where j.id::text = $1 and j.input->>'askJob' = a.id::text and a.progress->'approve' ? 'auto' and not j.input ? 'retryOf'
            and not exists (select 1 from job_links k join jobs b on b.id = k.parent_job
                             where k.child_job = j.id and k.kind = 'approved' and not coalesce(b.progress->'approve' ? 'auto', false))",
    )
    .bind(job)
    .fetch_optional(db)
    .await
    .map_err(words)?;
    let Some((co, ask)) = r else { return Ok(()) };
    let mut tx = db.begin().await.map_err(words)?;
    match still_on_in(&mut tx, &co, &ask).await.map_err(words)? {
        Some(why) => Err(why),
        None => Ok(()),
    }
}

/// An automatic yes that no longer holds before anything ran: the card asks again, with `why`, and nothing is held.
/// In the transaction that just claimed the yes's record, so nobody else is carrying it out.
pub async fn ask_again_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    ask: &str,
    why: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("delete from side_effects where key = $1 and company_id = $2::uuid")
        .bind(format!("approval:{ask}"))
        .bind(co)
        .execute(&mut *c)
        .await?;
    sqlx::query("update approvals set state = 'pending', answered_by = null, answered_at = null where id = $1 and company_id = $2::uuid")
        .bind(ask)
        .bind(co)
        .execute(&mut *c)
        .await?;
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', (progress->'approve') - 'auto'
                || jsonb_build_object('state', 'asked', 'autoNote', $3::text))
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask'",
    )
    .bind(co)
    .bind(ask)
    .bind(why)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// "Approved automatically (within your $5/month)".
pub fn approved_line(x: f64) -> String {
    format!("Approved automatically (within your {}/month)", dollars(x))
}

/// A card just kept (or an answer just ended with one): approved automatically if its plan's switch allows it, else
/// left as a normal Approve card (with a line when the limit is reached). Returns $X when it was approved.
pub async fn try_card(api: &crate::api::Api, co: &str, ask: &str) -> Option<f64> {
    // A card that isn't asking, or no owning plan with the switch on: nothing to do. The yes is given as the person
    // who switched it on.
    let asking: bool = sqlx::query_scalar(
        // One that ran after a backup that was then restored is a person's to run again (`restored`).
        "select exists (select 1 from jobs where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask'
           and progress->'approve'->>'kind' = 'action' and progress->'approve'->>'state' = 'asked'
           and not progress->'approve' ? 'restored')",
    )
    .bind(co)
    .bind(ask)
    .fetch_one(&api.db)
    .await
    .ok()?;
    if !asking {
        return None;
    }
    let mut c = api.db.acquire().await.ok()?;
    let owners = gtm_engine::work_graph::owners_in(&mut c, ask).await.ok()?;
    drop(c);
    let plans: Vec<String> = owners.into_iter().map(|o| o.plan).collect();
    let by: Option<String> = sqlx::query_scalar(
        "select auto_by::text from goal_plans where company_id = $1::uuid and id::text = any($2) and auto_spend
            and auto_by is not null order by id limit 1",
    )
    .bind(co)
    .bind(&plans)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    let by = by?;
    let s = super::goal::session_of(&api.db, &by, co).await?;
    let h = chat_tools::local_headers();
    let cx = Cx { api, s: &s, h: &h };
    // An answer that went on for hours ends with a card that isn't fresh any more: checked like a late yes.
    // Something differs: the card says what, and a person decides.
    let rev: i64 = sqlx::query_scalar(
        "select coalesce((progress->'approve'->>'rev')::bigint, 0) from jobs where company_id = $1::uuid and id::text = $2",
    )
    .bind(co)
    .bind(ask)
    .fetch_one(&api.db)
    .await
    .ok()?;
    match super::recheck::before_yes(&cx, ask, rev).await {
        Ok(None) => {}
        Ok(Some(_)) => return None,
        Err(e) => {
            eprintln!("[auto-spend] check {ask}: {e:?}");
            return None;
        }
    }
    match chat_tools::decide_in(&cx, ask, true).await {
        Ok(chat_tools::Decided::Yes { auto: Some(x) }) => {
            if let Err(e) = chat_tools::dispatch(&cx, ask).await {
                eprintln!("[auto-spend] dispatch {ask}: {e:?}");
            }
            // Turned off in between: the card asks again.
            let holds: Option<bool> = sqlx::query_scalar(
                "select progress->'approve' ? 'auto' from jobs where company_id = $1::uuid and id::text = $2",
            )
            .bind(co)
            .bind(ask)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
            holds.unwrap_or(false).then_some(x)
        }
        Ok(chat_tools::Decided::NotAuto(Some(line))) => {
            note_full(&api.db, co, ask, &line).await;
            None
        }
        Ok(_) => None,
        Err(e) => {
            eprintln!("[auto-spend] {ask}: {e:?}");
            None
        }
    }
}

/// The card stays a normal Approve card, with the line saying why it wasn't approved automatically.
async fn note_full(db: &gtm_db::PgPool, co: &str, ask: &str, line: &str) {
    let r = sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve,autoNote}', to_jsonb($3::text))
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'approve'->>'state' = 'asked'",
    )
    .bind(co)
    .bind(ask)
    .bind(line)
    .execute(db)
    .await;
    if let Err(e) = r {
        eprintln!("[auto-spend] note {ask}: {e}");
    }
}

// ---- the switch ----------------------------------------------------------------------------------------------------

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "chief.planAutoSpend" => set(cx, b).await,
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

/// chief.planAutoSpend `{ id, on, usd? }`: the plan's "Spend up to $X a month without asking" switch. `usd` empty: $X
/// is the plan's monthly limit now, and is kept: a limit raised later (the Chief can, in chat) never raises what runs
/// without asking. Takes effect at once, for new cards and for work that hasn't started. A person's own click only: an AI
/// over MCP is refused it (`b_mcp`).
async fn set(cx: &Cx<'_>, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let id = sv(g(b, "id"));
    let on = g(b, "on").as_bool().unwrap_or(false);
    let usd = g(b, "usd")
        .as_f64()
        .filter(|u| u.is_finite())
        .map(|u| (u * 100.0).round() / 100.0);
    if usd.is_some_and(|u| u < 0.0) {
        return Err(bad(cx.tr("The amount can't be below $0", &[])));
    }
    let r: Option<(f64, Option<f64>, bool)> = sqlx::query_as(
        "update goal_plans set auto_spend = $3, auto_usd = coalesce(case when $5 then $4::numeric else auto_usd end, case when $3 then limit_usd end),
                auto_by = case when $3 then $6::uuid else auto_by end, auto_at = now(), updated_at = now()
          where company_id = $1::uuid and id::text = $2 and state <> 'cancelled'
          returning limit_usd::float8, least(auto_usd, limit_usd)::float8, auto_spend",
    )
    .bind(co)
    .bind(&id)
    .bind(on)
    .bind(usd)
    .bind(b.get("usd").is_some())
    .bind(cx.user_id())
    .fetch_optional(db)
    .await?;
    let Some((limit, x, on)) = r else {
        return Err(bad(cx.tr("That plan is gone", &[])));
    };
    let x = x.unwrap_or(limit);
    Ok(json!({ "ok": true, "on": on, "autoUsd": x, "say": if on {
        cx.tr("Paid steps up to {usd} a month run without asking", &[("usd", &dollars(x))])
    } else {
        cx.tr("Paid steps ask first again", &[])
    } }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_and_publishing_never_auto() {
        for k in super::super::runs::SENDS {
            assert!(!kind_may_auto(&json!({ "name": k, "estUsd": 0.05 })), "{k}");
        }
        for k in [
            "outbound.send",
            "newsletter.send",
            "linkedin.publishDue",
            "search.publish",
            "frame.runSchedule",
            "chief.brandCheck",
            "chief.addAccounts",
            "tools.runCall",
            // Paid and outside the app: gifts, mail, ad spend, a changing API column.
            "abm.approveMail",
            "abm.launchAirCover",
            "goal.moveBudget",
            "goal.boost",
            "effects.adsOn",
            "effects.runApi",
        ] {
            assert!(!kind_may_auto(&json!({ "name": k, "estUsd": 0.05 })), "{k}");
        }
        for k in [
            "outbound.findLeads",
            "search.run",
            "search.write",
            "pr.findJournalists",
            "pr.findIdeas",
            "creatives.make",
        ] {
            assert!(kind_may_auto(&json!({ "name": k, "estUsd": 0.05 })), "{k}");
        }
    }

    /// Every paid action is decided on purpose: a new one asks until someone puts it on a list (and this fails).
    #[test]
    fn every_paid_action_is_on_one_list() {
        for k in PAID_ACTIONS {
            assert!(AUTO.contains(k) != NEVER_AUTO.contains(k), "{k}");
        }
        assert!(AUTO.iter().all(|k| PAID_ACTIONS.contains(k)));
    }

    #[test]
    fn dollars_reads_well() {
        assert_eq!(dollars(5.0), "$5");
        assert_eq!(dollars(5.5), "$5.50");
        assert_eq!(dollars(0.5), "$0.50");
    }
}
