//! `minute_tick` (Node: `pipeline/ops/minute.ts`). One small "is anything due?" question each minute; for each area
//! with work, its own job is added (plays, LinkedIn posts, the reply clock, booking reminders), on whichever side
//! runs that task today. Node ran the four inline inside the tick, one after another, and a slow one could make
//! the next minute's tick overlap (cleanup.md 4.1–4.2); here each runs as its own job, at most one at a time.

use gtm_jobs::{
    NewJob,
    route::{Added, enqueue},
};
use serde_json::json;
use sqlx::{PgPool, Row};

/// Reply intents that need a person (Node: `HOT` in `pipeline/outbound/replies.ts`).
pub const HOT: [&str; 6] = [
    "interested",
    "meeting",
    "more_info",
    "price",
    "wrong_person",
    "other",
];

/// Scheduled LinkedIn posts whose time has come, per company (ISO slots only), as Node's `DUE_POSTS_SQL`.
pub const DUE_POSTS_SQL: &str = r"select distinct s.company_id as id from company_state s join workspaces w on w.id::text = s.company_id
  cross join lateral jsonb_array_elements(case when jsonb_typeof(s.doc #> '{social,posts}') = 'array' then s.doc #> '{social,posts}' else '[]'::jsonb end) p
  where s.key = 'gtm' and not coalesce(w.paused, false) and p->>'state' = 'scheduled'
    and (case when p->>'slot' ~ '^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}' then (p->>'slot')::timestamptz end) <= now()";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Due {
    pub plays: bool,
    pub posts: bool,
    pub replies: bool,
    pub reminders: bool,
}

pub async fn whats_due(db: &PgPool) -> Result<Due, sqlx::Error> {
    let r = sqlx::query(&format!(
        "select
          exists(select 1 from plays where status = 'live' and next_run_at is not null and next_run_at <= now()) as plays,
          exists({DUE_POSTS_SQL}) as posts,
          exists(select 1 from outbound_replies where (status = 'open' and intent = any($1) and late_alert_at is null and received_at < now() - interval '5 minutes')
                                                  or (status = 'snoozed' and snooze_until <= current_date)) as replies,
          exists(select 1 from outbound_reminders m join outbound_bookings b on b.id = m.booking_id where m.status = 'due' and m.due_at <= now() and b.status = 'booked') as reminders"
    ))
    .bind(&HOT[..])
    .fetch_one(db)
    .await?;
    Ok(Due {
        plays: r.get("plays"),
        posts: r.get("posts"),
        replies: r.get("replies"),
        reminders: r.get("reminders"),
    })
}

/// The minute job: what's due, then one job per area with work. Returns the tasks added.
pub async fn minute_tick(db: &PgPool) -> Result<Vec<&'static str>, sqlx::Error> {
    // Posts scheduled before each one kept its author get it saved (once).
    if let Err(e) = crate::social::publish::keep_all_authors(db).await {
        eprintln!("LinkedIn authors: {e}");
    }
    let due = whats_due(db).await?;
    let mut added = vec![];
    for (on, task) in [
        (due.plays, "tick_plays"),
        (due.posts, "social_publish"),
        (due.replies, "outbound_reply_clock"),
        (due.reminders, "outbound_reminders"),
    ] {
        if on
            && enqueue(
                db,
                NewJob::new(task, json!({})).key(format!("minute:{task}")),
                true,
            )
            .await?
                != Added::Skipped
        {
            added.push(task);
        }
    }
    Ok(added)
}
