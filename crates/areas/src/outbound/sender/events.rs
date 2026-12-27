//! Events from the customer's sending tool (Node `sender/events.ts`): every send, reply, bounce, auto-reply and
//! opt-out, by webhook first and a 15-minute poll of the tool's own delivery log as backup. Both paths give the same
//! event id, so nothing counts twice. An opt-out goes straight onto the never-contact list.

use super::{SenderEvent, sender_for};
use crate::outbound::Result;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A date as Node's `new Date(s)` reads it, else now.
fn safe_date(s: &str) -> chrono::DateTime<chrono::Utc> {
    crate::toolkit::js::parse_date(s)
        .and_then(|ms| chrono::DateTime::from_timestamp_millis(ms as i64))
        .unwrap_or_else(chrono::Utc::now)
}

pub async fn record_events(
    db: &PgPool,
    ws: &str,
    app: &str,
    events: &[SenderEvent],
) -> Result<usize> {
    let mut added = 0;
    let mut opt_outs: Vec<Value> = vec![];
    for e in events {
        let send: Option<String> = match &e.email {
            Some(em) if !em.is_empty() => sqlx::query_scalar(
                "select s.id::text from sends s join tables t on t.id = s.table_id
                  where t.workspace_id::text = $1 and s.app = $2 and lower(s.email) = $3 and ($4::text is null or s.campaign_id = $4)
                  order by s.created_at desc limit 1",
            )
            .bind(ws)
            .bind(app)
            .bind(em)
            .bind(&e.campaign_id)
            .fetch_optional(db)
            .await?,
            _ => None,
        };
        let r: Option<String> = sqlx::query_scalar(
            "insert into outbound_events (workspace_id, app, external_id, kind, campaign_id, email, mailbox, step, variant, send_id, at, payload)
             values ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10::uuid, $11, $12)
             on conflict (workspace_id, app, external_id) where external_id is not null do nothing returning id::text",
        )
        .bind(ws)
        .bind(app)
        .bind(&e.external_id)
        .bind(&e.kind)
        .bind(&e.campaign_id)
        .bind(&e.email)
        .bind(&e.mailbox)
        .bind(e.step.map(|x| x as i32))
        .bind(e.variant.map(|x| x as i32))
        .bind(send)
        .bind(safe_date(&e.at))
        .bind(&e.payload)
        .fetch_optional(db)
        .await?;
        if r.is_some() {
            added += 1;
            if e.kind == "opt_out"
                && let Some(em) = e.email.as_ref().filter(|x| !x.is_empty())
            {
                opt_outs.push(json!(em));
            }
        }
    }
    if !opt_outs.is_empty() {
        crate::outbound::settings::add_do_not_contact(db, ws, &opt_outs).await?;
    }
    if added > 0 {
        // Replies go to the inbox; every batch runs the rules.
        let leads: Vec<String> = events
            .iter()
            .filter(|e| {
                matches!(
                    e.kind.as_str(),
                    "reply" | "interest" | "auto_reply" | "opt_out"
                )
            })
            .filter_map(|e| e.email.clone().filter(|x| !x.is_empty()))
            .collect();
        if events.iter().any(|e| {
            matches!(
                e.kind.as_str(),
                "reply" | "interest" | "auto_reply" | "opt_out"
            )
        }) && let Err(e) =
            Box::pin(crate::outbound::replies::intake(db, ws, app, &leads, None)).await
        {
            eprintln!("reply intake {e}");
        }
        if let Err(e) = Box::pin(crate::outbound::rules::evaluate(db, ws, chrono::Utc::now())).await
        {
            eprintln!("rules {e}");
        }
    }
    Ok(added)
}

/// Backup poll: the last two days of the tool's delivery log, for every workspace with a connected key.
pub async fn poll_sender_events(db: &PgPool) -> Result<Value> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select workspace_id::text from client_secrets where name = 'INSTANTLY_API_KEY'",
    )
    .fetch_all(db)
    .await?;
    let since = (chrono::Utc::now() - chrono::Duration::days(2))
        .format("%Y-%m-%d")
        .to_string();
    let mut added = 0;
    for ws in &rows {
        let r = async {
            let Some(s) = sender_for(db, ws, "instantly").await? else {
                return Ok(0);
            };
            let ev = s.recent_events(&since).await?;
            record_events(db, ws, "instantly", &ev).await
        }
        .await;
        match r {
            Ok(n) => added += n,
            Err(e) => {
                let msg = crate::toolkit::js::slice(&e.to_string(), 200);
                sqlx::query("update connections set last_error = $3, last_checked_at = now() where company_id::text = $1 and tool_key = $2")
                    .bind(ws)
                    .bind("instantly")
                    .bind(msg)
                    .execute(db)
                    .await?;
            }
        }
    }
    Ok(json!({ "workspaces": rows.len(), "added": added }))
}
