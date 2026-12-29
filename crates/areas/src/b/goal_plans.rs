//! A goal the Chief of staff runs: one plan per goal, its steps in order (which agent does
//! each, what it costs), an optional repeat, a monthly spending limit. Made and edited in the Chief's chat; started only
//! by the person's yes. This module keeps the plan's shape and reads it for screens (the chat's plan card, Work's
//! projects); the server's `actions/goal.rs` makes, edits, starts and runs it.
use super::{R, ViewQuery, now_iso, same_or};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// The most steps in one plan.
pub const MAX_STEPS: usize = 40;
/// The agents a step can go to (the Chief can do a step itself: a check, a summary).
pub const STEP_AGENTS: [&str; 9] = super::chief::AGENT_KEYS;

/// An agent's name on screen.
pub fn agent_name(k: &str) -> &'static str {
    super::schedules::agent_name(k).unwrap_or("Chief of staff")
}

/// "$0.01 a picture" → 0.01; "From $0.02" → 0.02; "Free (your AI)", "Included", nothing → 0.
pub fn usd_of(cost: &str) -> f64 {
    let Some(i) = cost.find('$') else { return 0.0 };
    let num: String = cost[i + 1..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .filter(|c| *c != ',')
        .collect();
    num.parse().unwrap_or(0.0)
}

/// "$0.04", "$1.20", "$0.005".
pub fn money(x: f64) -> String {
    if x > 0.0 && x < 0.01 {
        format!("${x:.3}")
    } else {
        format!("${x:.2}")
    }
}

/// "$5", "$5.50", "$0.005": a plan's "spend up to $X a month without asking" amount in a line.
pub fn dollars(x: f64) -> String {
    if x >= 1.0 && (x - x.round()).abs() < 1e-9 {
        format!("${}", x.round() as i64)
    } else {
        money(x)
    }
}

/// A repeat, read and kept in its saved shape (b/repeat.rs): `Ok(None)` runs once; what isn't understood is an error
/// for the AI, never a plan that quietly runs once.
pub use super::repeat::{norm as norm_repeat, runs_a_month};

/// Words kept whole: a step, or what a schedule does each time.
pub const MAX_WORDS: usize = 4000;

/// The words of a step or a schedule, whole. Longer than `MAX_WORDS`: an error, never a cut.
pub fn whole(words: &str) -> Result<String, String> {
    whole_to(words, MAX_WORDS)
}
/// `whole`, up to `most` characters.
pub fn whole_to(words: &str, most: usize) -> Result<String, String> {
    let w = js::trim(words);
    let n = w.chars().count();
    if n > most {
        return Err(format!(
            "that is {n} characters and {most} is the most: keep the detail in a draft (save_draft, kind plan) and name it here, or split the work in two. Nothing was cut or saved"
        ));
    }
    Ok(w.to_owned())
}

/// The steps as the AI sent them, made safe: a known agent, the words of the step, its cost from the plays catalogue
/// (never a price the AI made up), whether it runs again on each repeat. Err: what to fix, in words for the AI.
pub fn norm_steps(v: &Value) -> Result<Vec<Value>, String> {
    let list = match v {
        Value::Array(a) => a.clone(),
        Value::String(s) => serde_json::from_str::<Value>(s)
            .ok()
            .and_then(|x| x.as_array().cloned())
            .ok_or("steps must be a list")?,
        _ => return Err("give the steps as a list".into()),
    };
    if list.is_empty() {
        return Err("a plan needs at least one step".into());
    }
    if list.len() > MAX_STEPS {
        return Err(format!(
            "that is {} steps and one plan holds {MAX_STEPS}: split it into two plans, and tell the person",
            list.len()
        ));
    }
    let mut out = vec![];
    for (i, s) in list.iter().enumerate() {
        let agent = s["agent"].as_str().unwrap_or("").trim().to_lowercase();
        if !STEP_AGENTS.contains(&agent.as_str()) {
            return Err(format!(
                "step {}: agent must be one of {}",
                i + 1,
                STEP_AGENTS.join(", ")
            ));
        }
        let what =
            whole(s["what"].as_str().unwrap_or("")).map_err(|e| format!("step {}: {e}", i + 1))?;
        if what.is_empty() {
            return Err(format!("step {}: say what the agent does", i + 1));
        }
        // The price: the catalogue play's (only a play of this agent), times how many (pictures, people).
        let play = s["play"]
            .as_str()
            .and_then(super::pb::play_of)
            .filter(|p| p["agent"].as_str() == Some(agent.as_str()));
        let unit_line = play
            .and_then(|p| p["cost"].as_str())
            .filter(|c| c.contains('$'))
            .map(str::to_owned);
        // The real number, whatever it is: a lowered one would show a wrong price too.
        let count = match &s["count"] {
            Value::Null => 1.0,
            c => c
                .as_f64()
                .or_else(|| c.as_str().and_then(|c| c.trim().parse().ok()))
                .filter(|c| c.is_finite() && *c >= 0.0 && *c <= 1_000_000.0)
                .map(|c| c.round().max(1.0))
                .ok_or_else(|| format!("step {}: count must be a number (how many)", i + 1))?,
        };
        let unit = unit_line.as_deref().map_or(0.0, usd_of);
        let usd = (unit * count * 1000.0).round() / 1000.0;
        // Two or more: the step's own total first, then how it adds up ("$0.16 (2 × $0.08)"). A price with no
        // "a picture" in it showed "$0.08" for 2 videos while the plan's total counted $0.16.
        let cost = match &unit_line {
            Some(l) if count > 1.0 => {
                format!("{} ({} × {l})", money(usd), count as i64)
            }
            Some(l) => l.clone(),
            None => "Free (your AI)".into(),
        };
        let mut step = json!({
            "n": i + 1, "agent": agent, "what": what, "cost": cost, "costUsd": usd,
            "repeats": s["repeats"].as_bool().unwrap_or(!s["once"].as_bool().unwrap_or(false)),
        });
        // The step in a few words, for the card's list; the details open under it.
        let title = js::trim(s["title"].as_str().unwrap_or("")).trim_end_matches('.');
        if !title.is_empty() {
            step["title"] = json!(title);
        }
        if let Some(p) = play {
            step["play"] = p["id"].clone();
        }
        if count > 1.0 {
            step["count"] = json!(count as i64);
        }
        out.push(step);
    }
    Ok(out)
}

/// Tokens a step's writing usually takes on a key: a few turns with its tools, then the answer (in, out).
const STEP_TOKENS: (f64, u64) = (45_000.0, 4_000);
/// What a step's writing is expected to cost on a key with `model`, in dollars, rounded up to a cent.
pub fn writing_usd(model: &str) -> f64 {
    (gtm_ai::metered::ceiling_usd(model, STEP_TOKENS.0, STEP_TOKENS.1) * 100.0).ceil() / 100.0
}
/// What one answer holds on that key while it is being written: its longest answer.
fn answer_usd(model: &str) -> f64 {
    gtm_ai::metered::ceiling_usd(model, 20_000.0, gtm_ai::metered::MAX_OUTPUT)
}
/// What a step may need free under the limit to run: its own price, and on a key its writing (at least one answer's hold).
pub fn needs_usd(step: &Value, writer: Option<&str>) -> f64 {
    step["costUsd"].as_f64().unwrap_or(0.0)
        + writer.map_or(0.0, |m| writing_usd(m).max(answer_usd(m)))
}

/// Each step's writing priced for the AI that will write it: on a key billed per token (`writer`: its model) about what
/// it costs, else free, as it is on Claude Code or Codex signed in.
pub fn price_writing(steps: &mut [Value], writer: Option<&str>) {
    let Some(usd) = writer.map(writing_usd) else {
        return;
    };
    for s in steps {
        s["writingUsd"] = json!(usd);
        if s["costUsd"].as_f64().unwrap_or(0.0) <= 0.0 {
            s["cost"] = json!(format!("Writing on your AI key, about {}", money(usd)));
        }
    }
}

/// A step's cost in words, its writing on a key included.
pub fn cost_line(s: &Value) -> String {
    let cost = s["cost"].as_str().unwrap_or("");
    match s["writingUsd"].as_f64() {
        Some(w) if s["costUsd"].as_f64().unwrap_or(0.0) > 0.0 => {
            format!("{cost} + about {} writing on your AI key", money(w))
        }
        _ => cost.to_owned(),
    }
}

/// What one run of a step costs: its price and its writing on a key.
fn step_usd(s: &Value) -> f64 {
    s["costUsd"].as_f64().unwrap_or(0.0) + s["writingUsd"].as_f64().unwrap_or(0.0)
}

/// What one run of the plan costs (only the steps that run on a repeat, after the first), and the first run.
pub fn costs(steps: &[Value], repeat: Option<&Value>) -> (f64, f64, f64) {
    let first: f64 = steps.iter().map(step_usd).sum();
    let again: f64 = steps
        .iter()
        .filter(|s| s["repeats"] != json!(false))
        .map(step_usd)
        .sum();
    let month = if repeat.is_some() {
        first + again * (runs_a_month(repeat) - 1.0).max(0.0)
    } else {
        first
    };
    (first, again, (month * 100.0).round() / 100.0)
}

/// The spending limit to start from when the person named none: the first month's estimate, rounded up to whole dollars
/// (0 for a free plan). `writer`: the model of the key that writes, if one does: then never less than $1, and with room
/// for one answer's hold on top of the estimate, so the first one isn't refused.
pub fn default_limit(month: f64, writer: Option<&str>) -> f64 {
    let month = month + writer.map_or(0.0, answer_usd);
    if month <= 0.0 {
        0.0
    } else {
        month.ceil().max(1.0)
    }
}

/// Money the plan's work spent this month: every job of the plan in the work graph (the jobs
/// it owns and every job below them), by WHEN it was charged (settled this month, or a hold still open), with the rest
/// of each running job's maximum held until it finishes. See `gtm_engine::work_graph::spent_this_month_in`. An error:
/// the caller must not start anything (fail closed).
pub async fn spent_this_month(db: &PgPool, co: &str, plan: &str) -> Result<f64, sqlx::Error> {
    let mut c = db.acquire().await?;
    spent_this_month_in(&mut c, co, plan).await
}

/// One credit in dollars (`CREDIT_USD`, 0.01 by default), for charges held in credits.
pub fn credit_usd() -> f64 {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(0.01)
}

/// `spent_this_month` inside the caller's transaction (a step's start reads it under the plan's lock).
pub async fn spent_this_month_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    plan: &str,
) -> Result<f64, sqlx::Error> {
    gtm_engine::work_graph::spent_this_month_in(c, co, plan, credit_usd()).await
}

/// The steps a round does: all of them the first time, then only the ones that repeat.
pub fn round_todo(steps: &[Value], round: i32) -> Vec<Value> {
    steps
        .iter()
        .filter(|s| round <= 1 || s["repeats"] != json!(false))
        .cloned()
        .collect()
}

/// The steps a round began with (`goal_plan_rounds`): the round finishes these whatever the plan
/// says since. A round from before that table gets the plan's steps as they are now, once.
pub async fn round_steps(
    c: &mut sqlx::PgConnection,
    plan: &str,
    round: i32,
) -> Result<Vec<Value>, sqlx::Error> {
    let had: Option<Value> = sqlx::query_scalar(
        "select steps from goal_plan_rounds where plan_id = $1::uuid and round = $2",
    )
    .bind(plan)
    .bind(round)
    .fetch_optional(&mut *c)
    .await?;
    let v = match had {
        Some(v) => Some(v),
        None => {
            sqlx::query(
                "insert into goal_plan_rounds (plan_id, round, occurrence, steps)
                 select id, $2, 'legacy:r' || $2, steps from goal_plans where id = $1::uuid on conflict do nothing",
            )
            .bind(plan)
            .bind(round)
            .execute(&mut *c)
            .await?;
            sqlx::query_scalar(
                "select steps from goal_plan_rounds where plan_id = $1::uuid and round = $2",
            )
            .bind(plan)
            .bind(round)
            .fetch_optional(&mut *c)
            .await?
        }
    };
    Ok(v.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

/// Where a round that isn't finished stands, in words ("step 2 waits for your yes"); None when every step it does is
/// done or skipped (or there is no round yet).
pub async fn round_open(
    c: &mut sqlx::PgConnection,
    plan: &str,
    round: i32,
) -> Result<Option<String>, sqlx::Error> {
    if round < 1 {
        return Ok(None);
    }
    let steps = round_steps(c, plan, round).await?;
    let runs: Vec<(i32, String)> = sqlx::query_as(
        "select n, state from goal_plan_runs where plan_id = $1::uuid and round = $2",
    )
    .bind(plan)
    .bind(round)
    .fetch_all(&mut *c)
    .await?;
    for s in round_todo(&steps, round) {
        let n = s["n"].as_i64().unwrap_or(0) as i32;
        let why = match runs.iter().find(|r| r.0 == n).map(|r| r.1.as_str()) {
            Some("done" | "skipped") => continue,
            Some("waiting") => format!("step {n} waits for your yes"),
            Some("failed") => format!("step {n} stopped"),
            Some(_) => format!("step {n} is still going"),
            None => format!("step {n} hasn't started yet"),
        };
        return Ok(Some(why));
    }
    Ok(None)
}

/// The same step in two lists (a round's and the plan's): the same number, agent and words.
fn same_step(a: &Value, b: &Value) -> bool {
    a["n"] == b["n"] && a["agent"] == b["agent"] && a["what"] == b["what"]
}

/// A plan's card (the chat's plan card, Work's projects, goal_status): the plan, each step with what its latest run
/// came to, the repeat, the costs, the limit. `shown`: the version the answer showed (an older one says so).
pub async fn card(
    db: &PgPool,
    co: &str,
    id: &str,
    shown: Option<i64>,
) -> Result<Option<Value>, sqlx::Error> {
    let row = sqlx::query(
        "select id::text, title, goal, state, steps, repeat, limit_usd::float8 as limit_usd, version, round, paused_why, chat_id, measure, approved_at as started,
                auto_spend, least(coalesce(auto_usd, limit_usd), limit_usd)::float8 as auto_usd,
                coalesce(approved_by, created_by)::text as by,
                to_char(check_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') as check_at,
                to_char(approved_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') as approved_at
           from goal_plans where company_id = $1::uuid and id::text = $2",
    )
    .bind(co)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(r) = row else { return Ok(None) };
    let steps: Value = r.get("steps");
    let steps = steps.as_array().cloned().unwrap_or_default();
    let repeat: Option<Value> = r.get("repeat");
    let round: i32 = r.get("round");
    let runs = sqlx::query(
        "select n, round, state, note, links, chat_id, job_id::text as job,
                coalesce((select j.progress->'approve' from jobs j where j.id = r.job_id and j.progress->'approve'->>'state' = 'asked'),
                         (select j.progress->'approve' from jobs j where j.plan_id = r.plan_id and j.plan_round = r.round and j.plan_step = r.n
                             and j.plan_attempt = r.tries and j.progress->'approve'->>'state' = 'asked' order by j.created_at limit 1),
                         (select j.progress->'approve' from jobs j where j.id = r.job_id)) as approve
           from goal_plan_runs r where plan_id = $1::uuid and round <= $2 order by round desc, n",
    )
    .bind(id)
    .bind(round)
    .fetch_all(db)
    .await?;
    // Each round's own steps: a run is shown against a step only when it ran that same step
    // (number, agent, words), so an edit never pairs an old run with a renumbered step.
    let snaps: Vec<(i32, Value)> = sqlx::query_as(
        "select round, steps from goal_plan_rounds where plan_id = $1::uuid and round <= $2",
    )
    .bind(id)
    .bind(round)
    .fetch_all(db)
    .await?;
    let snap = |k: i32| -> Option<Vec<Value>> {
        snaps
            .iter()
            .find(|(x, _)| *x == k)
            .and_then(|(_, v)| v.as_array().cloned())
    };
    // While a round is going, the card shows the steps it is doing (what really runs); once it's finished, the plan's
    // steps as they are now (an edit shows then, and applies from the next round).
    let current = snap(round).filter(|cur| {
        round_todo(cur, round).iter().any(|s| {
            !runs.iter().any(|x| {
                x.get::<i32, _>("round") == round
                    && Some(i64::from(x.get::<i32, _>("n"))) == s["n"].as_i64()
                    && matches!(x.get::<String, _>("state").as_str(), "done" | "skipped")
            })
        })
    });
    let shown_list = current.unwrap_or_else(|| steps.clone());
    let (first, again, month) = costs(&steps, repeat.as_ref());
    let shown_steps: Vec<Value> = shown_list
        .iter()
        .map(|s| {
            let n = s["n"].as_i64().unwrap_or(0);
            let mut o = s.clone();
            o["agentName"] = json!(agent_name(s["agent"].as_str().unwrap_or("")));
            let ran_it = |x: &&sqlx::postgres::PgRow| {
                i64::from(x.get::<i32, _>("n")) == n
                    && snap(x.get::<i32, _>("round"))
                        .is_none_or(|ss| ss.iter().any(|t| same_step(t, s)))
            };
            if let Some(run) = runs.iter().find(ran_it) {
                o["state"] = json!(run.get::<String, _>("state"));
                o["round"] = json!(run.get::<i32, _>("round"));
                if let Some(t) = run.get::<Option<String>, _>("note") {
                    o["note"] = json!(t);
                }
                o["links"] = run.get::<Value, _>("links");
                if let Some(c) = run.get::<Option<String>, _>("chat_id") {
                    o["chat"] = json!(c);
                }
                // A step waiting on a yes: its Approve card, so it can be answered on the plan card itself (not every
                // agent's screen opens the step's own chat).
                if let Some(a) = run.get::<Option<Value>, _>("approve").filter(|a| {
                    a["callId"].is_string()
                        && (o["state"] == json!("waiting") || a["auto"].is_number())
                }) {
                    o["approve"] = a;
                }
            } else {
                o["state"] = json!("todo");
            }
            o
        })
        .collect();
    let version: i32 = r.get("version");
    let spent = spent_this_month(db, co, id).await.unwrap_or(0.0);
    let mut out = json!({
        "id": r.get::<String, _>("id"), "title": r.get::<String, _>("title"), "goal": r.get::<String, _>("goal"),
        "state": r.get::<String, _>("state"), "version": version, "round": round, "steps": shown_steps,
        "firstUsd": first, "againUsd": again, "monthUsd": month, "limitUsd": r.get::<f64, _>("limit_usd"), "spentUsd": spent,
        // "Spend up to $X a month without asking": off by default; $X starts as the monthly limit.
        "autoSpend": r.get::<bool, _>("auto_spend"), "autoUsd": r.get::<f64, _>("auto_usd"),
    });
    if let Some(rp) = &repeat {
        out["repeat"] = rp.clone();
        out["when"] = json!(super::schedules::when_line(rp));
    }
    for k in ["paused_why", "check_at", "approved_at", "chat_id"] {
        if let Some(v) = r.get::<Option<String>, _>(k) {
            let key = match k {
                "paused_why" => "pausedWhy",
                "check_at" => "checkAt",
                "approved_at" => "approvedAt",
                _ => "chatId",
            };
            out[key] = json!(v);
        }
    }
    // A step waiting for a yes that costs more than the limit has left: that yes is refused until the limit is raised.
    let asked: Vec<String> = out["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["approve"]["state"] == "asked")
        .filter_map(|s| s["approve"]["callId"].as_str().map(str::to_owned))
        .collect();
    let waits: f64 = if asked.is_empty() {
        0.0
    } else {
        sqlx::query_scalar::<_, Option<f64>>(
            "select max(coalesce(progress->'pending'->>'estUsd', progress->'pending'->'body'->>'estUsd')::float8)
               from jobs where company_id = $1::uuid and id::text = any($2)",
        )
        .bind(co)
        .bind(&asked)
        .fetch_one(db)
        .await?
        .unwrap_or(0.0)
    };
    let over = out["state"] == "running"
        && waits > 0.0
        && spent + waits > r.get::<f64, _>("limit_usd") + 1e-9;
    // Stopped by the monthly limit: the higher one that carries it on, for the card to offer.
    let held_back = over
        || out["pausedWhy"]
            .as_str()
            .is_some_and(|w| w.contains(LIMIT_USED))
        || out["state"] == "running"
            && limited_step(&mut *db.acquire().await?, id, round)
                .await?
                .is_some();
    if held_back {
        let by: Option<String> = r.get("by");
        let writer = super::ai::metered_writer(db, by.as_deref(), co).await;
        out["raiseTo"] = json!(
            raise_to(
                &steps,
                repeat.as_ref(),
                spent,
                r.get("limit_usd"),
                writer.as_deref()
            )
            .max((spent + waits).ceil())
        );
    }
    if let Some(s) = shown {
        out["shownVersion"] = json!(s);
    }
    // What it is for, and its number.
    if out["state"] != "cancelled" {
        out["measure"] = super::measure::state(
            db,
            co,
            id,
            r.get::<Option<Value>, _>("measure").as_ref(),
            r.get("started"),
            chrono::Utc::now(),
        )
        .await?;
    }
    // A run skipped because the last one isn't finished: the person chooses what happens.
    if let Some(sk) = open_skip(db, co, id).await? {
        out["skip"] = sk;
    }
    Ok(Some(out))
}

/// The chat line key of a skipped run: `plan:<id>:skip:<occurrence>`. The Chief's chat shows the skip card
/// under that line.
pub fn skip_key(plan: &str, occurrence: &str) -> String {
    format!("plan:{plan}:skip:{occurrence}")
}

/// The plan and occurrence of a skip line's key (`skip_key`).
pub fn parse_skip_key(k: &str) -> Option<(String, String)> {
    let rest = k.strip_prefix("plan:")?;
    let (plan, occ) = rest.split_once(":skip:")?;
    (!plan.is_empty() && !occ.is_empty()).then(|| (plan.to_owned(), occ.to_owned()))
}

/// A skip kept as "the plan wasn't running" (`goal_plan_skips.why`): nothing to ask about.
pub const SKIP_NOT_RUNNING: &str = "not running: ";

/// A skipped run of a repeating plan, as its card shows it: what happened and, until the person answers,
/// the three choices (finish the last run first, run the new one now anyway, skip this one). `open`: it can still be
/// answered (no answer yet, the plan is running and still on the run that wasn't finished).
pub async fn skip_card(
    db: &PgPool,
    co: &str,
    plan: &str,
    occurrence: &str,
) -> Result<Option<Value>, sqlx::Error> {
    let r = sqlx::query(
        "select s.round, s.why, s.choice, p.title, p.state, p.round as now_round,
                to_char(s.created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') as at
           from goal_plan_skips s join goal_plans p on p.id = s.plan_id
          where p.company_id = $1::uuid and s.plan_id::text = $2 and s.occurrence = $3",
    )
    .bind(co)
    .bind(plan)
    .bind(occurrence)
    .fetch_optional(db)
    .await?;
    let Some(r) = r else { return Ok(None) };
    let why: String = r.get("why");
    if why.starts_with(SKIP_NOT_RUNNING) {
        return Ok(None);
    }
    let round: i32 = r.get("round");
    let choice: Option<String> = r.get("choice");
    let open = choice.is_none()
        && r.get::<String, _>("state") == "running"
        && r.get::<i32, _>("now_round") == round;
    let mut out = json!({ "plan": plan, "occurrence": occurrence, "round": round, "why": why,
        "title": r.get::<String, _>("title"), "at": r.get::<String, _>("at"), "open": open });
    if let Some(c) = choice {
        out["choice"] = json!(c);
    }
    Ok(Some(out))
}

/// The newest skipped run of a plan still waiting for the person's answer (the plan card's skip card).
pub async fn open_skip(db: &PgPool, co: &str, plan: &str) -> Result<Option<Value>, sqlx::Error> {
    let occ: Option<String> = sqlx::query_scalar(
        "select s.occurrence from goal_plan_skips s join goal_plans p on p.id = s.plan_id
          where p.company_id = $1::uuid and s.plan_id::text = $2 and s.choice is null and p.state = 'running'
            and s.round = p.round and s.why not like 'not running: %'
          order by s.created_at desc limit 1",
    )
    .bind(co)
    .bind(plan)
    .fetch_optional(db)
    .await?;
    match occ {
        Some(o) => skip_card(db, co, plan, &o).await,
        None => Ok(None),
    }
}

/// Said when a plan pauses before a step that doesn't fit its limit.
pub const LIMIT_USED: &str = "limit is used this month";

/// The step of this round a paid request stopped at the plan's monthly limit, if one did.
pub async fn limited_step(
    c: &mut sqlx::PgConnection,
    plan: &str,
    round: i32,
) -> Result<Option<i32>, sqlx::Error> {
    let rows: Vec<(i32, Option<String>)> = sqlx::query_as(
        "select n, note from goal_plan_runs where plan_id::text = $1 and round = $2 and state = 'failed' order by n",
    )
    .bind(plan)
    .bind(round.max(1))
    .fetch_all(&mut *c)
    .await?;
    Ok(rows
        .into_iter()
        .find(|(_, n)| n.as_deref().is_some_and(gtm_engine::work_graph::is_limit))
        .map(|(n, _)| n))
}

/// The limit to offer a plan its limit stopped: this month's estimate again, with what is spent and its dearest step
/// under it, and always more than now. Whole dollars.
pub fn raise_to(
    steps: &[Value],
    repeat: Option<&Value>,
    spent: f64,
    limit: f64,
    writer: Option<&str>,
) -> f64 {
    let mut steps = steps.to_vec();
    price_writing(&mut steps, writer);
    let (_, _, month) = costs(&steps, repeat);
    let next = steps
        .iter()
        .map(|s| needs_usd(s, writer))
        .fold(0.0, f64::max);
    default_limit(month, writer)
        .max((spent + next).ceil())
        .max(limit.floor() + 1.0)
}

/// The plan card for an answer whose job made or changed a plan (`progress.plan = { id, version }`), else None.
pub async fn card_of_progress(db: &PgPool, co: &str, progress: &Value) -> Option<Value> {
    let id = progress["plan"]["id"].as_str()?;
    card(db, co, id, progress["plan"]["version"].as_i64())
        .await
        .ok()
        .flatten()
}

/// GET chief.plans: the company's goals as projects, newest first (Work groups everything under them).
pub async fn plans_view(db: &PgPool, co: &str, q: &ViewQuery) -> R<Value> {
    let ids: Vec<String> = sqlx::query_scalar(
        "select id::text from goal_plans where company_id = $1::uuid and state <> 'cancelled' and ($2 = '' or id::text = $2)
          order by (state in ('running', 'paused')) desc, updated_at desc limit 30",
    )
    .bind(co)
    // One plan's own page (a playbook in the sidebar).
    .bind(q.param("id").unwrap_or(""))
    .fetch_all(db)
    .await?;
    let mut rows = vec![];
    for id in ids {
        if let Some(c) = card(db, co, &id, None).await? {
            rows.push(c);
        }
    }
    let version = i64::from(super::js_hash(&Value::Array(rows.clone()).to_string()));
    Ok(same_or(
        q.since,
        json!({ "version": version, "summary": { "total": rows.len() }, "rows": rows, "nextCursor": null, "updatedAt": now_iso() }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_keeps_its_short_title() {
        let s = norm_steps(&json!([
            { "agent": "search", "title": " Plan 30 article topics. ", "what": "Plan the keywords and topic clusters" },
            { "agent": "pr", "what": "Find the news" },
        ]))
        .expect("steps");
        assert_eq!(s[0]["title"], "Plan 30 article topics");
        assert!(s[1].get("title").is_none(), "none made up: {}", s[1]);
    }

    #[test]
    fn prices_come_from_the_catalogue_not_the_ai() {
        let s = norm_steps(&json!([
            { "agent": "creatives", "what": "Draw episode 1", "play": "creatives.ads", "count": 4, "costUsd": 99 },
            { "agent": "linkedin", "what": "Write the caption", "cost": "$50" },
            // A play of another agent gives no price.
            { "agent": "pr", "what": "Pitch it", "play": "creatives.recreate" },
        ]))
        .expect("steps");
        assert_eq!(s[0]["costUsd"], json!(0.04));
        assert_eq!(s[0]["cost"], "$0.04 (4 × $0.01 a picture)");
        assert_eq!(s[1]["costUsd"], json!(0.0));
        assert_eq!(s[1]["cost"], "Free (your AI)");
        assert_eq!(s[2]["costUsd"], json!(0.0));
        assert!(s[2].get("play").is_none());
        // A price with no unit ("$0.08") times 2 says the step's total, as the plan's total counts it.
        let v = norm_steps(&json!([{ "agent": "creatives", "what": "Make 2 clips", "play": "creatives.short", "count": 2 }]))
            .expect("steps");
        assert_eq!(v[0]["cost"], "$0.16 (2 × $0.08)");
        assert_eq!(v[0]["costUsd"], json!(0.16));
    }

    #[test]
    fn steps_are_checked() {
        assert!(norm_steps(&json!([])).is_err());
        // The person's own words about prompts are a step like any other (the check on a page's words to an AI is where
        // the words come from: the chat's tools).
        assert!(norm_steps(&json!([{ "agent": "linkedin", "what": "Post on prompts that open with \"You are a helpful assistant.\"" }])).is_ok());
        assert!(norm_steps(&json!([{ "agent": "sales", "what": "x" }])).is_err());
        assert!(norm_steps(&json!([{ "agent": "pr", "what": " " }])).is_err());
        let many = |n: usize| -> Value {
            (0..n)
                .map(|_| json!({ "agent": "pr", "what": "x" }))
                .collect()
        };
        assert_eq!(norm_steps(&many(40)).expect("40 steps").len(), 40);
        let e = norm_steps(&many(41)).expect_err("41");
        assert!(e.contains("two plans"), "{e}");
        // The words are kept whole, or sent back: never cut.
        let long = "word ".repeat(700);
        let s = norm_steps(&json!([{ "agent": "pr", "what": long }])).expect("3,500 characters");
        assert_eq!(s[0]["what"].as_str(), Some(long.trim()));
        let e =
            norm_steps(&json!([{ "agent": "pr", "what": "word ".repeat(900) }])).expect_err("long");
        assert!(e.contains("step 1") && e.contains("4000"), "{e}");
        // The real count and its real price.
        let s = norm_steps(&json!([{ "agent": "creatives", "what": "Draw them", "play": "creatives.ads", "count": 250 }])).expect("250");
        assert_eq!(s[0]["count"], json!(250));
        assert_eq!(s[0]["cost"], "$2.50 (250 × $0.01 a picture)");
        assert_eq!(s[0]["costUsd"], json!(2.5));
        assert!(norm_steps(&json!([{ "agent": "pr", "what": "x", "count": "a few" }])).is_err());
        // A list sent as JSON text reads the same.
        assert!(norm_steps(&json!("[{\"agent\": \"pr\", \"what\": \"x\"}]")).is_ok());
    }

    #[test]
    fn repeats_read_like_the_schedule_editor() {
        assert_eq!(
            norm_repeat(&json!({ "frequency": "weekly", "weekday": "Tuesday", "time": "10:30" })),
            Ok(Some(
                json!({ "frequency": "weekly", "weekday": 2, "time": "10:30" })
            ))
        );
        assert!(norm_repeat(&json!({ "frequency": "Monthly", "time": "25:00" })).is_err());
        assert!(norm_repeat(&json!({ "frequency": "weekly", "weekday": "Funday" })).is_err());
        assert!(norm_repeat(&json!("whenever")).is_err());
        for f in [
            "biweekly",
            "Every two weeks",
            "every 2 weeks",
            "fortnightly",
        ] {
            assert_eq!(
                norm_repeat(&json!({ "frequency": f, "weekday": "Thursday", "time": "08:00" })),
                Ok(Some(
                    json!({ "frequency": "biweekly", "weekday": 4, "time": "08:00" })
                )),
                "{f}"
            );
        }
        assert_eq!(
            norm_repeat(&json!("biweekly")),
            Ok(Some(
                json!({ "frequency": "biweekly", "weekday": 1, "time": "09:00" })
            ))
        );
        assert!((runs_a_month(Some(&json!({ "frequency": "biweekly" }))) - 2.17).abs() < 1e-9);
        assert_eq!(norm_repeat(&json!(null)), Ok(None));
        assert_eq!(norm_repeat(&json!("none")), Ok(None));
        assert_eq!(
            norm_repeat(&json!("weekly")),
            Ok(Some(
                json!({ "frequency": "weekly", "weekday": 1, "time": "09:00" })
            ))
        );
    }

    #[test]
    fn costs_and_limit() {
        let s = norm_steps(&json!([
            { "agent": "abm", "what": "Pick 10 accounts", "play": "abm.accounts", "once": true },
            { "agent": "creatives", "what": "Draw it", "play": "creatives.ads", "count": 2 },
        ]))
        .expect("steps");
        let weekly = json!({ "frequency": "weekly", "weekday": 1, "time": "09:00" });
        let (first, again, month) = costs(&s, Some(&weekly));
        assert!((first - 0.78).abs() < 1e-9, "{first}");
        assert!((again - 0.02).abs() < 1e-9, "{again}");
        assert!((month - 0.85).abs() < 1e-9, "{month}");
        assert_eq!(default_limit(month, None), 1.0);
        assert_eq!(default_limit(0.0, None), 0.0);
        assert_eq!(default_limit(12.2, None), 13.0);
        // On a key: writing is priced and there is room for it, never under $1; signed in, it stays free.
        let mut free =
            norm_steps(&json!([{ "agent": "linkedin", "what": "Write a post" }])).expect("steps");
        price_writing(&mut free, None);
        assert_eq!(free[0]["cost"], "Free (your AI)");
        assert_eq!(default_limit(costs(&free, None).2, None), 0.0);
        for model in [
            "claude-haiku-5-5",
            "claude-sonnet-5-6",
            "claude-opus-5-6",
            "who-knows",
        ] {
            let mut s = free.clone();
            price_writing(&mut s, Some(model));
            let w = s[0]["writingUsd"].as_f64().expect("priced");
            assert!(
                s[0]["cost"]
                    .as_str()
                    .is_some_and(|c| c.starts_with("Writing on your AI key, about $"))
            );
            let l = default_limit(costs(&s, None).2, Some(model));
            assert!(l >= 1.0 && l >= w + answer_usd(model), "{model}: {l}");
            assert!(raise_to(&free, None, 0.0, 0.0, Some(model)) >= l);
        }
        assert_eq!(usd_of("From $0.02"), 0.02);
        assert_eq!(usd_of("$1,200 a month"), 1200.0);
        assert_eq!(usd_of("Included"), 0.0);
    }
}
