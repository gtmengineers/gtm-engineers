//! A repeating plan's run that was skipped because the last run isn't finished. The skip itself stays as it was (`goal::begin_round`, `goal_plan_skips`);
//! the Chief's chat line and the plan card now carry a card with three choices, and nothing runs until the person
//! picks one:
//!
//! - **finish**: finish the last run first: a stopped step is tried again, a step not started yet starts; a step
//!   waiting for a yes or still going is left as it is (its card says what it waits on). The next run is on schedule.
//! - **anyway**: run the new one now anyway: a new run starts now, the same as a scheduled run would; the last run's
//!   steps that were still open stop (an answer still going is stopped first; their cards no longer run).
//! - **skip**: skip this one: nothing runs; the next run is on its schedule.
//!
//! The answer is kept once on the skip row (`choice`, under the plan's lock): a second click, a second window or a
//! retry gets "already answered", and a skip whose run has since finished or moved on can't start anything.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::goal_plans as gp;
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["chief.skipChoice"];

/// The Chief's chat line when a run is skipped (its card follows it with the choices).
/// `missed`: how many runs were skipped behind that one.
pub fn skip_line(title: &str, round: i32, why: &str, missed: i64) -> String {
    let due = if missed > 1 {
        format!("The last {missed} runs were skipped")
    } else {
        "The run due now was skipped".to_owned()
    };
    format!("**{title}** · {due}: run {round} isn't finished yet ({why}). What should I do?")
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "chief.skipChoice" => {
            let r = choose(cx, b).await;
            // The same question shows in the chat and on the plan card (and in other windows): all of them say the answer.
            let _ = sqlx::query(
                "select pipeline.notify_views($1::uuid, array['chief.chat', 'chief.plans'])",
            )
            .bind(cx.co())
            .execute(cx.db())
            .await;
            r
        }
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

/// chief.skipChoice `{ plan, occurrence, choice: "finish" | "anyway" | "skip" }`.
async fn choose(cx: &Cx<'_>, b: &Value) -> AR {
    super::goal::editor(cx).map_err(bad)?;
    let plan = sv(g(b, "plan"));
    let occ = sv(g(b, "occurrence"));
    let choice = sv(g(b, "choice"));
    if !matches!(choice.as_str(), "finish" | "anyway" | "skip") {
        return Err(bad("Pick one of the choices"));
    }
    let (db, co) = (cx.db(), cx.co());
    if choice == "anyway" {
        stop_open(cx, &plan, &occ).await?;
    }
    let mut tx = db.begin().await?;
    let p: Option<(String, i32, String)> = sqlx::query_as(
        "select state, round, title from goal_plans where company_id = $1::uuid and id::text = $2 for update",
    )
    .bind(co)
    .bind(&plan)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((state, now_round, title)) = p else {
        return Err(bad("That plan is gone"));
    };
    let sk: Option<(i32, String, Option<String>)> = sqlx::query_as(
        "select round, why, choice from goal_plan_skips where plan_id::text = $1 and occurrence = $2 for update",
    )
    .bind(&plan)
    .bind(&occ)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((round, why, had)) = sk else {
        return Err(bad("That skipped run is gone"));
    };
    if why.starts_with(gp::SKIP_NOT_RUNNING) {
        return Err(bad("Nothing to choose: the plan wasn't running then"));
    }
    if let Some(h) = had {
        return Ok(json!({ "ok": true, "already": true, "choice": h, "say": "Already answered" }));
    }
    if state != "running" {
        return Err(bad(format!("“{title}” is {state}")));
    }
    if now_round != round {
        return Err(bad(
            "The plan has moved on since this run was skipped: nothing to choose",
        ));
    }
    sqlx::query(
        "update goal_plan_skips set choice = $3, chosen_at = now(), chosen_by = $4::uuid where plan_id::text = $1 and occurrence = $2 and choice is null",
    )
    .bind(&plan)
    .bind(&occ)
    .bind(&choice)
    .bind(cx.user_id())
    .execute(&mut *tx)
    .await?;
    match choice.as_str() {
        "skip" => {
            tx.commit().await?;
            Ok(
                json!({ "ok": true, "choice": "skip", "say": "Skipped: nothing runs now. The next run is on its schedule." }),
            )
        }
        "anyway" => {
            // A new run now, in the same transaction as the answer: what a scheduled run does when the last one is
            // finished (goal::begin_round), its steps kept with this occurrence's own key.
            let steps: Value =
                sqlx::query_scalar("select steps from goal_plans where id::text = $1")
                    .bind(&plan)
                    .fetch_one(&mut *tx)
                    .await?;
            let next: i32 = sqlx::query_scalar(
                "update goal_plans set round = round + 1, updated_at = now() where id::text = $1 returning round",
            )
            .bind(&plan)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query(
                "insert into goal_plan_rounds (plan_id, round, occurrence, steps) values ($1::uuid, $2, $3, $4::jsonb)",
            )
            .bind(&plan)
            .bind(next)
            .bind(format!("anyway:{occ}"))
            .bind(steps.to_string())
            .execute(&mut *tx)
            .await?;
            gtm_areas::b::jobs::enqueue_in(
                &mut tx,
                co,
                "plan.advance",
                &json!({ "plan": plan, "round": next, "userId": cx.user_id(), "clientKey": format!("plan:{plan}:r{next}:anyway") }),
                gtm_areas::b::jobs::Opts {
                    why: Some("event"),
                    user_id: cx.user_id(),
                    many: true,
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| super::AErr::Other(e.to_string()))?;
            tx.commit().await?;
            Ok(
                json!({ "ok": true, "choice": "anyway", "say": format!("Run {next} started now. Run {round}'s open steps stop.") }),
            )
        }
        _ => {
            // Finish the last run first: its first step not done is tried again (stopped) or started (not begun).
            let open: Option<(i32, String)> = sqlx::query_as(
                "select r.n, r.state from goal_plan_runs r where r.plan_id::text = $1 and r.round = $2
                    and r.state not in ('done', 'skipped') order by r.n limit 1",
            )
            .bind(&plan)
            .bind(round)
            .fetch_optional(&mut *tx)
            .await?;
            tx.commit().await?;
            let tried = match open {
                Some((n, st)) if st == "failed" => {
                    super::goal::finish_step(cx, &plan, Some(i64::from(n))).await
                }
                Some((n, st)) if st == "waiting" => Ok(format!(
                    "Step {n} waits for your yes: approve it on the plan card."
                )),
                Some((n, _)) => Ok(format!("Step {n} is still going.")),
                None => super::goal::finish_step(cx, &plan, None).await,
            };
            let say = match tried {
                Ok(s) => s,
                Err(why) => {
                    // Nothing started: the question stays open, so the person can pick again.
                    sqlx::query("update goal_plan_skips set choice = null, chosen_at = null, chosen_by = null where plan_id::text = $1 and occurrence = $2 and choice = 'finish'")
                        .bind(&plan)
                        .bind(&occ)
                        .execute(db)
                        .await?;
                    return Err(bad(why));
                }
            };
            Ok(
                json!({ "ok": true, "choice": "finish", "say": format!("{say} The next run is on its schedule.") }),
            )
        }
    }
}

/// "Run the new one now anyway" stops the last run's answers still going first: they hold their agent's chat for this
/// plan, so the new run's step would be refused there ("Still answering your last message") and the new run would stop
/// at once. Only for a skip still open to answer. An answer that hasn't stopped after a few seconds: nothing starts, and
/// the choice stays open.
async fn stop_open(cx: &Cx<'_>, plan: &str, occ: &str) -> Result<(), super::AErr> {
    let going = || {
        sqlx::query_scalar::<_, String>(
            "select j.id::text from jobs j join goal_plans p on p.id = j.plan_id
               join goal_plan_skips s on s.plan_id = p.id and s.occurrence = $3
              where j.company_id = $1::uuid and p.id::text = $2 and j.plan_round = p.round and j.kind = 'chief.ask'
                and j.state in ('queued', 'running') and p.state = 'running' and s.round = p.round and s.choice is null
                and s.why not like 'not running: %'",
        )
        .bind(cx.co())
        .bind(plan)
        .bind(occ)
        .fetch_all(cx.db())
    };
    let mut open = going().await?;
    for id in &open {
        super::runs::run(cx, "chief.stopAsk", &json!({ "id": id })).await?;
    }
    for _ in 0..40 {
        if open.is_empty() {
            return Ok(());
        }
        open = going().await?;
        if open.is_empty() {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    Err(bad("The last run is still stopping: try again in a minute"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skip_line_says_what_happened_and_asks() {
        let l = skip_line("Weekly post", 3, "step 2 waits for your yes", 1);
        assert!(l.contains("run 3 isn't finished"));
        assert!(l.contains("step 2 waits for your yes"));
        assert!(l.ends_with("What should I do?"));
        let k = gp::skip_key("p1", "schedule:abc:123");
        assert_eq!(
            gp::parse_skip_key(&k),
            Some(("p1".into(), "schedule:abc:123".into()))
        );
    }
}
