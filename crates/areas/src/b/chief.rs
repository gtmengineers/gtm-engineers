//! Chief of staff's views (the app's `pipeline/views/chief.ts`): Work (`wh_mart.work`), each agent's row, the morning
//! briefing, the weekly review, team chats and their older messages, and the person's own asks.
use super::{CompanySession, R, ViewQuery, hash_of, iso, js_ms, now_iso, same_or};
use crate::toolkit::js;
use chrono::{DateTime, Timelike, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

pub const AGENT_KEYS: [&str; 9] = [
    "chief",
    "search",
    "abm",
    "outbound",
    "linkedin",
    "newsletter",
    "creatives",
    "pr",
    "ads",
];
fn key_of(a: Option<&str>) -> &str {
    a.filter(|a| AGENT_KEYS.contains(a)).unwrap_or("chief")
}
/// A JSON value JavaScript counts as true.
fn truthy(v: &Value) -> bool {
    js::truthy(v)
}
/// `x ?? y` on JSON: missing or null falls through.
fn nn(v: &Value) -> Option<&Value> {
    (!v.is_null()).then_some(v)
}

/* ------------------------------------------------------------------ Work */

/// Needs-you first, then the rest newest first, at most 400 (the app's `workRows`).
pub async fn work_rows(db: &PgPool, company: &str) -> R<Vec<Value>> {
    let mut c = crate::wh::store::wall(db, company).await?;
    let rows = sqlx::query("select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, progress, at from wh_mart.work order by case grp when 'needs' then 0 when 'running' then 1 when 'waiting' then 2 when 'scheduled' then 3 else 4 end, at desc limit 400")
        .fetch_all(&mut *c)
        .await?;
    c.commit().await?;
    let order = |g: &str| match g {
        "needs" => 0.0,
        "running" => 1.0,
        "waiting" => 2.0,
        "scheduled" => 3.0,
        "done" => 4.0,
        _ => f64::NAN,
    };
    let urgent = |u: &Option<String>| match u.as_deref() {
        None | Some("") => 9.0,
        Some("stopped") => 0.0,
        Some("money") => 1.0,
        Some("reply") => 2.0,
        _ => f64::NAN,
    };
    struct W {
        grp: String,
        urgent: Option<String>,
        at: i64,
        out: Value,
    }
    let mut w: Vec<W> = rows
        .iter()
        .map(|r| {
            let grp: String = r.get("grp");
            let urg: Option<String> = r.get("urgent");
            let agent: String = r.get("agent");
            let mut m = Map::new();
            m.insert("id".into(), json!(r.get::<String, _>("id")));
            m.insert("agent".into(), json!(key_of(Some(&agent))));
            m.insert("group".into(), json!(grp));
            m.insert("title".into(), json!(r.get::<String, _>("title")));
            m.insert(
                "sub".into(),
                json!(r.get::<Option<String>, _>("sub").unwrap_or_default()),
            );
            if let Some(u) = urg.as_ref().filter(|u| !u.is_empty()) {
                m.insert("urgent".into(), json!(u));
            }
            for (col, k) in [
                ("primary_action", "primary"),
                ("secondary_action", "secondary"),
            ] {
                let v: Option<Value> = r.get(col);
                if let Some(v) = v.filter(truthy) {
                    m.insert(k.into(), v);
                }
            }
            for k in ["who", "progress"] {
                if let Some(v) = r.get::<Option<String>, _>(k).filter(|v| !v.is_empty()) {
                    m.insert(k.into(), json!(v));
                }
            }
            W {
                grp,
                urgent: urg,
                at: js_ms(r.get::<DateTime<Utc>, _>("at")),
                out: Value::Object(m),
            }
        })
        .collect();
    // JavaScript's sort (stable; a comparison that isn't a number counts as equal).
    w.sort_by(|a, b| {
        let d = order(&a.grp) - order(&b.grp);
        let d = if d.is_nan() || d == 0.0 {
            urgent(&a.urgent) - urgent(&b.urgent)
        } else {
            d
        };
        let d = if d.is_nan() || d == 0.0 {
            (b.at - a.at) as f64
        } else {
            d
        };
        d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
    let rows = w.into_iter().map(|x| x.out).collect();
    // What each item is, what to do, the right face, its chat; older versions folded under the newest.
    Ok(super::work_shape::shape(db, company, rows).await)
}

pub async fn work(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let w = work_rows(db, company).await?;
    let n = |g: &str| w.iter().filter(|x| x["group"] == json!(g)).count();
    let needs = n("needs");
    Ok(same_or(
        q.since,
        json!({
            "version": hash_of(&Value::Array(w.clone())),
            "summary": { "needs": needs, "running": n("running"), "waiting": n("waiting"), "scheduled": n("scheduled"), "done": n("done"), "total": w.len(), "label": if needs > 0 { format!("Work · {needs}") } else { "Work".into() } },
            "rows": w.iter().take(200).collect::<Vec<_>>(),
            "nextCursor": null,
            "updatedAt": now_iso(),
        }),
    ))
}

/* ------------------------------------------------------------------ ABM's row (lib/abm-needs.ts) */

pub(crate) fn count_line(k: usize, one: &str) -> String {
    format!(
        "{} {}",
        js::locale(k as f64),
        if k == 1 {
            one.to_owned()
        } else {
            format!("{one}s")
        }
    )
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
const DAY: f64 = 864e5;
pub(crate) fn is_stuck(a: &Value) -> bool {
    let stage = a["stage"].as_str().unwrap_or("");
    if stage != "aware" && stage != "interested" {
        return false;
    }
    let now = Utc::now().timestamp_millis() as f64;
    let entered = arr(&a["history"]).last().and_then(|h| nn(&h["at"]));
    let at = match entered {
        Some(v) => js::parse_date(&js::string(v)).unwrap_or(f64::NAN),
        None => now,
    };
    let days = ((now - at) / DAY).floor().max(0.0);
    // Math.max(0, NaN) is NaN, and NaN >= 30 is false.
    !days.is_nan() && days >= 30.0
}
/// `abmRow`: ABM set up or not, how many things need a person, how many are running, the first line.
pub fn abm_row(s: Option<&Value>) -> (usize, usize, String) {
    let Some(s) = s.filter(|s| truthy(&s["setup"]["done"])) else {
        let later = s.is_some_and(|s| s["setup"]["step"].as_f64().is_some_and(|x| x > 1.0));
        return (
            0,
            0,
            if later {
                "Finish setting up ABM"
            } else {
                "Set up ABM"
            }
            .into(),
        );
    };
    let accounts = arr(&s["accounts"]);
    let asks = arr(&s["asks"]);
    let mut needs: Vec<String> = vec![];
    let hand = accounts
        .iter()
        .filter(|a| {
            truthy(&a["handoff"])
                && !truthy(&a["handoff"]["accepted"])
                && !truthy(&a["handoff"]["notNow"])
        })
        .count();
    if hand > 0 {
        needs.push(format!("{} waiting", count_line(hand, "hand-off")));
    }
    let drafts = asks
        .iter()
        .filter(|k| k["status"] == json!("waiting"))
        .count();
    if drafts > 0 {
        needs.push(format!("{} to review", count_line(drafts, "draft")));
    }
    let ads = arr(&s["creatives"])
        .iter()
        .filter(|c| c["status"] == json!("waiting"))
        .count();
    if ads > 0 {
        needs.push(format!("{} to approve", count_line(ads, "ad")));
    }
    if !accounts.is_empty() && !truthy(&s["plan"]["signed"]["marketing"]) {
        needs.push("The plan isn't signed".into());
    }
    let stuck = accounts.iter().filter(|a| is_stuck(a)).count();
    if stuck > 0 {
        needs.push(format!("{} stuck", count_line(stuck, "account")));
    }
    if accounts.is_empty() {
        needs.push("No target accounts yet".into());
    }
    let people = accounts
        .iter()
        .filter(|a| truthy(&a["peopleAsked"]))
        .count();
    let checks = accounts.iter().filter(|a| truthy(&a["checkAsked"])).count();
    let writing = asks
        .iter()
        .filter(|k| k["status"] == json!("writing"))
        .count();
    let running: Vec<String> = [
        if truthy(&s["sync"]["fitsAsked"]) {
            "Finding companies that fit your ICPs".to_owned()
        } else {
            String::new()
        },
        if people > 0 {
            format!("Finding people at {}", count_line(people, "account"))
        } else {
            String::new()
        },
        if checks > 0 {
            format!("Research on {}", count_line(checks, "account"))
        } else {
            String::new()
        },
        if writing > 0 {
            format!("{} being written by your AI", count_line(writing, "draft"))
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect();
    let line = needs
        .first()
        .or(running.first())
        .cloned()
        .unwrap_or_else(|| format!("{} · up to date", count_line(accounts.len(), "account")));
    (needs.len(), running.len(), line)
}

/// Each agent's row: its own status (records of kind agent_status) plus needs-you and running from Work.
pub async fn agents(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let w = work_rows(db, company).await?;
    let own: Vec<(String, Value)> = sqlx::query(
        "select key, doc from wh.records where company_id = $1::uuid and kind = 'agent_status'",
    )
    .bind(company)
    .fetch_all(db)
    .await?
    .iter()
    .map(|r| (r.get("key"), r.get("doc")))
    .collect();
    let abm = if super::frame_company::own_abm(db, company).await? {
        let (doc, version) = crate::abm_flow::store::load(db, company)
            .await
            .map_err(|e| super::Error::Other(e.to_string()))?;
        Some(abm_row((version != 0).then_some(&doc)))
    } else {
        None
    };
    let rows: Vec<Value> = AGENT_KEYS
        .iter()
        .map(|k| {
            // The last value of a key wins; the key keeps its first place (JavaScript's spread).
            let d = own
                .iter()
                .rev()
                .find(|(x, _)| x == k)
                .map(|(_, d)| d.clone())
                .unwrap_or(json!({}));
            let mut m = Map::new();
            m.insert("key".into(), json!(k));
            if let Some(o) = d.as_object() {
                for (a, b) in o {
                    m.insert(a.clone(), b.clone());
                }
            }
            m.insert("own".into(), d.clone());
            if truthy(&d["off"]) {
                return Value::Object(m);
            }
            if let (true, Some((needs, running, line))) = (*k == "abm", &abm) {
                m.insert("needs".into(), json!(needs));
                m.insert("running".into(), json!(running));
                m.insert("line".into(), json!(line));
                return Value::Object(m);
            }
            let mine = |g: &'static str| {
                w.iter()
                    .filter(move |x| x["agent"] == json!(k) && x["group"] == json!(g))
            };
            let line = mine("needs")
                .next()
                .and_then(|x| nn(&x["title"]))
                .or_else(|| nn(&d["waiting"]))
                .or_else(|| nn(&d["last"]))
                .or_else(|| mine("done").next().and_then(|x| nn(&x["title"])))
                .cloned()
                .unwrap_or(json!("Up to date"));
            m.insert("needs".into(), json!(mine("needs").count()));
            m.insert(
                "running".into(),
                nn(&d["running"])
                    .cloned()
                    .unwrap_or(json!(mine("running").count())),
            );
            m.insert("line".into(), line);
            Value::Object(m)
        })
        .collect();
    Ok(same_or(
        q.since,
        json!({ "version": hash_of(&Value::Array(rows.clone())), "summary": { "total": rows.len() }, "rows": rows, "nextCursor": null, "updatedAt": now_iso() }),
    ))
}

/* ------------------------------------------------------------------ briefing and weekly review */

/// The first word of the person's name, or of their email (`split(/\s+/)[0]`).
fn first_of(s: &CompanySession) -> String {
    let base = if s.user.name.is_empty() {
        s.user.email.split('@').next().unwrap_or("")
    } else {
        s.user.name.as_str()
    };
    base.chars().take_while(|c| !c.is_whitespace()).collect()
}
/// "Morning, Sarah." (server time).
fn greeting_line(first: &str) -> String {
    let h = chrono::Local::now().hour();
    let part = if h < 12 {
        "Morning"
    } else if h < 18 {
        "Afternoon"
    } else {
        "Evening"
    };
    if first.is_empty() {
        format!("{part}.")
    } else {
        format!("{part}, {first}.")
    }
}

pub async fn brief(db: &PgPool, s: &CompanySession, q: &ViewQuery) -> R<Value> {
    let mut c = crate::wh::store::wall(db, &s.company_id).await?;
    let r = sqlx::query("select day::text as day, quiet, text, source, items, created_at from wh_mart.daily_brief order by day desc limit 1")
        .fetch_optional(&mut *c)
        .await?;
    c.commit().await?;
    let first = first_of(s);
    let (summary, updated) = match r {
        Some(r) => (
            json!({ "day": r.get::<String, _>("day"), "quiet": r.get::<bool, _>("quiet"), "text": r.get::<String, _>("text").split("{first}").collect::<Vec<_>>().join(&first), "source": r.get::<String, _>("source"), "items": r.get::<Value, _>("items") }),
            iso(r.get("created_at")),
        ),
        None => (
            json!({ "day": &now_iso()[..10], "quiet": true, "text": greeting_line(&first), "source": "template", "items": [] }),
            super::EPOCH.to_owned(),
        ),
    };
    Ok(same_or(
        q.since,
        json!({ "version": hash_of(&summary), "summary": summary, "rows": [], "nextCursor": null, "updatedAt": updated }),
    ))
}

pub async fn weekly(db: &PgPool, s: &CompanySession, q: &ViewQuery) -> R<Value> {
    let mut c = crate::wh::store::wall(db, &s.company_id).await?;
    let r = sqlx::query("select week::text as week, headline, text, source, numbers, moves, created_at from wh_mart.weekly_review order by week desc limit 1")
        .fetch_optional(&mut *c)
        .await?;
    c.commit().await?;
    let next = sqlx::query("select next_at, enabled from agent_schedules where company_id = $1::uuid and id = 'chief.weekly'")
        .bind(&s.company_id)
        .fetch_optional(db)
        .await?;
    let n = next
        .and_then(|x| {
            x.get::<bool, _>("enabled")
                .then(|| x.get::<Option<DateTime<Utc>>, _>("next_at"))
                .flatten()
        })
        .map(iso);
    let (summary, updated) = match r {
        Some(r) => (
            json!({ "week": r.get::<String, _>("week"), "headline": r.get::<String, _>("headline"), "text": r.get::<String, _>("text"), "source": r.get::<String, _>("source"), "numbers": r.get::<Value, _>("numbers"), "moves": r.get::<Value, _>("moves"), "next": n }),
            iso(r.get("created_at")),
        ),
        None => (
            json!({ "week": null, "headline": "", "text": "", "source": "template", "numbers": [], "moves": [], "next": n }),
            super::EPOCH.to_owned(),
        ),
    };
    Ok(same_or(
        q.since,
        json!({ "version": hash_of(&summary), "summary": summary, "rows": [], "nextCursor": null, "updatedAt": updated }),
    ))
}

/* ------------------------------------------------------------------ team chats */

fn cap(x: &str) -> String {
    let mut c = x.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
/// Everyone in the company (and its group), by name.
pub async fn company_people(db: &PgPool, company: &str) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select distinct on (u.id) u.id::text as id, u.name, u.email, m.role from users u join memberships m on m.user_id = u.id
           left join workspaces w on w.id = $1::uuid
          where (m.scope = 'company' and m.scope_id = $1::uuid) or (m.scope = 'group' and m.scope_id = w.group_id)
          order by u.id, (m.scope = 'company') desc",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let mut out: Vec<(String, Value)> = rows
        .iter()
        .map(|r| {
            let (name, email, role): (String, String, String) = (r.get("name"), r.get("email"), r.get("role"));
            let name = if name.is_empty() { email.split('@').next().unwrap_or("").to_owned() } else { name };
            let first: String = name.chars().take_while(|c| !c.is_whitespace()).collect();
            (name.clone(), json!({ "id": r.get::<String, _>("id"), "name": name, "first": first, "role": cap(&role) }))
        })
        .collect();
    out.sort_by(|a, b| super::locale_cmp(&a.0, &b.0));
    Ok(out.into_iter().map(|x| x.1).collect())
}

const PAGE_MSGS: i64 = 50;
const MSG_COLS: &str = "chat_id, id, thread_id, author, text, event, thinking, mentions, at, created_at, edited_at, deleted_at";
struct Msg {
    chat_id: String,
    id: String,
    thread_id: Option<String>,
    author: String,
    text: Option<String>,
    event: Option<Value>,
    thinking: bool,
    mentions: Vec<String>,
    at: Option<String>,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
    rn: i32,
}
fn msg_of(r: &sqlx::postgres::PgRow) -> Msg {
    Msg {
        chat_id: r.get("chat_id"),
        id: r.get("id"),
        thread_id: r.get("thread_id"),
        author: r.get("author"),
        text: r.get("text"),
        event: r.get("event"),
        thinking: r.get("thinking"),
        mentions: r
            .get::<Option<Vec<String>>, _>("mentions")
            .unwrap_or_default(),
        at: r.get("at"),
        created_at: r.get("created_at"),
        edited_at: r.get("edited_at"),
        deleted_at: r.get("deleted_at"),
        rn: r.try_get("rn").unwrap_or(0),
    }
}
/// A message as the screens read it: a deleted one keeps its place with no text or card.
fn to_msg(m: &Msg) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("id".into(), json!(m.id));
    o.insert("from".into(), json!(m.author));
    o.insert("at".into(), json!(m.at.clone().unwrap_or_default()));
    if m.deleted_at.is_some() {
        o.insert("deleted".into(), json!(true));
        return o;
    }
    if let Some(t) = &m.text {
        o.insert("text".into(), json!(t));
    }
    if let Some(e) = m.event.as_ref().filter(|e| truthy(e)) {
        o.insert("event".into(), e.clone());
    }
    if m.thinking {
        o.insert("thinking".into(), json!(true));
    }
    if m.edited_at.is_some() {
        o.insert("edited".into(), json!(true));
    }
    o
}
fn cursor_of(m: &Msg) -> String {
    format!("{}|{}", iso(m.created_at), m.id)
}
fn with_replies(m: &Msg, all: &[&Msg]) -> Value {
    let replies: Vec<Value> = all
        .iter()
        .filter(|x| x.thread_id.as_deref() == Some(m.id.as_str()))
        .map(|x| Value::Object(to_msg(x)))
        .collect();
    let mut o = to_msg(m);
    if !replies.is_empty() {
        o.insert("replies".into(), json!(replies));
    }
    Value::Object(o)
}

pub async fn team_chats(db: &PgPool, s: &CompanySession, q: &ViewQuery) -> R<Value> {
    let co = &s.company_id;
    let chats = sqlx::query("select id, name, goal, people, agents, created_at from team_chats where company_id = $1::uuid order by created_at desc")
        .bind(co)
        .fetch_all(db)
        .await?;
    let msgs: Vec<Msg> = sqlx::query(&format!(
        "with top as (select {MSG_COLS}, row_number() over (partition by chat_id order by created_at desc, id desc)::int as rn from chat_messages where company_id = $1::uuid and thread_id is null)
         select * from top where rn <= {top}
         union all select {MSG_COLS}, 0 as rn from chat_messages r where r.company_id = $1::uuid and r.thread_id is not null
           and exists (select 1 from top t where t.chat_id = r.chat_id and t.id = r.thread_id and t.rn <= {PAGE_MSGS})
         order by created_at, id",
        top = PAGE_MSGS + 1
    ))
    .bind(co)
    .fetch_all(db)
    .await?
    .iter()
    .map(msg_of)
    .collect();
    let reads: Vec<(String, DateTime<Utc>)> = if s.user.id == "demo" {
        vec![]
    } else {
        sqlx::query("select chat_id, read_at from chat_reads where company_id = $1::uuid and user_id = $2::uuid")
            .bind(co)
            .bind(&s.user.id)
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| (r.get("chat_id"), r.get("read_at")))
            .collect()
    };
    let people = company_people(db, co).await?;
    let me = s.user.id.as_str();
    let rows: Vec<Value> = chats
        .iter()
        .map(|c| {
            let id: String = c.get("id");
            let all: Vec<&Msg> = msgs.iter().filter(|m| m.chat_id == id).collect();
            let extra = all
                .iter()
                .position(|m| m.thread_id.is_none() && i64::from(m.rn) == PAGE_MSGS + 1);
            let mine: Vec<&Msg> = all
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != extra)
                .map(|(_, m)| *m)
                .collect();
            let kept: Vec<&Msg> = mine
                .iter()
                .filter(|m| m.thread_id.is_none())
                .copied()
                .collect();
            let older = extra.and(kept.first()).map(|m| cursor_of(m));
            let top: Vec<Value> = kept.iter().map(|m| with_replies(m, &mine)).collect();
            let read = reads
                .iter()
                .find(|(x, _)| *x == id)
                .map_or(0, |(_, t)| js_ms(*t));
            let after: Vec<&&Msg> = mine
                .iter()
                .filter(|m| m.author != me && m.deleted_at.is_none() && js_ms(m.created_at) > read)
                .collect();
            let mentions = after
                .iter()
                .filter(|m| m.mentions.iter().any(|x| x == me))
                .count();
            let mut o = Map::new();
            o.insert("id".into(), json!(id));
            o.insert("name".into(), json!(c.get::<String, _>("name")));
            if let Some(g) = c.get::<Option<Value>, _>("goal").filter(truthy) {
                o.insert("goal".into(), g);
            }
            o.insert(
                "people".into(),
                json!(c.get::<Option<Vec<String>>, _>("people")),
            );
            o.insert(
                "agents".into(),
                json!(c.get::<Option<Vec<String>>, _>("agents")),
            );
            o.insert("msgs".into(), json!(top));
            if !after.is_empty() {
                o.insert("unread".into(), json!(true));
            }
            if mentions > 0 {
                o.insert("mentions".into(), json!(mentions));
            }
            if let Some(x) = older {
                o.insert("older".into(), json!(x));
            }
            Value::Object(o)
        })
        .collect();
    let unread = rows.iter().filter(|r| truthy(&r["unread"])).count();
    let mentions: i64 = rows
        .iter()
        .map(|r| r["mentions"].as_i64().unwrap_or(0))
        .sum();
    Ok(same_or(
        q.since,
        json!({
            "version": hash_of(&json!({ "rows": rows, "people": people })),
            "summary": { "people": people, "unread": unread, "mentions": mentions },
            "rows": rows, "nextCursor": null, "updatedAt": now_iso(),
        }),
    ))
}

/// GET frame.chatHistory?chatId&before: one chat's older top-level messages, newest first, with their replies.
/// With `msgId`: that one message with its replies, wherever it is in the chat (a thread opened on an older message,
/// the thread looked only in the newest 50).
pub async fn chat_history(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let chat = q.param("chatId").unwrap_or("").to_owned();
    if let Some(one) = q.param("msgId").filter(|m| !m.is_empty()) {
        let top: Vec<Msg> = sqlx::query(&format!(
            "select {MSG_COLS} from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3 and thread_id is null"
        ))
        .bind(company)
        .bind(&chat)
        .bind(one)
        .fetch_all(db)
        .await?
        .iter()
        .map(msg_of)
        .collect();
        let replies: Vec<Msg> = sqlx::query(&format!(
            "select {MSG_COLS} from chat_messages where company_id = $1::uuid and chat_id = $2 and thread_id = $3 order by created_at, id"
        ))
        .bind(company)
        .bind(&chat)
        .bind(one)
        .fetch_all(db)
        .await?
        .iter()
        .map(msg_of)
        .collect();
        let reps: Vec<&Msg> = replies.iter().collect();
        let rows: Vec<Value> = top.iter().map(|m| with_replies(m, &reps)).collect();
        let version = i64::from(hash_of(&Value::Array(rows.clone())));
        if q.since == Some(version) {
            return Ok(super::same(version));
        }
        return Ok(
            json!({ "version": version, "summary": { "chatId": chat }, "rows": rows, "nextCursor": null, "updatedAt": now_iso() }),
        );
    }
    let cursor = q.param("before").filter(|b| !b.is_empty()).unwrap_or("");
    let mut parts = cursor.splitn(2, '|');
    let at = parts.next().filter(|x| !x.is_empty());
    let id = parts.next().unwrap_or("");
    let top: Vec<Msg> = sqlx::query(&format!(
        "select {MSG_COLS} from chat_messages where company_id = $1::uuid and chat_id = $2 and thread_id is null
           and ($3::timestamptz is null or (created_at, id) < ($3::timestamptz, $4)) order by created_at desc, id desc limit {}",
        PAGE_MSGS + 1
    ))
    .bind(company)
    .bind(&chat)
    .bind(at)
    .bind(id)
    .fetch_all(db)
    .await?
    .iter()
    .map(msg_of)
    .collect();
    let page: Vec<&Msg> = top.iter().take(PAGE_MSGS as usize).collect();
    let replies: Vec<Msg> = if page.is_empty() {
        vec![]
    } else {
        sqlx::query(&format!("select {MSG_COLS} from chat_messages where company_id = $1::uuid and chat_id = $2 and thread_id = any($3) order by created_at, id"))
            .bind(company)
            .bind(&chat)
            .bind(page.iter().map(|m| m.id.clone()).collect::<Vec<_>>())
            .fetch_all(db)
            .await?
            .iter()
            .map(msg_of)
            .collect()
    };
    let reps: Vec<&Msg> = replies.iter().collect();
    let rows: Vec<Value> = page.iter().map(|m| with_replies(m, &reps)).collect();
    let next = (top.len() as i64 > PAGE_MSGS)
        .then(|| page.last().map(|m| cursor_of(m)))
        .flatten();
    let version = i64::from(hash_of(&Value::Array(rows.clone())));
    if q.since == Some(version) {
        return Ok(super::same(version));
    }
    Ok(
        json!({ "version": version, "summary": { "chatId": chat }, "rows": rows, "nextCursor": next, "updatedAt": now_iso() }),
    )
}

/// GET chief.asks: this person's recent asks in the chat and their answers.
pub async fn asks(db: &PgPool, s: &CompanySession, q: &ViewQuery) -> R<Value> {
    let rows = if s.user.id == "demo" {
        vec![]
    } else {
        // One chat's asks (params chatId): all of its recent ones, so an answer never falls off the list and turns
        // back into "Thinking" while another chat is busy. Without a chat: the person's 30 newest.
        sqlx::query("select id::text as id, input, state, progress, error, created_at from jobs where company_id = $1::uuid and created_by = $2::uuid and kind = 'chief.ask' and not (coalesce(input, '{}'::jsonb) ? 'cardOf') and ($3 = '' or input->>'chatId' = $3) order by created_at desc limit case when $3 = '' then 30 else 200 end")
            .bind(&s.company_id)
            .bind(&s.user.id)
            .bind(q.param("chatId").unwrap_or(""))
            .fetch_all(db)
            .await?
    };
    let asks: Vec<Value> = rows
        .iter()
        .map(|r| {
            let input: Value = r.get::<Option<Value>, _>("input").unwrap_or(Value::Null);
            let progress: Value = r.get::<Option<Value>, _>("progress").unwrap_or(Value::Null);
            let state: String = r.get("state");
            let error: Option<String> = r.get("error");
            let mut o = Map::new();
            o.insert("id".into(), json!(r.get::<String, _>("id")));
            o.insert("agent".into(), json!(key_of(input["agent"].as_str())));
            for k in ["ask", "via"] {
                if let Some(v) = input.get(k) {
                    o.insert(k.into(), v.clone());
                }
            }
            let st = match state.as_str() {
                "done" => "done",
                "failed" => "failed",
                _ if input["via"] == json!("desktop") => "desktop",
                _ => "thinking",
            };
            o.insert("state".into(), json!(st));
            if state == "done" {
                o.insert(
                    "text".into(),
                    nn(&progress["text"]).cloned().unwrap_or(json!("")),
                );
            } else if state == "failed" {
                o.insert(
                    "text".into(),
                    json!(error.clone().unwrap_or_else(|| "It stopped".into())),
                );
            }
            if truthy(&progress["by"]) {
                o.insert("by".into(), progress["by"].clone());
            }
            // Stopped (Continue picks up its session), interrupted (Try again), or why it failed (Sign in again).
            if progress["stopped"] == json!(true) {
                o.insert("stopped".into(), json!(true));
                o.insert("canContinue".into(), json!(progress["session"].is_object()));
            }
            if progress["interrupted"] == json!(true) {
                o.insert("interrupted".into(), json!(true));
                if let Some(p) = progress["partial"].as_str().filter(|p| !p.is_empty()) {
                    o.insert("partial".into(), json!(p));
                }
            }
            if let Some(k) = progress["failKind"].as_str() {
                o.insert("failKind".into(), json!(k));
            }
            // Their own Claude account said something about its usage: the chat's plain card.
            let said = match state.as_str() {
                "done" => progress["text"].as_str().unwrap_or("").to_owned(),
                "failed" => error.clone().unwrap_or_default(),
                _ => String::new(),
            };
            if let Some(u) = super::claude_usage::of_answer(&progress, &said) {
                o.insert("usage".into(), json!(u));
            }
            if progress["budgetStop"] == json!(true) || progress["failKind"] == json!("budget") {
                o.insert("budgetStop".into(), json!(true));
            }
            // Notes the answer kept (its remember tool): the chat shows "Noted · Undo" under it.
            if let Some(n) = progress["noted"].as_array().filter(|n| !n.is_empty()) {
                o.insert("noted".into(), json!(n));
            }
            // A tool the team added wants to change something: the chat shows Approve.
            if progress["approve"].is_object() {
                o.insert("approve".into(), progress["approve"].clone());
            }
            // The Chief's tap-to-answer question.
            if progress["question"].is_object() {
                o.insert("question".into(), progress["question"].clone());
            }
            o.insert("at".into(), json!(iso(r.get("created_at"))));
            Value::Object(o)
        })
        .collect();
    // An answer that showed a plan carries its card, as it stands now.
    let mut asks = asks;
    let ids: Vec<String> = rows.iter().map(|r| r.get("id")).collect();
    let more = super::chat_store::more_cards(db, &s.company_id, &ids).await?;
    super::chat_store::with_cards(&mut asks, "id", &more);
    for (a, r) in asks.iter_mut().zip(rows.iter()) {
        let progress: Value = r.get::<Option<Value>, _>("progress").unwrap_or(Value::Null);
        if let Some(c) = super::goal_plans::card_of_progress(db, &s.company_id, &progress).await {
            a["plan"] = c;
        }
    }
    Ok(same_or(
        q.since,
        json!({ "version": hash_of(&Value::Array(asks.clone())), "summary": { "total": asks.len() }, "rows": asks, "nextCursor": null, "updatedAt": now_iso() }),
    ))
}

/// chief.drafts (param id): work the person's AI wrote in a chat and saved with save_draft (records `frame.DRAFT`),
/// newest first; with an id, that one. Rows: { id, agent, kind, title, body, at }.
/// Which agent's own tab a chat draft belongs on (a newsletter written in the Chief's chat showed only in
/// Drafts, while Newsletter › Issues said "Set up the newsletter"). The agent whose chat wrote it, when that's an area
/// agent; a draft from the Chief by what it is: a newsletter issue, an email sequence, an ad, a PR pitch, an ABM plan, a
/// LinkedIn post, a blog or page. Else "chief" (Drafts only).
pub fn draft_place(d: &Value) -> &'static str {
    const AREAS: [&str; 8] = [
        "search",
        "abm",
        "outbound",
        "linkedin",
        "newsletter",
        "creatives",
        "pr",
        "ads",
    ];
    if let Some(p) = d["place"].as_str().or(d["for"].as_str())
        && let Some(a) = AREAS.iter().find(|a| **a == p)
    {
        return a;
    }
    let agent = d["agent"].as_str().unwrap_or("chief");
    if let Some(a) = AREAS.iter().find(|a| **a == agent) {
        return a;
    }
    let title = d["title"].as_str().unwrap_or("").to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| title.contains(w));
    if has(&["newsletter", "issue "]) {
        "newsletter"
    } else if has(&[
        "sequence",
        "cold email",
        "outreach",
        "follow-up email",
        "follow up email",
    ]) {
        "outbound"
    } else if has(&["linkedin post", "linkedin carousel"]) {
        "linkedin"
    } else if has(&["press", "pitch to", "journalist", "pr pitch", "story angle"]) {
        "pr"
    } else if has(&[
        "google ad",
        "search ad",
        "linkedin ad",
        "ad copy",
        "ad variation",
        "keyword plan",
    ]) {
        "ads"
    } else if has(&["abm", "target account", "account plan"]) {
        "abm"
    } else if has(&["blog", "article", "seo", "landing page"]) {
        "search"
    } else if has(&[
        "video",
        "storyboard",
        "creative",
        "cartoon",
        "banner",
        "image",
    ]) {
        "creatives"
    } else {
        "chief"
    }
}

pub async fn drafts(db: &PgPool, co: &str, id: Option<&str>) -> R<Value> {
    let recs = super::records::of_kind(db, co, "frame.DRAFT").await?;
    let rows: Vec<Value> = recs
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .filter(|v| v.is_object() && id.is_none_or(|id| v["id"] == json!(id)))
        .map(|mut v| {
            v["place"] = json!(draft_place(&v));
            v
        })
        .collect();
    let version = i64::from(super::js_hash(&Value::Array(rows.clone()).to_string()));
    Ok(super::page(
        version,
        json!({ "total": rows.len() }),
        rows,
        &now_iso(),
    ))
}

#[cfg(test)]
mod draft_place_tests {
    use super::draft_place;
    use serde_json::json;

    #[test]
    fn a_draft_lands_on_its_agents_tab() {
        assert_eq!(
            draft_place(&json!({ "agent": "newsletter", "title": "Jan 7" })),
            "newsletter"
        );
        assert_eq!(
            draft_place(
                &json!({ "agent": "chief", "title": "Newsletter, Jan 7: Do this math before you renew" })
            ),
            "newsletter"
        );
        assert_eq!(
            draft_place(
                &json!({ "agent": "chief", "title": "3-step cold email sequence for heads of marketing" })
            ),
            "outbound"
        );
        assert_eq!(
            draft_place(&json!({ "agent": "outbound", "title": "Anything" })),
            "outbound"
        );
        assert_eq!(
            draft_place(&json!({ "agent": "chief", "title": "Video ad 1: Seat or per call?" })),
            "creatives"
        );
        assert_eq!(
            draft_place(&json!({ "agent": "chief", "title": "Q1 content system" })),
            "chief"
        );
        assert_eq!(
            draft_place(&json!({ "agent": "chief", "for": "pr", "title": "Q1 content system" })),
            "pr"
        );
    }
}
