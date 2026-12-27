//! A scheduled run missed while the app was closed or the computer slept: said once, on one Work card per
//! schedule however many runs were missed, with "Run it now". Nothing catches up by itself, and the card goes when the
//! schedule runs again.
use super::schedules::Sched;
use chrono::{DateTime, Utc};
use serde_json::json;

fn card_id(schedule: &str) -> String {
    format!("missed:{schedule}")
}

/// Put (or bring up to date) the schedule's card. `last`: the newest missed run; `n`: how many were missed.
pub async fn tell(
    c: &mut sqlx::PgConnection,
    co: &str,
    s: &Sched,
    last: DateTime<Utc>,
    n: usize,
    tz: &str,
) -> Result<(), sqlx::Error> {
    let at = jiff::Timestamp::from_millisecond(last.timestamp_millis())
        .ok()
        .and_then(|t| t.in_tz(tz).ok())
        .map(|z| z.strftime("%a %b %-d, %H:%M").to_string())
        .unwrap_or_default();
    let what = if n > 1 {
        format!("{n} runs were due while the app was closed, the last on {at}")
    } else {
        format!("It was due {at}, while the app was closed")
    };
    let price = s
        .price
        .as_deref()
        .filter(|p| !p.is_empty())
        .map(|p| format!(" · {p}"))
        .unwrap_or_default();
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, source, action, alt_action)
         values ($1::uuid, $2, $3, 'needs', $4, $5, $6::jsonb, $7::jsonb, $8, $9::jsonb, $10::jsonb)
         on conflict (company_id, id) do update set grp = 'needs', title = excluded.title, sub = excluded.sub, done_at = null,
           primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, action = excluded.action, alt_action = excluded.alt_action",
    )
    .bind(co)
    .bind(card_id(&s.id))
    .bind(&s.agent)
    .bind(format!("“{}” was missed", s.name))
    .bind(format!("{what}. Nothing ran{price}"))
    .bind(json!({ "label": "Run it now" }).to_string())
    .bind(json!({ "label": "Skip it" }).to_string())
    .bind(format!("schedule:{}", s.id))
    .bind(json!({ "kind": "action", "name": "frame.runSchedule", "body": { "id": s.id }, "say": "Started" }).to_string())
    .bind(json!({ "kind": "done", "say": "Skipped" }).to_string())
    .execute(c)
    .await
    .map(|_| ())
}

/// The schedule ran: a missed run has nothing left to ask.
pub async fn over(c: &mut sqlx::PgConnection, co: &str, schedule: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update needs_attention set grp = 'done', done_at = now(), primary_action = null, secondary_action = null, sub = 'It ran again on its schedule'
          where company_id = $1::uuid and id = $2 and grp <> 'done'",
    )
    .bind(co)
    .bind(card_id(schedule))
    .execute(c)
    .await
    .map(|_| ())
}
