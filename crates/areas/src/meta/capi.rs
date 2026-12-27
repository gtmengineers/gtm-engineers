//! CRM results sent back to Meta (Node `pipeline/meta/capi.ts`). When a HubSpot contact reaches a stage the company
//! maps (MQL → Lead, SQL → Schedule, customer → Purchase by default), Meta's Conversions API gets that event for the
//! company's Pixel, email hashed (SHA-256, never in the clear), once per contact and stage; a failed send is tried
//! again next run. Only stage changes synced in the last 7 days (Meta's window).

use super::publish::{Meta, MetaError, Result};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const EVENTS: [&str; 6] = [
    "Lead",
    "Schedule",
    "Purchase",
    "CompleteRegistration",
    "SubmitApplication",
    "Contact",
];

fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.trim().to_lowercase().as_bytes()))
}

pub async fn settings(m: &Meta, company: &str) -> Result<Value> {
    let r: Option<(bool, Value, Option<String>, Option<String>)> = sqlx::query_as(
        "select capi_enabled, capi_map, pixel_id, pixel_name from meta_access where company_id::text = $1",
    )
    .bind(company)
    .fetch_optional(&m.db)
    .await?;
    Ok(match r {
        None => Value::Null,
        Some((enabled, map, id, name)) => json!({
            "enabled": enabled, "map": map,
            "pixel": id.map(|id| json!({ "id": id, "name": name })),
        }),
    })
}

fn stage_ok(k: &str) -> bool {
    (3..=40).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_lowercase())
}

pub async fn set_settings(
    m: &Meta,
    company: &str,
    enabled: Option<bool>,
    map: Option<&Value>,
) -> Result<Value> {
    let cur = settings(m, company).await?;
    if cur.is_null() {
        return Err(MetaError::say("Connect Meta Ads first"));
    }
    if enabled == Some(true) && cur["pixel"].is_null() {
        return Err(MetaError::say(
            "Pick your Pixel in Connections → Publish ads first",
        ));
    }
    let map = match map.and_then(Value::as_object) {
        Some(o) => Value::Object(
            o.iter()
                .filter(|(k, v)| stage_ok(k) && v.as_str().is_some_and(|v| EVENTS.contains(&v)))
                .take(8)
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Map<_, _>>(),
        ),
        None => cur["map"].clone(),
    };
    sqlx::query(
        "update meta_access set capi_enabled = $2, capi_map = $3 where company_id::text = $1",
    )
    .bind(company)
    .bind(enabled.unwrap_or(cur["enabled"].as_bool().unwrap_or(false)))
    .bind(&map)
    .execute(&m.db)
    .await?;
    settings(m, company).await
}

struct Row {
    id: String,
    email: String,
    stage: String,
    at: Option<String>,
    first: Option<String>,
    last: Option<String>,
}

/// Send what's new for one company: (sent, failed).
pub async fn send(m: &Meta, company: &str, now: i64) -> Result<(usize, usize)> {
    let s = settings(m, company).await?;
    let pixel = s["pixel"]["id"].as_str().unwrap_or("").to_owned();
    if s["enabled"] != true || pixel.is_empty() {
        return Ok((0, 0));
    }
    let map = s["map"].as_object().cloned().unwrap_or_default();
    let stages: Vec<String> = map.keys().cloned().collect();
    if stages.is_empty() {
        return Ok((0, 0));
    }
    type T = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<T> = sqlx::query_as(
        "select r.external_id as id, r.data->'properties'->>'email' as email, r.data->'properties'->>'lifecyclestage' as stage,
           coalesce(r.data->'properties'->>'lastmodifieddate', r.data->>'updatedAt') as at, r.data->'properties'->>'firstname' as first, r.data->'properties'->>'lastname' as last
         from wh.raw r where r.company_id::text = $1 and r.source = 'hubspot' and r.object = 'contact' and r.data->'properties'->>'lifecyclestage' = any($2::text[])
           and coalesce(r.data->'properties'->>'email', '') <> '' and r.synced_at > now() - interval '7 days'
           and not exists (select 1 from conversion_events e where e.company_id = r.company_id and e.platform = 'meta' and e.status = 'sent' and e.event_id = 'hubspot:' || r.external_id || ':' || (r.data->'properties'->>'lifecyclestage'))
         limit 500",
    )
    .bind(company)
    .bind(&stages)
    .fetch_all(&m.db)
    .await?;
    let rows: Vec<Row> = rows
        .into_iter()
        .map(|(id, email, stage, at, first, last)| Row {
            id,
            email,
            stage,
            at,
            first,
            last,
        })
        .collect();
    if rows.is_empty() {
        return Ok((0, 0));
    }
    let events: Vec<(String, Value)> = rows
        .iter()
        .map(|r| {
            let when = r
                .at
                .as_deref()
                .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
                .map_or(now, |d| d.timestamp());
            let t = now.min((now - 7 * 86400 + 60).max(when));
            let mut user = json!({ "em": [sha(&r.email)] });
            if let Some(f) = r.first.as_deref().filter(|f| !f.is_empty()) {
                user["fn"] = json!([sha(f)]);
            }
            if let Some(l) = r.last.as_deref().filter(|l| !l.is_empty()) {
                user["ln"] = json!([sha(l)]);
            }
            user["external_id"] = json!([sha(&format!("hubspot:{}", r.id))]);
            (
                format!("hubspot:{}", r.id),
                json!({ "event_name": map.get(&r.stage).cloned().unwrap_or_default(), "event_time": t, "event_id": format!("hubspot:{}:{}", r.id, r.stage),
                        "action_source": "system_generated", "user_data": user }),
            )
        })
        .collect();
    let (mut sent, mut failed) = (0, 0);
    for batch in events.chunks(100) {
        let data = Value::Array(batch.iter().map(|b| b.1.clone()).collect());
        let res = m
            .call(
                company,
                "POST",
                &format!("{pixel}/events"),
                &[("data", data)],
            )
            .await;
        let err = res
            .as_ref()
            .err()
            .map(|e| e.message.chars().take(300).collect::<String>());
        for (contact, e) in batch {
            sqlx::query(
                "insert into conversion_events (company_id, platform, event_id, event_name, contact_ref, event_time, status, error)
                 values ($1::uuid,'meta',$2,$3,$4,to_timestamp($5),$6,$7)
                 on conflict (company_id, platform, event_id) do update set status = excluded.status, error = excluded.error, sent_at = now()",
            )
            .bind(company)
            .bind(e["event_id"].as_str())
            .bind(e["event_name"].as_str())
            .bind(contact)
            .bind(e["event_time"].as_i64().unwrap_or(now) as f64)
            .bind(if err.is_some() { "failed" } else { "sent" })
            .bind(&err)
            .execute(&m.db)
            .await?;
        }
        if err.is_some() {
            failed += batch.len();
        } else {
            sent += batch.len();
        }
    }
    Ok((sent, failed))
}

pub async fn recent(m: &Meta, company: &str, limit: i64) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        r#"select jsonb_build_object('event_name', event_name, 'contact_ref', contact_ref, 'event_time', to_char(event_time at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'), 'status', status, 'error', error,
             'sent_at', to_char(sent_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))
           from conversion_events where company_id::text = $1 and platform = 'meta' order by sent_at desc limit $2"#,
    )
    .bind(company)
    .bind(limit)
    .fetch_all(&m.db)
    .await?)
}

/// The worker's job (every 10 minutes): events sent across companies.
pub async fn tick(m: &Meta) -> Result<usize> {
    let cos: Vec<String> = sqlx::query_scalar(
        "select company_id::text from meta_access where capi_enabled and status = 'ok' and pixel_id is not null",
    )
    .fetch_all(&m.db)
    .await?;
    let now = chrono::Utc::now().timestamp();
    let mut k = 0;
    for c in cos {
        k += send(m, &c, now).await.map(|r| r.0).unwrap_or(0);
    }
    Ok(k)
}
