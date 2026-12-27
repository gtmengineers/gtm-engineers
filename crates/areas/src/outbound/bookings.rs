//! Booked meetings, reminders and show rate (Node `outbound/bookings.ts`). Bookings arrive by Calendly / Cal.com
//! webhook or by hand; reminders go out at 24 h, 4 h, 1 h and 10 min in the same email thread from the same mailbox.
//! A cancel removes them.

use super::goes::fail_of;
use super::sender::{Reply, sender_for};
use super::{Result, s, say};
use crate::toolkit::js;
use chrono::{DateTime, Duration, Utc};
use gtm_db::effects::{self, Act, Key, Who};
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// One reminder email: `{booking}:{kind}`, for one start time.
pub const REMINDER: &str = "outbound.reminder";

pub const REMINDERS: [(&str, i64); 5] = [
    ("confirm", 0),
    ("24h", 24 * 60),
    ("4h", 4 * 60),
    ("1h", 60),
    ("10m", 10),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookingIn {
    pub external_id: String,
    pub email: String,
    pub name: Option<String>,
    pub starts_at: String,
    pub cancelled: bool,
    pub company: Option<String>,
}
impl BookingIn {
    pub fn json(&self) -> Value {
        json!({ "externalId": self.external_id, "email": self.email, "name": self.name, "startsAt": self.starts_at, "cancelled": self.cancelled, "company": self.company })
    }
}

static COMPANY_Q: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(company|organi[sz]ation|business|employer|workplace)\b").expect("re")
});
fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// The company the person typed on the booking form: Calendly's questions, Cal.com's responses.
fn company_of(p: &Value) -> Option<String> {
    for qa in p["questions_and_answers"].as_array().into_iter().flatten() {
        let a = js::trim(&sv(&qa["answer"])).to_owned();
        if COMPANY_Q.is_match(&sv(&qa["question"])) && !a.is_empty() {
            return Some(js::slice(&a, 120));
        }
    }
    for (k, v) in p["responses"].as_object().into_iter().flatten() {
        let val = if v.is_object() { &v["value"] } else { v };
        let txt = js::trim(&sv(val)).to_owned();
        if COMPANY_Q.is_match(&format!("{k} {}", sv(&v["label"]))) && !txt.is_empty() {
            return Some(js::slice(&txt, 120));
        }
    }
    None
}

/// Calendly (invitee.created / invitee.canceled) or Cal.com (BOOKING_CREATED / BOOKING_CANCELLED) into one shape.
pub fn parse_booking(body: &Value) -> Option<(&'static str, BookingIn)> {
    let opt = |v: &Value| (!v.is_null()).then(|| js::string(v));
    if js::truthy(&body["event"]) && js::truthy(&body["payload"]["email"]) {
        let p = &body["payload"];
        let ext = [&p["uri"], &p["event"], &p["email"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map(sv)
            .unwrap_or_default();
        let start = if !p["scheduled_event"]["start_time"].is_null() {
            sv(&p["scheduled_event"]["start_time"])
        } else {
            sv(&p["event_start_time"])
        };
        return Some((
            "calendly",
            BookingIn {
                external_id: ext,
                email: sv(&p["email"]).to_lowercase(),
                name: opt(&p["name"]),
                starts_at: start,
                cancelled: sv(&body["event"]).to_lowercase().contains("cancel"),
                company: company_of(p),
            },
        ));
    }
    if js::truthy(&body["triggerEvent"]) && js::truthy(&body["payload"]) {
        let p = &body["payload"];
        let a = &p["attendees"][0];
        let ext = if p["uid"].is_null() {
            sv(&p["bookingId"])
        } else {
            sv(&p["uid"])
        };
        return Some((
            "cal",
            BookingIn {
                external_id: ext,
                email: sv(&a["email"]).to_lowercase(),
                name: opt(&a["name"]),
                starts_at: sv(&p["startTime"]),
                cancelled: sv(&body["triggerEvent"]).to_uppercase().contains("CANCEL"),
                company: company_of(p),
            },
        ));
    }
    None
}

fn parse_at(s: &str) -> Option<DateTime<Utc>> {
    js::parse_date(s).and_then(|ms| DateTime::from_timestamp_millis(ms as i64))
}

pub async fn record_booking(
    db: &PgPool,
    ws: &str,
    source: &str,
    b: &BookingIn,
) -> Result<Option<Value>> {
    let existing: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(b) from outbound_bookings b where workspace_id::text = $1 and source = $2 and external_id = $3",
    )
    .bind(ws)
    .bind(source)
    .bind(&b.external_id)
    .fetch_optional(db)
    .await?;
    if b.cancelled {
        let Some(mut ex) = existing else {
            return Ok(None);
        };
        let id = s(&ex["id"]);
        sqlx::query("update outbound_bookings set status = 'cancelled' where id::text = $1")
            .bind(&id)
            .execute(db)
            .await?;
        sqlx::query("update outbound_reminders set status = 'cancelled' where booking_id::text = $1 and status = 'due'")
            .bind(&id)
            .execute(db)
            .await?;
        ex["status"] = json!("cancelled");
        return Ok(Some(ex));
    }
    let Some(start) = parse_at(&b.starts_at).filter(|_| b.email.contains('@')) else {
        return say("A booking needs an email and a start time");
    };
    let reply: Option<String> = sqlx::query_scalar(
        "select id::text from outbound_replies where workspace_id::text = $1 and lower(email) = $2 order by received_at desc limit 1",
    )
    .bind(ws)
    .bind(b.email.to_lowercase())
    .fetch_optional(db)
    .await?;
    let row: Value = sqlx::query_scalar(
        "insert into outbound_bookings (workspace_id, source, external_id, email, name, starts_at, reply_id, company) values ($1::uuid,$2,$3,$4,$5,$6,$7::uuid,$8)
         on conflict (workspace_id, source, external_id) do update set starts_at = excluded.starts_at, status = 'booked', company = coalesce(excluded.company, outbound_bookings.company) returning to_jsonb(outbound_bookings.*)",
    )
    .bind(ws)
    .bind(source)
    .bind(&b.external_id)
    .bind(b.email.to_lowercase())
    .bind(&b.name)
    .bind(start)
    .bind(&reply)
    .bind(&b.company)
    .fetch_one(db)
    .await?;
    let id = s(&row["id"]);
    // Rescheduled: the reminders move with it.
    sqlx::query("delete from outbound_reminders where booking_id::text = $1 and status <> 'sent'")
        .bind(&id)
        .execute(db)
        .await?;
    let now = Utc::now();
    for (kind, before) in REMINDERS {
        let due = if kind == "confirm" {
            now
        } else {
            start - Duration::minutes(before)
        };
        if kind != "confirm" && due < now {
            continue;
        }
        sqlx::query("insert into outbound_reminders (booking_id, kind, due_at) values ($1::uuid,$2,$3) on conflict (booking_id, kind) do nothing")
            .bind(&id)
            .bind(kind)
            .bind(due)
            .execute(db)
            .await?;
    }
    if super::settings::is_connected(db, ws, "slack").await? {
        let t = super::rules::get_thresholds(db, ws).await?;
        let who = if row["name"].is_null() {
            s(&row["email"])
        } else {
            s(&row["name"])
        };
        super::replies::slack_once(
            db,
            ws,
            "outbound.slack.booking",
            &id,
            &start.to_rfc3339(),
            &s(&t["alert_channel"]),
            &format!("*Meeting booked* · {who} · {}", when(start)),
        )
        .await?;
    }
    if let Some(r) = reply {
        sqlx::query("update outbound_replies set intent = 'meeting', status = case when status = 'open' then 'answered' else status end where id::text = $1")
            .bind(r)
            .execute(db)
            .await?;
    }
    Ok(Some(row))
}

/// "Thu, Dec 19, 3:00 PM UTC".
pub fn when(d: DateTime<Utc>) -> String {
    format!("{} UTC", d.format("%a, %b %-d, %-I:%M %p"))
}

pub fn reminder_text(
    kind: &str,
    name: Option<&str>,
    starts: DateTime<Utc>,
    video: Option<&str>,
) -> String {
    let n = name.unwrap_or("").split(js::is_ws).next().unwrap_or("");
    let hi = if n.is_empty() {
        String::new()
    } else {
        format!("Hi {n}, ")
    };
    match kind {
        "confirm" => format!(
            "{hi}you're booked for {}. {}",
            when(starts),
            match video.filter(|v| !v.is_empty()) {
                Some(v) => format!("Here's a 60-second intro before we talk: {v}"),
                None => "Looking forward to it.".into(),
            }
        ),
        "24h" => format!(
            "{hi}a reminder that we're meeting tomorrow, {}.",
            when(starts)
        ),
        "4h" => format!("{hi}see you later today, {}.", when(starts)),
        "1h" => format!("{hi}we're on in an hour."),
        _ => format!("{hi}starting in 10 minutes. Same link as the invite."),
    }
}

type Due = (
    String,
    String,
    String,
    String,
    Option<String>,
    DateTime<Utc>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// Every minute: reminders that are due go out in the reply thread (skipped when there's no thread to answer).
pub async fn reminders_tick(db: &PgPool, now: DateTime<Utc>) -> Result<Value> {
    let due: Vec<Due> = sqlx::query_as(
        "select m.id::text, m.booking_id::text, m.kind, b.workspace_id::text, b.name, b.starts_at, r.external_id, r.mailbox, r.subject, r.app
           from outbound_reminders m join outbound_bookings b on b.id = m.booking_id left join outbound_replies r on r.id = b.reply_id
          where m.status = 'due' and m.due_at <= $1 and b.status = 'booked' order by m.due_at limit 200",
    )
    .bind(now)
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for (id, booking, kind, ws, name, starts, ext, mailbox, subject, app) in due {
        let Some(ext) = ext else {
            sqlx::query("update outbound_reminders set status = 'skipped' where id::text = $1")
                .bind(&id)
                .execute(db)
                .await?;
            continue;
        };
        let r = async {
            let Some(snd) = sender_for(db, &ws, app.as_deref().unwrap_or("instantly")).await? else {
                return Ok::<bool, super::Error>(false);
            };
            let ctx = super::icps::get_context(db, &ws).await?;
            let video = ctx["intro_video"].as_str().map(str::to_owned);
            let subj = subject.clone().unwrap_or_default();
            let subject = if subj.to_lowercase().starts_with("re:") {
                subj
            } else {
                format!("Re: {subj}")
            };
            let mail = Reply {
                reply_to: ext.clone(),
                mailbox: mailbox.clone().unwrap_or_default(),
                subject,
                text: reminder_text(&kind, name.as_deref(), starts, video.as_deref()),
                ..Default::default()
            };
            let a = effects::act(
                db,
                &Key::new(&ws, REMINDER, format!("{booking}:{kind}"), starts.to_rfc3339()),
                &Who::rule("booking.reminders"),
                &format!("Meeting reminder to {}", name.as_deref().unwrap_or("a guest")),
                &json!({ "text": mail.text }),
                |_| async {
                    let mid = snd.reply(&mail).await.map_err(|e| fail_of(&e))?;
                    Ok((mid.clone(), json!({ "id": mid })))
                },
            )
            .await?;
            let state = match &a {
                Act::Did(..) | Act::Already(_) => "sent",
                // Unsure: a person checks it in Work; it is never sent again on its own.
                Act::Uncertain(_) => "unknown",
                Act::Busy | Act::Refused(_) => return Ok(false),
            };
            sqlx::query("update outbound_reminders set status = $2, sent_at = case when $2 = 'sent' then now() end where id::text = $1")
                .bind(&id)
                .bind(state)
                .execute(db)
                .await?;
            Ok(state == "sent")
        }
        .await;
        if let Ok(true) = r {
            sent += 1;
        }
    }
    Ok(json!({ "sent": sent }))
}

pub async fn list_bookings(db: &PgPool, ws: &str) -> Result<Value> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select b.id, b.source, b.email, b.name, b.starts_at, b.status,
                coalesce(json_agg(json_build_object('kind', m.kind, 'due_at', m.due_at, 'status', m.status) order by m.due_at) filter (where m.id is not null), '[]') as reminders
           from outbound_bookings b left join outbound_reminders m on m.booking_id = b.id where b.workspace_id::text = $1 group by b.id order by b.starts_at desc limit 200) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let (rate, showed, no_show) = show_rate(db, ws).await?;
    Ok(
        json!({ "bookings": rows, "show_rate": { "rate": rate.map(super::n), "showed": showed, "no_show": no_show } }),
    )
}

pub async fn cancel_booking(db: &PgPool, ws: &str, id: &str) -> Result<Option<Value>> {
    let (source, ext): (String, String) = sqlx::query_as(
        "select source, external_id from outbound_bookings where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_one(db)
    .await?;
    record_booking(
        db,
        ws,
        &source,
        &BookingIn {
            external_id: ext,
            email: "-".into(),
            starts_at: Utc::now().to_rfc3339(),
            cancelled: true,
            ..Default::default()
        },
    )
    .await
}

pub async fn mark_show(db: &PgPool, ws: &str, id: &str, showed: bool) -> Result<()> {
    sqlx::query("update outbound_bookings set status = $3 where id::text = $1 and workspace_id::text = $2 and status <> 'cancelled'")
        .bind(id)
        .bind(ws)
        .bind(if showed { "showed" } else { "no_show" })
        .execute(db)
        .await?;
    Ok(())
}

/// Showed / (showed + no-show), or None before any meeting is marked.
pub async fn show_rate(db: &PgPool, ws: &str) -> Result<(Option<f64>, i64, i64)> {
    let (s, n): (i32, i32) = sqlx::query_as(
        "select count(*) filter (where status = 'showed')::int, count(*) filter (where status = 'no_show')::int from outbound_bookings where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_one(db)
    .await?;
    let (s, n) = (i64::from(s), i64::from(n));
    Ok(((s + n > 0).then(|| s as f64 / (s + n) as f64), s, n))
}
