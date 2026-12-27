//! One message per person within 7 days, server side (Node `outbound/onemessage.ts`): whoever gets there first wins.

use super::Result;
use super::settings::excluded_domains;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

pub const GUARD_DAYS: i64 = 7;

fn low(xs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in xs
        .iter()
        .filter(|x| !x.is_empty())
        .map(|x| x.to_lowercase())
    {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// Drafts waiting in Review for these emails: play rows (not test runs) not sent and not skipped, touched in 7 days.
pub async fn drafts_for(
    db: &PgPool,
    ws: &str,
    emails: &[String],
    except_row: Option<&str>,
) -> Result<HashMap<String, Value>> {
    let es = low(emails);
    let mut out = HashMap::new();
    if es.is_empty() {
        return Ok(out);
    }
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "select distinct on (lower(c.value->'data'->>'email')) lower(c.value->'data'->>'email'),
                jsonb_build_object('row_id', c.row_id, 'table_id', t.id, 'play_id', r.play_id, 'play', p.name)
           from cells c join columns col on col.id = c.column_id join tables t on t.id = c.table_id
           join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id
          where t.workspace_id::text = $1 and col.kind = 'waterfall' and c.status = 'done' and lower(c.value->'data'->>'email') = any($2)
            and not r.test and c.updated_at > now() - ($3 || ' days')::interval and c.row_id is distinct from $4::uuid
            and not exists (select 1 from sends s where s.row_id = c.row_id) and not exists (select 1 from skips k where k.row_id = c.row_id)
          order by lower(c.value->'data'->>'email'), c.updated_at desc",
    )
    .bind(ws)
    .bind(&es)
    .bind(GUARD_DAYS.to_string())
    .bind(except_row)
    .fetch_all(db)
    .await?;
    out.extend(rows);
    Ok(out)
}

/// People in a reply thread in the last 7 days. Email → the reply to open.
pub async fn threads_for(
    db: &PgPool,
    ws: &str,
    emails: &[String],
    except_reply: Option<&str>,
) -> Result<HashMap<String, String>> {
    let es = low(emails);
    let mut out = HashMap::new();
    if es.is_empty() {
        return Ok(out);
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select e, id from (
           select lower(email) as e, id::text as id, received_at as at from outbound_replies where workspace_id::text = $1 and lower(email) = any($2) and coalesce(intent, '') <> 'ooo'
              and received_at > now() - ($3 || ' days')::interval and id is distinct from $4::uuid
           union all
           select lower(named_email), id::text, answered_at from outbound_replies where workspace_id::text = $1 and status = 'answered' and intent = 'wrong_person' and lower(named_email) = any($2)
              and answered_at > now() - ($3 || ' days')::interval and id is distinct from $4::uuid
         ) x order by at desc",
    )
    .bind(ws)
    .bind(&es)
    .bind(GUARD_DAYS.to_string())
    .bind(except_reply)
    .fetch_all(db)
    .await?;
    for (e, id) in rows {
        out.entry(e).or_insert(id);
    }
    Ok(out)
}

/// Before a thread answer goes to someone new (the person a "wrong person" reply named).
pub async fn taken_for_thread(
    db: &PgPool,
    ws: &str,
    email: &str,
    reply_id: Option<&str>,
) -> Result<Option<Value>> {
    let e = email.to_lowercase();
    if e.is_empty() {
        return Ok(None);
    }
    let blocked = excluded_domains(db, ws).await?;
    if blocked.contains(&e) || blocked.contains(e.split('@').nth(1).unwrap_or("")) {
        return Ok(Some(
            json!({ "kind": "never", "label": "On your never-contact list" }),
        ));
    }
    if drafts_for(db, ws, std::slice::from_ref(&e), None)
        .await?
        .contains_key(&e)
    {
        return Ok(Some(
            json!({ "kind": "review", "label": "Already drafted in Review", "href": "/outbound/review" }),
        ));
    }
    if let Some(t) = threads_for(db, ws, std::slice::from_ref(&e), reply_id)
        .await?
        .get(&e)
    {
        return Ok(Some(
            json!({ "kind": "thread", "label": "Already in this thread", "href": format!("/outbound/inbox?r={t}") }),
        ));
    }
    let sent = sqlx::query_scalar::<_, i32>(
        "select 1 from sends s join tables t on t.id = s.table_id where t.workspace_id::text = $1 and lower(s.email) = $2 and s.created_at > now() - ($3 || ' days')::interval limit 1",
    )
    .bind(ws)
    .bind(&e)
    .bind(GUARD_DAYS.to_string())
    .fetch_optional(db)
    .await?;
    Ok(sent.map(|_| json!({ "kind": "sent", "label": "Emailed in the last 7 days" })))
}
