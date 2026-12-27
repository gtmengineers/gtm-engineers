//! Warm-up and the cold ramp (Node `outbound/ramp.ts`), one editable schedule per mailbox group: warm-up days, then 5
//! cold a day raised by 1 a day to 15. The daily worker sets each mailbox's cap in the sending tool and steps back
//! (with undo) when a step up is followed by a reply-rate drop. Reserve mailboxes stay warm and never cold-send.

use super::sender::sender_for;
use super::{Result, s, say};
use crate::toolkit::js;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Above this a day per mailbox, cold email often lands in spam: said once, then the person's number stands.
const SAFE_A_DAY: f64 = 30.;
/// Google Workspace's sending limit per mailbox a day (Microsoft's is higher).
const MAILBOX_MOST: f64 = 2000.;

fn day_of(v: &Value) -> NaiveDate {
    NaiveDate::parse_from_str(js::slice(&s(v), 10).as_str(), "%Y-%m-%d").unwrap_or(NaiveDate::MIN)
}
fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// Today's planned cap for a mailbox in this ramp: 0 while warming, then start + step a day, up to target.
pub fn planned_cap(r: &Value, today: NaiveDate) -> f64 {
    let n = |k: &str| js::to_number(&r[k]);
    let d = (today - day_of(&r["start_date"])).num_days() as f64 - n("warmup_days");
    if d < 0. {
        return 0.;
    }
    n("target").min(n("start_cap") + n("step") * d)
}

pub async fn list_ramps(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let ramps: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(r) || jsonb_build_object('start_date', to_char(r.start_date, 'YYYY-MM-DD'), 'skip_until', to_char(r.skip_until, 'YYYY-MM-DD'))
           from outbound_ramp r where workspace_id::text = $1 order by created_at",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let today = Utc::now().date_naive();
    let mut out = vec![];
    for mut r in ramps {
        let log: Vec<Value> = sqlx::query_scalar(
            "select to_jsonb(x) from (select id, to_char(day, 'YYYY-MM-DD') as day, from_cap, to_cap, reason, undone from outbound_ramp_log where ramp_id::text = $1 order by created_at desc limit 14) x",
        )
        .bind(s(&r["id"]))
        .fetch_all(db)
        .await?;
        r["today"] = js::jnum(planned_cap(&r, today));
        r["next"] = json!(
            (1..=7)
                .map(|i| {
                    let d = today + Duration::days(i);
                    json!({ "day": iso(d), "cap": js::jnum(planned_cap(&r, d)) })
                })
                .collect::<Vec<_>>()
        );
        r["log"] = json!(log);
        out.push(r);
    }
    Ok(out)
}

pub async fn save_ramp(db: &PgPool, ws: &str, r: &Value) -> Result<Value> {
    let or = |k: &str, d: Value| if r[k].is_null() { d } else { r[k].clone() };
    let name = js::trim(&s(&r["name"])).to_owned();
    let name = if name.is_empty() {
        "Mailboxes".to_owned()
    } else {
        name
    };
    let start = or("start_date", json!(iso(Utc::now().date_naive())));
    let warm = or("warmup_days", json!(15));
    let cap = or("start_cap", json!(5));
    let step = or("step", json!(1));
    let target = or("target", json!(15));
    let most = js::to_number(&target);
    if js::to_number(&cap).is_nan() || js::to_number(&cap) < 1. || most.is_nan() {
        return say("Send at least 1 cold email a day");
    }
    if most > MAILBOX_MOST {
        return say(
            "A mailbox can send up to 2,000 emails a day (Google's own limit). Pick a smaller number",
        );
    }
    // Over what's safe is the person's call, once they've been told.
    if most > SAFE_A_DAY && !js::truthy(&r["over_ok"]) {
        return say(format!(
            "More than 30 cold emails a day from one mailbox often lands in spam. To send up to {most} anyway, confirm it"
        ));
    }
    let list = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(js::string).collect())
            .unwrap_or_default()
    };
    let int = |v: &Value| js::to_number(v) as i32;
    let skip = r["skip_until"].as_str().map(str::to_owned);
    let sql_tail = "returning to_jsonb(outbound_ramp.*) || jsonb_build_object('start_date', to_char(start_date, 'YYYY-MM-DD'), 'skip_until', to_char(skip_until, 'YYYY-MM-DD'))";
    let q = if js::truthy(&r["id"]) {
        format!(
            "update outbound_ramp set name=$3, mailboxes=$4, start_date=$5::date, warmup_days=$6, start_cap=$7, step=$8, target=$9, reserve=$10, paused=$11, skip_until=$12::date where id::text=$1 and workspace_id::text=$2 {sql_tail}"
        )
    } else {
        format!(
            "insert into outbound_ramp (workspace_id, name, mailboxes, start_date, warmup_days, start_cap, step, target, reserve, paused, skip_until) select $2::uuid,$3,$4,$5::date,$6,$7,$8,$9,$10,$11,$12::date where $1::text is null {sql_tail}"
        )
    };
    let id = js::truthy(&r["id"]).then(|| js::string(&r["id"]));
    Ok(sqlx::query_scalar(&q)
        .bind(id)
        .bind(ws)
        .bind(name)
        .bind(list(&r["mailboxes"]))
        .bind(s(&start))
        .bind(int(&warm))
        .bind(int(&cap))
        .bind(int(&step))
        .bind(int(&target))
        .bind(list(&r["reserve"]))
        .bind(js::truthy(&r["paused"]))
        .bind(skip)
        .fetch_one(db)
        .await?)
}

/// Mailbox reply rate in a window, from events (people emailed from that mailbox, how many replied).
async fn box_rate(
    db: &PgPool,
    ws: &str,
    b: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<(f64, f64)> {
    let (n, r): (i32, i32) = sqlx::query_as(
        "with s as (select distinct lower(email) e from outbound_events where workspace_id::text = $1 and kind = 'sent' and mailbox = $2 and at >= $3 and at < $4)
         select (select count(*) from s)::int, (select count(distinct lower(email)) from outbound_events where workspace_id::text = $1 and kind in ('reply','interest') and lower(email) in (select e from s))::int",
    )
    .bind(ws)
    .bind(b)
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await?;
    let n = f64::from(n);
    Ok((n, if n > 0. { f64::from(r) / n } else { 0. }))
}

/// The daily step for one workspace (or all). Returns what changed.
pub async fn ramp_tick(
    db: &PgPool,
    ws_only: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Vec<Value>> {
    let today = now.date_naive();
    let ramps: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(r) || jsonb_build_object('start_date', to_char(r.start_date, 'YYYY-MM-DD')) from outbound_ramp r
          where ($1::uuid is null or workspace_id = $1::uuid) and not paused and (skip_until is null or skip_until < $2::date)",
    )
    .bind(ws_only)
    .bind(iso(today))
    .fetch_all(db)
    .await?;
    let mut changes: Vec<Value> = vec![];
    for r in ramps {
        let ws = s(&r["workspace_id"]);
        let rid = s(&r["id"]);
        let Some(snd) = sender_for(db, &ws, "instantly").await? else {
            continue;
        };
        let current: std::collections::HashMap<String, Option<f64>> = snd
            .mailboxes()
            .await?
            .into_iter()
            .map(|m| (m.email, m.daily_limit))
            .collect();
        let planned = planned_cap(&r, today);
        let boxes: Vec<String> = r["mailboxes"]
            .as_array()
            .map(|a| a.iter().map(js::string).collect())
            .unwrap_or_default();
        let reserve: Vec<String> = r["reserve"]
            .as_array()
            .map(|a| a.iter().map(js::string).collect())
            .unwrap_or_default();
        // Step-back: if the last step up was followed by the group's reply rate halving, hold one step lower.
        let last_up: Option<(String, Option<i32>, i32)> = sqlx::query_as(
            "select to_char(day, 'YYYY-MM-DD'), from_cap, to_cap from outbound_ramp_log where ramp_id::text = $1 and reason = 'step' and not undone order by day desc limit 1",
        )
        .bind(&rid)
        .fetch_optional(db)
        .await?;
        let mut target = planned;
        let mut reason = "step";
        if let Some((up_day, Some(from_cap), _)) = last_up.as_ref().filter(|l| l.1.unwrap_or(0) > 0)
        {
            let up = NaiveDate::parse_from_str(up_day, "%Y-%m-%d")
                .unwrap_or(today)
                .and_hms_opt(0, 0, 0)
                .expect("time")
                .and_utc();
            let agg = |xs: &[(f64, f64)]| {
                let n: f64 = xs.iter().map(|x| x.0).sum();
                (
                    n,
                    if n > 0. {
                        xs.iter().map(|x| x.1 * x.0).sum::<f64>() / n
                    } else {
                        0.
                    },
                )
            };
            let mut after = vec![];
            let mut before = vec![];
            for b in &boxes {
                after.push(box_rate(db, &ws, b, up, now).await?);
                before.push(box_rate(db, &ws, b, up - Duration::days(7), up).await?);
            }
            let (an, ar) = agg(&after);
            let (bn, br) = agg(&before);
            let held: bool = sqlx::query_scalar(
                "select exists(select 1 from outbound_ramp_log where ramp_id::text = $1 and reason = 'step_back' and not undone and day >= $2::date)",
            )
            .bind(&rid)
            .bind(up_day)
            .fetch_one(db)
            .await?;
            if an >= 50. && bn >= 50. && br > 0. && ar < br / 2. {
                target = planned.min(f64::from(*from_cap));
                reason = "step_back";
                if !held {
                    sqlx::query("insert into outbound_cards (workspace_id, rule, key, title, why, next, auto, undo, status) values ($1::uuid,'ramp_back',$2,$3,$4,$5,true,$6,'done') on conflict do nothing")
                        .bind(&ws)
                        .bind(format!("{rid}:{}", iso(today)))
                        .bind(format!("{}: stepped back to {} a day", s(&r["name"]), js::num_str(target)))
                        .bind(format!("Reply rate {}% since the step up on {up_day} vs {}% before", js::to_fixed(ar * 100., 1), js::to_fixed(br * 100., 1)))
                        .bind("Held there until replies recover")
                        .bind(json!({ "kind": "ramp_undo", "ramp_id": rid, "day": iso(today) }))
                        .execute(db)
                        .await?;
                } else {
                    target = f64::from(*from_cap);
                }
            }
        }
        if target <= 0. {
            continue; // Still warming: the tool's warm-up runs, no cold cap yet.
        }
        let mut first: Option<Option<f64>> = None;
        for b in &boxes {
            if reserve.contains(b) {
                continue;
            }
            let from = current.get(b).copied().flatten();
            if from == Some(target) {
                continue;
            }
            snd.set_daily_limit(b, target).await?;
            if first.is_none() {
                first = Some(from);
            }
            changes.push(json!({ "ramp": rid, "mailbox": b, "from": from.map(js::jnum), "to": js::jnum(target), "reason": reason }));
        }
        if let Some(from) = first {
            sqlx::query("insert into outbound_ramp_log (ramp_id, day, from_cap, to_cap, reason) values ($1::uuid,$2::date,$3,$4,$5) on conflict do nothing")
                .bind(&rid)
                .bind(iso(today))
                .bind(from.map(|x| x as i32))
                .bind(target as i32)
                .bind(reason)
                .execute(db)
                .await?;
        }
    }
    Ok(changes)
}

/// Undo a step-back: back on the planned schedule from today.
pub async fn undo_step_back(db: &PgPool, ws: &str, ramp: &str) -> Result<Vec<Value>> {
    sqlx::query_scalar::<_, String>(
        "select id::text from outbound_ramp where id::text = $1 and workspace_id::text = $2",
    )
    .bind(ramp)
    .bind(ws)
    .fetch_one(db)
    .await?;
    sqlx::query("update outbound_ramp_log set undone = true where ramp_id::text = $1 and reason = 'step_back'")
        .bind(ramp)
        .execute(db)
        .await?;
    sqlx::query("update outbound_ramp_log set undone = true where ramp_id::text = $1 and reason = 'step' and day = (select max(day) from outbound_ramp_log where ramp_id::text = $1 and reason = 'step')")
        .bind(ramp)
        .execute(db)
        .await?;
    ramp_tick(db, Some(ws), Utc::now()).await
}
