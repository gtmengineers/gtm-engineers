//! Each agent's schedules and what ran (the app's `pipeline/views/frame-schedules.ts` over `pipeline/b/schedules.ts`):
//! frame.schedules (the editor's entries), frame.scheduledJobs and frame.activity, from `agent_schedules` and `jobs`.
use super::{PAGE, R, ViewQuery, iso_ms, js_ms, now_iso, same_or};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

pub const AGENT_NAMES: &[(&str, &str)] = &[
    ("chief", "Chief of staff"),
    ("search", "Search & AI answers"),
    ("abm", "ABM"),
    ("outbound", "Outbound"),
    ("linkedin", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("creatives", "Creatives"),
    ("pr", "PR & Media"),
    ("ads", "Ads"),
];
pub fn agent_name(k: &str) -> Option<&'static str> {
    AGENT_NAMES.iter().find(|(x, _)| *x == k).map(|(_, n)| *n)
}

/// One row of `agent_schedules`.
#[derive(Debug, Clone)]
pub struct Sched {
    pub id: String,
    pub agent: String,
    pub name: String,
    pub frequency: String,
    pub weekday: Option<i16>,
    pub month_day: Option<i16>,
    /// The whole repeat when it is none of the simple ones (frequency `custom`, b/repeat.rs).
    pub rule: Option<Value>,
    pub time: String,
    pub enabled: bool,
    pub price: Option<String>,
    pub locked: bool,
    pub note: Option<String>,
    pub next_at: Option<DateTime<Utc>>,
    pub last_at: Option<DateTime<Utc>>,
    pub last_status: Option<String>,
    pub updated_at: DateTime<Utc>,
    pub budget_id: Option<String>,
    pub tz: String,
}

pub async fn rows_of(db: &PgPool, company: &str) -> Result<Vec<Sched>, sqlx::Error> {
    let rows = sqlx::query(
        "select * from agent_schedules where company_id = $1::uuid order by agent, name",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(rows.iter().map(from_row).collect())
}

/// One agent_schedules row.
pub fn from_row(r: &sqlx::postgres::PgRow) -> Sched {
    Sched {
        id: r.get("id"),
        agent: r.get("agent"),
        name: r.get("name"),
        frequency: r.get("frequency"),
        weekday: r.get("weekday"),
        month_day: r.get("month_day"),
        rule: r.get("rule"),
        time: r.get("time"),
        enabled: r.get("enabled"),
        price: r.get("price"),
        locked: r.get("locked"),
        note: r.get("note"),
        next_at: r.get("next_at"),
        last_at: r.get("last_at"),
        last_status: r.get("last_status"),
        updated_at: r.get("updated_at"),
        budget_id: r.get("budget_id"),
        tz: r.get("tz"),
    }
}

/// The editor's value: `{ frequency, weekday?, monthDay?, time, on }`.
pub fn value_of(r: &Sched) -> Value {
    let mut m = match &r.rule {
        Some(Value::Object(o)) if r.frequency == "custom" => o.clone(),
        _ => Map::new(),
    };
    m.insert("frequency".into(), json!(r.frequency));
    if let Some(w) = r.weekday {
        m.insert("weekday".into(), json!(w));
    }
    if let Some(d) = r.month_day {
        m.insert("monthDay".into(), json!(d));
    }
    m.insert("time".into(), json!(r.time));
    m.insert("on".into(), json!(r.enabled));
    Value::Object(m)
}

/// "Mondays 9:00", "1st of the month 9:00", "Every hour".
pub fn when_line(v: &Value) -> String {
    const DAYS: [&str; 7] = [
        "Sundays",
        "Mondays",
        "Tuesdays",
        "Wednesdays",
        "Thursdays",
        "Fridays",
        "Saturdays",
    ];
    let time = v["time"].as_str().unwrap_or("");
    match v["frequency"].as_str().unwrap_or("") {
        "every15" => "Every 15 minutes".into(),
        "hourly" => "Every hour".into(),
        "every4h" => format!("Every 4 hours from {time}"),
        "every6h" => format!("Every 6 hours from {time}"),
        "daily" => format!("Daily {time}"),
        "weekdays" => format!("Weekdays {time}"),
        "weekly" => {
            let d = v["weekday"].as_i64().unwrap_or(1);
            let day = usize::try_from(d)
                .ok()
                .and_then(|i| DAYS.get(i))
                .copied()
                .unwrap_or("undefined");
            format!("{day} {time}")
        }
        // "Add every two weeks".
        "biweekly" => {
            let d = v["weekday"].as_i64().unwrap_or(1);
            let day = usize::try_from(d)
                .ok()
                .and_then(|i| DAYS.get(i))
                .map_or("Monday", |x| x.trim_end_matches('s'));
            format!("Every 2 weeks on {day} {time}")
        }
        "custom" => super::repeat::custom_line(v),
        _ => {
            let d = v["monthDay"].as_i64().unwrap_or(1);
            format!("{} of the month {time}", super::repeat::ordinal(d))
        }
    }
}

/// `when_line` for a sentence in the chat, its times as Work › Schedules shows them: "Thursdays 10:00 AM".
pub fn when_said(v: &Value) -> String {
    when_line(v)
        .split(' ')
        .map(|w| {
            let time = w.trim_end_matches(',');
            let clock = time.split_once(':').and_then(|(h, m)| {
                let (h, _) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
                (h < 24).then(|| {
                    let half = if h < 12 { "AM" } else { "PM" };
                    format!("{}:{m} {half}", if h % 12 == 0 { 12 } else { h % 12 })
                })
            });
            clock.map_or_else(|| w.to_owned(), |c| format!("{c}{}", &w[time.len()..]))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn truthy(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|x| !x.is_empty())
}

/// A schedule as Work and Activity list it.
pub fn job(r: &Sched) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(r.id));
    m.insert("what".into(), json!(r.name));
    m.insert("agent".into(), json!(r.agent));
    m.insert("when".into(), json!(when_line(&value_of(r))));
    if let Some(p) = truthy(&r.price) {
        m.insert("price".into(), json!(p));
    }
    let state = if r.locked {
        "locked"
    } else if !r.enabled {
        "off"
    } else if r.last_status.as_deref() == Some("failed") {
        "failed"
    } else {
        "on"
    };
    m.insert("state".into(), json!(state));
    if let Some(n) = truthy(&r.note) {
        m.insert("note".into(), json!(n));
    }
    Value::Object(m)
}

/// The budgets a schedule can pay from: only once the company has a named budget (the app's `namedChoices`, which
/// first makes the company's "Everything else" budget if it has none).
pub async fn budget_choices(db: &PgPool, company: &str) -> Option<Vec<(String, String)>> {
    let all = named_choices(db, company).await.unwrap_or_default();
    all.iter()
        .any(|(_, _, catch_all)| !catch_all)
        .then(|| all.into_iter().map(|(id, name, _)| (id, name)).collect())
}
/// `namedChoices`: the company's budgets that aren't paused (id, name, catch-all), catch-all last.
pub async fn named_choices(
    db: &PgPool,
    company: &str,
) -> Result<Vec<(String, String, bool)>, sqlx::Error> {
    ensure_catch_all(db, company).await?;
    let rows = sqlx::query("select id, name, catch_all from spend_budgets where company_id = $1::uuid and deleted_at is null and not paused order by catch_all, created_at")
        .bind(company)
        .fetch_all(db)
        .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get("id"), r.get("name"), r.get("catch_all")))
        .collect())
}
async fn ensure_catch_all(db: &PgPool, company: &str) -> Result<(), sqlx::Error> {
    let had: Option<String> = sqlx::query_scalar(
        "select id from spend_budgets where company_id = $1::uuid and catch_all",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    if had.is_none() {
        let id = format!(
            "bud_{}{}",
            radix36(chrono::Utc::now().timestamp_millis() as u64),
            &random36()[..5]
        );
        sqlx::query("insert into spend_budgets (id, company_id, name, catch_all) values ($1, $2::uuid, 'Everything else', true) on conflict do nothing")
            .bind(id)
            .bind(company)
            .execute(db)
            .await?;
    }
    Ok(())
}
fn radix36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}
fn random36() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!("{:0>8}", radix36(u64::from_le_bytes(b)))
}

fn version_of(dates: impl Iterator<Item = Option<DateTime<Utc>>>) -> i64 {
    dates.flatten().map(js_ms).fold(0, i64::max)
}
/// The agent a screen names ("Search & AI answers") as its key ("search").
fn key_of(name: &str) -> String {
    AGENT_NAMES
        .iter()
        .find(|(_, n)| *n == name)
        .map_or(name, |(k, _)| *k)
        .to_owned()
}

/// GET frame.schedules (?agent=<name>): the editor's entries.
pub async fn schedules(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let all = rows_of(db, company).await?;
    let want = q.param("agent").filter(|a| !a.is_empty()).map(key_of);
    let rows: Vec<&Sched> = all
        .iter()
        .filter(|r| want.as_ref().is_none_or(|w| r.agent == *w))
        .collect();
    let choices = budget_choices(db, company).await;
    let last = version_of(all.iter().map(|r| Some(r.updated_at)));
    let version = last + all.len() as i64 + choices.as_ref().map_or(0, |c| c.len() as i64);
    let entry = |r: &&Sched| {
        let mut m = Map::new();
        m.insert("id".into(), json!(r.id));
        m.insert("name".into(), json!(r.name));
        if let Some(p) = truthy(&r.price) {
            m.insert("price".into(), json!(p));
        }
        m.insert("value".into(), value_of(r));
        m.insert("when".into(), json!(when_line(&value_of(r))));
        m.insert("tz".into(), json!(r.tz));
        m.insert(
            "agent".into(),
            json!(agent_name(&r.agent).unwrap_or(&r.agent)),
        );
        if r.locked {
            m.insert("readOnly".into(), json!(true));
        }
        if let Some(n) = truthy(&r.note) {
            m.insert("note".into(), json!(n));
        }
        // When it runs next, as the worker keeps it (every two weeks: which of the two weeks).
        if let Some(t) = r.next_at.filter(|_| r.enabled) {
            m.insert("nextAt".into(), json!(iso_ms(js_ms(t))));
        }
        if let (Some(c), false) = (&choices, r.locked) {
            let id = r
                .budget_id
                .as_ref()
                .filter(|b| c.iter().any(|(id, _)| id == *b));
            let options: Vec<Value> = c
                .iter()
                .map(|(id, name)| json!({ "id": id, "name": name }))
                .collect();
            m.insert("payFrom".into(), json!({ "id": id, "options": options }));
        }
        Value::Object(m)
    };
    Ok(same_or(
        q.since,
        json!({
            "version": version,
            "summary": { "total": rows.len(), "on": rows.iter().filter(|r| r.enabled).count() },
            "rows": rows.iter().take(PAGE).map(entry).collect::<Vec<_>>(),
            "nextCursor": null,
            "updatedAt": iso_ms(last),
        }),
    ))
}

/// GET frame.scheduledJobs (?agent=<key>).
pub async fn scheduled_jobs(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let all = rows_of(db, company).await?;
    let want = q.param("agent").filter(|a| !a.is_empty());
    let rows: Vec<&Sched> = all
        .iter()
        .filter(|r| want.is_none_or(|w| r.agent == w))
        .collect();
    let version = version_of(
        all.iter()
            .map(|r| Some(r.updated_at))
            .chain(all.iter().map(|r| r.last_at)),
    ) + all.len() as i64;
    Ok(same_or(
        q.since,
        json!({
            "version": version,
            "summary": { "total": rows.len(), "on": rows.iter().filter(|r| r.enabled).count() },
            "rows": rows.iter().take(PAGE).map(|r| job(r)).collect::<Vec<_>>(),
            "nextCursor": null,
            "updatedAt": now_iso(),
        }),
    ))
}

/// A job kind's name on screen.
pub fn what(kind: &str) -> Option<&'static str> {
    WHAT.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v)
}
pub static WHAT: &[(&str, &str)] = &include!("what.rs.in");

/// A job kind with no name, in words: "linkedin.planWeek" → "Plan week".
pub fn plain_kind(kind: &str) -> String {
    let last = kind.rsplit('.').next().unwrap_or(kind);
    let mut w = String::new();
    let cs: Vec<char> = last.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        if i > 0 && c.is_ascii_uppercase() && cs[i - 1].is_ascii_lowercase() {
            w.push(' ');
        }
        w.push(*c);
    }
    let w = w.to_lowercase();
    let mut ch = w.chars();
    ch.next()
        .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
        .unwrap_or_default()
}

/// The columns a repeat is saved in: `(frequency, weekday, month_day, time, rule)`.
pub fn columns(v: &Value) -> (String, Option<i16>, Option<i16>, String, Option<String>) {
    let f = v["frequency"].as_str().unwrap_or("weekly").to_owned();
    let small = |x: &Value| x.as_i64().and_then(|d| i16::try_from(d).ok());
    let rule = (f == "custom").then(|| {
        let mut r = v.clone();
        if let Some(m) = r.as_object_mut() {
            for k in ["frequency", "time", "on"] {
                m.remove(k);
            }
        }
        r.to_string()
    });
    (
        f,
        small(&v["weekday"]),
        small(&v["monthDay"]),
        v["time"].as_str().unwrap_or("09:00").to_owned(),
        rule,
    )
}

/// The company's own time zone, for a schedule being made (New York until one is known: the first run saves the
/// browser's, `frame.saveSetup` chief.welcome).
pub async fn company_tz(db: &PgPool, company: &str) -> String {
    match db.acquire().await {
        Ok(mut c) => company_tz_in(&mut c, company).await,
        Err(_) => crate::competitors::sched::valid_tz(None),
    }
}

/// `company_tz` inside the caller's transaction.
pub async fn company_tz_in(c: &mut sqlx::PgConnection, company: &str) -> String {
    let tz: Option<String> = sqlx::query_scalar("select tz from workspaces where id::text = $1")
        .bind(company)
        .fetch_optional(&mut *c)
        .await
        .ok()
        .flatten()
        .flatten();
    crate::competitors::sched::valid_tz(tz.as_deref())
}

/// "Mon 09:03" in New York time.
pub fn fmt_when(t: DateTime<Utc>) -> String {
    fmt_when_in(t, "America/New_York")
}
/// "Mon 09:03" in a zone.
pub fn fmt_when_in(t: DateTime<Utc>, tz: &str) -> String {
    use chrono::{Datelike, Timelike};
    let ms = js_ms(t);
    let off = jiff::Timestamp::from_millisecond(ms)
        .ok()
        .and_then(|ts| {
            jiff::tz::TimeZone::get(tz)
                .ok()
                .map(|z| i64::from(z.to_offset(ts).seconds()))
        })
        .unwrap_or(0);
    let Some(l) = DateTime::from_timestamp_millis(ms + off * 1000) else {
        return String::new();
    };
    const WD: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    format!(
        "{} {:02}:{:02}",
        WD[l.weekday().num_days_from_monday() as usize],
        l.hour(),
        l.minute()
    )
}

/// The first `n` characters of a line, cut after a whole word.
fn at_a_word(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let head: String = s.chars().take(n).collect();
    let cut = head.rfind(' ').unwrap_or(head.len());
    format!(
        "{}…",
        head[..cut].trim_end_matches([' ', ',', '.', ';', ':'])
    )
}

/// GET frame.activity for `user`: the latest runs, and the schedules. A chat question's words show only to whoever may
/// see that chat (a teammate read another person's private question here); its row stays, as
/// "Ask" with who asked.
pub async fn activity(db: &PgPool, company: &str, user: &str, q: &ViewQuery) -> R<Value> {
    // The same rule as `chat_store::may_see_job`: a job outside any chat is company-wide; a chat's job only to the
    // chat's owner (or anyone, for a shared chat), or, before the chat has a row, to the job's creator.
    // `auto_usd`: approved by a plan's "spend without asking" switch, the card's $X: work a yes queued (its
    // approved parent in the work graph), or a charge made at once on the answer itself. An answer's later Approve cards
    // are rows of their own (`input.cardOf`), never runs: they don't show here.
    let jobs = sqlx::query(
        "select j.id::text as id, j.kind, j.why, j.state, j.error, j.cost_usd::float8 as cost_usd, j.provider, j.created_at, j.done_at, s.name as schedule_name, s.agent, u.name as who, j.input->>'startedBy' as started_by,
                case when coalesce(j.chat_id, j.input->>'chatId', '') = ''
                       or (c.id is not null and (c.user_id is null or c.user_id::text = $3))
                       or (c.id is null and (j.created_by is null or j.created_by::text = $3))
                     then j.input->>'ask' end as ask,
                case when c.id is not null and (c.user_id is null or c.user_id::text = $3) then c.id end as chat,
                c.agent as chat_agent, left(said.text, 200) as said,
                (select count(*) from chat_message z where z.company_id = j.company_id and z.chat_id = c.id and z.role = 'user' and z.seq > said.seq and z.text = said.text) as said_later,
                j.input->>'agent' as ask_agent,
                coalesce(case when j.kind = 'chief.ask' and (j.progress->'approve'->>'sync')::boolean then (j.progress->'approve'->>'auto')::float8 end,
                         (select (d.progress->'approve'->>'auto')::float8 from jobs d where d.company_id = j.company_id and j.kind = 'chief.ask' and d.input->>'cardOf' = j.id::text
                             and d.progress->'approve' ? 'auto' and (d.progress->'approve'->>'sync')::boolean limit 1),
                         (select (a.progress->'approve'->>'auto')::float8 from job_links l join jobs a on a.id = l.parent_job
                           where l.child_job = j.id and l.kind = 'approved' and a.progress->'approve' ? 'auto' limit 1)) as auto_usd
           from jobs j left join agent_schedules s on s.company_id = j.company_id and s.id = j.schedule_id left join users u on u.id = j.created_by
                left join chat c on c.company_id = j.company_id and c.id = coalesce(nullif(j.chat_id, ''), j.input->>'chatId')
                left join lateral (select seq, text from chat_message m where m.company_id = j.company_id and m.chat_id = c.id and m.job_id = j.id::text and m.role = 'user' order by seq limit 1) said on true
          where j.company_id = $1::uuid and not (coalesce(j.input, '{}'::jsonb) ? 'cardOf') order by j.created_at desc limit $2",
    )
    .bind(company)
    .bind(PAGE as i64)
    .bind(super::chat_store::who(user))
    .fetch_all(db)
    .await?;
    let scheds = rows_of(db, company).await?;
    let t = sqlx::query("select count(*)::int8 as total, count(*) filter (where state = 'failed')::int8 as failed, max(greatest(created_at, coalesce(done_at, created_at), coalesce(started_at, created_at))) as last from jobs where company_id = $1::uuid and not (coalesce(input, '{}'::jsonb) ? 'cardOf')")
        .bind(company)
        .fetch_one(db)
        .await?;
    let (total, failed, last): (i64, i64, Option<DateTime<Utc>>) =
        (t.get("total"), t.get("failed"), t.get("last"));
    let rows: Vec<Value> = jobs
        .iter()
        .map(|j| {
            let kind: String = j.get("kind");
            let state: String = j.get("state");
            let why: String = j.get("why");
            let schedule_name: Option<String> = j.get("schedule_name");
            let agent: Option<String> = j.get("agent");
            let provider: Option<String> = j.get("provider");
            let who: Option<String> = j.get("who");
            let started_by: Option<String> = j.get("started_by");
            let error: Option<String> = j.get("error");
            let done_at: Option<DateTime<Utc>> = j.get("done_at");
            let created_at: DateTime<Utc> = j.get("created_at");
            // A chat question says what was asked and of which agent (36 rows of "Ask · Alex
            // asked" said nothing).
            let ask: Option<String> = (kind == "chief.ask")
                .then(|| j.get::<Option<String>, _>("ask"))
                .flatten()
                .map(|a| super::chat_store::without_files(&a))
                .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|a| !a.is_empty());
            let ask_agent: Option<String> = j.get("ask_agent");
            let mut m = Map::new();
            m.insert("id".into(), json!(j.get::<String, _>("id")));
            m.insert(
                "what".into(),
                json!(match (&schedule_name, &ask) {
                    (Some(n), _) => n.clone(),
                    (None, Some(a)) => format!("“{}”", at_a_word(a, 240)),
                    _ => what(&kind).map_or_else(|| plain_kind(&kind), str::to_owned),
                }),
            );
            m.insert(
                "agent".into(),
                json!(
                    agent
                        .or(ask_agent.filter(|_| ask.is_some()))
                        .unwrap_or_else(|| kind.split('.').next().unwrap_or("").to_owned())
                ),
            );
            // The moment itself, so the screen says it in the person's own time (Activity was in New
            // York time while the greeting and brief were in the Mac's).
            if state != "queued" && state != "running" {
                m.insert(
                    "at".into(),
                    json!(done_at.unwrap_or(created_at).to_rfc3339()),
                );
            }
            m.insert(
                "when".into(),
                json!(match state.as_str() {
                    "queued" => "Queued".to_owned(),
                    "running" => "Running".to_owned(),
                    _ => fmt_when(done_at.unwrap_or(created_at)),
                }),
            );
            m.insert(
                "cost".into(),
                json!(format!(
                    "${}",
                    crate::toolkit::js::to_fixed(j.get::<f64, _>("cost_usd"), 2)
                )),
            );
            if let Some(p) = provider.filter(|p| !p.is_empty()) {
                m.insert("tool".into(), json!(p));
            }
            // The chat it ran in, only for somebody who may read it: the row opens it at that message.
            if let Some(chat) = j.get::<Option<String>, _>("chat") {
                m.insert("chat".into(), json!(chat));
                if let Some(a) = j.get::<Option<String>, _>("chat_agent") {
                    m.insert("chatAgent".into(), json!(a));
                }
                if let Some(said) = j.get::<Option<String>, _>("said") {
                    m.insert("said".into(), json!(said));
                    m.insert(
                        "saidLater".into(),
                        json!(j.get::<Option<i64>, _>("said_later").unwrap_or(0)),
                    );
                }
            }
            let auto_usd: Option<f64> = j.get("auto_usd");
            let why = match why.as_str() {
                _ if auto_usd.is_some() => format!(
                    "Approved automatically (within your {}/month)",
                    super::goal_plans::dollars(auto_usd.unwrap_or(0.0))
                ),
                "schedule" => "Schedule".to_owned(),
                "event" => match started_by.filter(|s| !s.is_empty()) {
                    Some(s) => crate::toolkit::js::slice(&format!("Started by {s}"), 140),
                    None => "Event".to_owned(),
                },
                _ => match who.filter(|w| !w.is_empty()) {
                    Some(w) => format!("{} asked", w.split(' ').next().unwrap_or("")),
                    None => "You asked".to_owned(),
                },
            };
            m.insert("why".into(), json!(why));
            if state == "failed" {
                m.insert(
                    "failed".into(),
                    json!(error.unwrap_or_else(|| "It failed".into())),
                );
            }
            Value::Object(m)
        })
        .collect();
    let version = version_of(
        std::iter::once(last)
            .chain(scheds.iter().map(|r| Some(r.updated_at)))
            .chain(scheds.iter().map(|r| r.last_at)),
    ) + total;
    Ok(same_or(
        q.since,
        json!({
            "version": version,
            "summary": { "total": total, "failed": failed, "schedules": scheds.iter().take(PAGE).map(job).collect::<Vec<_>>() },
            "rows": rows,
            "nextCursor": if total > PAGE as i64 { json!(PAGE.to_string()) } else { Value::Null },
            "updatedAt": iso_ms(version_of(std::iter::once(last))),
        }),
    ))
}

// ---- the next run (the app's nextRun), in the company's time zone ---------------------------------------------------

/// The zone's offset from UTC in minutes at `ms`.
pub fn offset_min(tz: &str, ms: i64) -> i64 {
    jiff::Timestamp::from_millisecond(ms)
        .ok()
        .and_then(|ts| {
            jiff::tz::TimeZone::get(tz)
                .ok()
                .map(|z| i64::from(z.to_offset(ts).seconds()) / 60)
        })
        .unwrap_or(0)
}
/// `Date.UTC(y, m, d, hh, mm)`, months and days overflowing as JavaScript's do.
pub(crate) fn date_utc(y: i64, m: i64, d: i64, hh: i64, mm: i64) -> i64 {
    let ym = y * 12 + m;
    let (y2, m2) = (ym.div_euclid(12), ym.rem_euclid(12));
    let base = chrono::NaiveDate::from_ymd_opt(y2 as i32, m2 as u32 + 1, 1)
        .and_then(|x| x.and_hms_opt(0, 0, 0))
        .map_or(0, |x| x.and_utc().timestamp_millis());
    base + (d - 1) * 86_400_000 + hh * 3_600_000 + mm * 60_000
}
/// (year, month 0-11, day, weekday 0 = Sunday) at `ms` in the zone.
pub fn local(tz: &str, ms: i64) -> (i64, i64, i64, i64) {
    use chrono::Datelike;
    let t = DateTime::from_timestamp_millis(ms + offset_min(tz, ms) * 60_000).unwrap_or_default();
    (
        i64::from(t.year()),
        i64::from(t.month0()),
        i64::from(t.day()),
        i64::from(t.weekday().num_days_from_sunday()),
    )
}
/// The moment (ms) the wall clock in `tz` shows `time` on day `d` of month `m` (0-11) of `y` (months and days
/// overflowing as JavaScript's do). The civil date and time are resolved through the zone's rules (subtracting the offset at a UTC guess put 03:30 on 14 March 2027 in New York at 04:30), with fixed policies:
/// - a time the clocks skip (02:30 when they spring forward) runs that many minutes later, after the jump (03:30);
/// - a time that happens twice (01:30 when they fall back) runs the first time.
pub(crate) fn at_local(tz: &str, y: i64, m: i64, d: i64, time: &str) -> i64 {
    let mut it = time
        .split(':')
        .map(|x| x.trim().parse::<i64>().unwrap_or(0));
    let (hh, mm) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
    // The civil date and time the numbers mean (normalised like Date.UTC), read as wall-clock numbers.
    let civil = date_utc(y, m, d, hh, mm);
    let resolved = DateTime::from_timestamp_millis(civil).and_then(|c| {
        use chrono::{Datelike, Timelike};
        let n = c.naive_utc();
        let dt = jiff::civil::DateTime::new(
            i16::try_from(n.year()).ok()?,
            i8::try_from(n.month()).ok()?,
            i8::try_from(n.day()).ok()?,
            i8::try_from(n.hour()).ok()?,
            i8::try_from(n.minute()).ok()?,
            0,
            0,
        )
        .ok()?;
        let zone = jiff::tz::TimeZone::get(tz).ok()?;
        // Compatible: a gap moves forward by the gap, an overlap takes the earlier of the two.
        let z = zone.to_ambiguous_zoned_datetime(dt).compatible().ok()?;
        Some(z.timestamp().as_millisecond())
    });
    resolved.unwrap_or_else(|| civil - offset_min(tz, civil) * 60_000)
}

/// The next run strictly after `after` (ms), for the editor's value; None when there is none.
pub fn next_run(v: &Value, after: i64, tz: &str) -> Option<i64> {
    let f = v["frequency"].as_str().unwrap_or("");
    let time = v["time"].as_str().unwrap_or("00:00");
    match f {
        "every15" => return Some((after.div_euclid(900_000)) * 900_000 + 900_000),
        "hourly" => return Some((after.div_euclid(3_600_000)) * 3_600_000 + 3_600_000),
        "every4h" | "every6h" => {
            let step = if f == "every4h" { 4 } else { 6 };
            let (y, m, d, _) = local(tz, after);
            for k in -step..48 {
                let c = at_local(tz, y, m, d, time) + k * 3_600_000;
                if k % step == 0 && c > after {
                    return Some(c);
                }
            }
        }
        _ => {}
    }
    if f == "custom" {
        return super::repeat::next_custom(v, None, after, tz);
    }
    let (y, m, d, _) = local(tz, after);
    match f {
        "daily" => {
            for i in 0..3 {
                let t = at_local(tz, y, m, d + i, time);
                if t > after {
                    return Some(t);
                }
            }
        }
        "weekdays" => {
            for i in 0..5 {
                let t = at_local(tz, y, m, d + i, time);
                let wd = local(tz, t).3;
                if t > after && wd != 0 && wd != 6 {
                    return Some(t);
                }
            }
        }
        // Every two weeks: the first run is the next of its weekday; each one after is 14 days on (`on_cycle`).
        "weekly" | "biweekly" => {
            let want = v["weekday"].as_i64().unwrap_or(1);
            for i in 0..9 {
                let t = at_local(tz, y, m, d + i, time);
                if local(tz, t).3 == want && t > after {
                    return Some(t);
                }
            }
        }
        _ => {}
    }
    let md = v["monthDay"].as_i64().unwrap_or(1);
    (0..3)
        // The 29th, 30th or 31st is the last day of a month without one.
        .map(|k| {
            let day = super::repeat::days_in_month(y, m + k, &[md])[0];
            at_local(tz, y, m + k, day, time)
        })
        .find(|t| *t > after)
}

/// How many days apart a repeat's runs are kept exactly (every two weeks), else None.
pub fn cycle_days(v: &Value) -> Option<i64> {
    (v["frequency"].as_str() == Some("biweekly")).then_some(14)
}

/// The next run strictly after `after` that keeps the cycle `anchor` (ms) is on: for every two weeks, the anchor's day
/// at the set time, moved by whole 14-day steps (back as well as forward, so an undone skip comes back to its slot).
/// Any other repeat: `next_run`. A schedule repeating every two weeks keeps its weeks this way: the worker, Skip next
/// and a time change all step from the run that was due, never from today.
pub fn on_cycle(v: &Value, anchor: i64, after: i64, tz: &str) -> Option<i64> {
    if v["frequency"] == json!("custom") {
        return super::repeat::next_custom(v, Some(anchor), after, tz);
    }
    let Some(days) = cycle_days(v) else {
        return next_run(v, after, tz);
    };
    let time = v["time"].as_str().unwrap_or("00:00");
    let (y, m, d, _) = local(tz, anchor);
    let at = |k: i64| at_local(tz, y, m, d + k * days, time);
    let mut k = 0;
    while at(k) <= after {
        k += 1;
    }
    while at(k - 1) > after {
        k -= 1;
    }
    Some(at(k))
}

// ---- the worker's clock (the app's pipeline/b/schedules.ts tick, fillNextRuns) -----------------------------------------

/// Every minute: queue the schedules that are due (locked so two workers never queue one twice), each with its next run.
pub async fn tick(db: &PgPool, now: DateTime<Utc>) -> super::R<usize> {
    follow_zone(db, now).await?;
    let mut tx = db.begin().await?;
    // Not while backing off after sign-in or limit failures (runs.rs after_schedule_run).
    let due = sqlx::query("select *, company_id::text as co from agent_schedules where enabled and next_at <= $1 and (backoff_until is null or backoff_until <= $1) order by next_at limit 200 for update skip locked")
        .bind(now)
        .fetch_all(&mut *tx)
        .await?;
    let mut queued = 0;
    for r in &due {
        let s = from_row(r);
        let company: String = r.get("co");
        let kind: String = r.get("job");
        let mut input: Value = r.try_get("input").unwrap_or(Value::Null);
        let tz: String = r.get("tz");
        let v = value_of(&s);
        // The latest slot that has come due, and how many came before it while nobody was here to run them.
        let (occurrence, before) = latest_slot(&v, r.get("next_at"), now, &tz);
        let next = on_cycle(
            &v,
            occurrence.timestamp_millis(),
            now.timestamp_millis(),
            &tz,
        )
        .and_then(DateTime::from_timestamp_millis);
        // One run per occurrence, and only one catch-up after the computer slept (the latest missed slot; the next one
        // is worked out from now). Too late for it (past half its interval, at most 6 hours): skipped, and said once
        // with "Run it now".
        let late = now - occurrence;
        let interval = on_cycle(
            &v,
            occurrence.timestamp_millis(),
            occurrence.timestamp_millis(),
            &tz,
        )
        .and_then(DateTime::from_timestamp_millis)
        .map_or(Duration::hours(24), |n| n - occurrence);
        let deadline = (interval / 2)
            .min(Duration::hours(6))
            .max(Duration::minutes(10));
        // Never two at once: the previous run still going skips this one.
        let busy: bool = match r
            .try_get::<Option<uuid::Uuid>, _>("last_job")
            .ok()
            .flatten()
        {
            Some(j) => {
                sqlx::query_scalar(&format!(
                    "select exists (select 1 from jobs where id = $1 and {})",
                    super::jobs::LIVE
                ))
                .bind(j)
                .fetch_one(&mut *tx)
                .await?
            }
            None => false,
        };
        let mut job: Option<String> = None;
        if late <= deadline && !busy {
            // A run more than 15 minutes late says so, so the agent can allow for it ("due 08:00, now 11:40").
            if late > Duration::minutes(15) {
                if !input.is_object() {
                    input = json!({});
                }
                input["_late"] = json!({ "due": occurrence.to_rfc3339(), "now": now.to_rfc3339(), "minutes": late.num_minutes() });
            }
            if input.is_object() {
                input["clientKey"] = json!(format!("schedule:{}:{}", s.id, occurrence.timestamp()));
            }
            let (id, _) = super::jobs::enqueue_in(
                &mut tx,
                &company,
                &kind,
                &input,
                super::jobs::Opts {
                    why: Some("schedule"),
                    schedule_id: Some(&s.id),
                    ..Default::default()
                },
            )
            .await?;
            job = Some(id);
            queued += 1;
            super::missed::over(&mut tx, &company, &s.id).await?;
        } else if !busy && interval >= Duration::hours(20) {
            super::missed::tell(&mut tx, &company, &s, occurrence, before + 1, &tz).await?;
        }
        sqlx::query("update agent_schedules set next_at = $3, last_job = coalesce($4::uuid, last_job) where company_id = $1::uuid and id = $2")
            .bind(&company)
            .bind(&s.id)
            .bind(next)
            .bind(&job)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // Trigger events over yesterday's cap start when there's room again.
    super::triggers::tick_waiting(db).await?;
    Ok(queued)
}

/// The latest slot at or before `now`, from the one that was due, and how many slots were passed over to get there.
/// After three days away a daily schedule is judged by this morning's run, never by the one three days ago.
fn latest_slot(
    v: &Value,
    due: DateTime<Utc>,
    now: DateTime<Utc>,
    tz: &str,
) -> (DateTime<Utc>, usize) {
    let (mut at, mut n) = (due, 0);
    while n < 20_000 {
        let from = at.timestamp_millis();
        match on_cycle(v, from, from, tz).and_then(DateTime::from_timestamp_millis) {
            Some(next) if next > at && next <= now => {
                at = next;
                n += 1;
            }
            _ => break,
        }
    }
    (at, n)
}

/// The schedules every company starts with were made in New York time, whatever the company's own zone: a morning brief
/// at 19:30 in Bangalore. One nobody has set runs on the company's clock (kept on its workspace).
pub async fn follow_zone(db: &PgPool, now: DateTime<Utc>) -> super::R<usize> {
    let rows = sqlx::query(
        "select s.*, s.company_id::text as co, w.tz as zone from agent_schedules s join workspaces w on w.id = s.company_id
          where s.updated_by is null and s.tz = 'America/New_York' and coalesce(w.tz, '') <> '' and w.tz <> s.tz",
    )
    .fetch_all(db)
    .await?;
    for r in &rows {
        let zone: String = r.get("zone");
        if jiff::tz::TimeZone::get(&zone).is_err() {
            continue;
        }
        let s = from_row(r);
        let next = next_run(&value_of(&s), now.timestamp_millis(), &zone)
            .and_then(DateTime::from_timestamp_millis);
        sqlx::query("update agent_schedules set tz = $3, next_at = case when enabled then $4 end where company_id = $1::uuid and id = $2 and updated_by is null")
            .bind(r.get::<String, _>("co"))
            .bind(&s.id)
            .bind(&zone)
            .bind(next)
            .execute(db)
            .await?;
    }
    Ok(rows.len())
}

/// next_at for switched-on schedules that have none (new rows from a seed or a setup step).
pub async fn fill_next_runs(db: &PgPool, now: DateTime<Utc>) -> super::R<usize> {
    let rows = sqlx::query(
        "select *, company_id::text as co from agent_schedules where enabled and next_at is null",
    )
    .fetch_all(db)
    .await?;
    for r in &rows {
        let s = from_row(r);
        let tz: String = r.get("tz");
        let next = next_run(&value_of(&s), now.timestamp_millis(), &tz)
            .and_then(DateTime::from_timestamp_millis);
        sqlx::query(
            "update agent_schedules set next_at = $3 where company_id = $1::uuid and id = $2",
        )
        .bind(r.get::<String, _>("co"))
        .bind(&s.id)
        .bind(next)
        .execute(db)
        .await?;
    }
    Ok(rows.len())
}

#[cfg(test)]
mod next_run_tests {
    use super::*;
    // 2026-12-21T14:00:00Z is a Monday, 09:00 in New York.
    const AT: i64 = 1_797_861_600_000;
    #[test]
    fn next_runs_match_the_app() {
        let ny = "America/New_York";
        let iso = |ms: i64| super::super::iso_ms(ms);
        let n = |v: Value| iso(next_run(&v, AT, ny).expect("next"));
        assert_eq!(
            n(json!({"frequency":"daily","time":"09:00"})),
            "2026-12-22T14:00:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"daily","time":"10:30"})),
            "2026-12-21T15:30:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"weekly","weekday":5,"time":"08:00"})),
            "2026-12-25T13:00:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"monthly","monthDay":1,"time":"09:00"})),
            "2027-01-01T14:00:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"every6h","time":"09:00"})),
            "2026-12-21T20:00:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"hourly","time":"09:00"})),
            "2026-12-21T15:00:00.000Z"
        );
        assert_eq!(
            n(json!({"frequency":"weekdays","time":"08:00"})),
            "2026-12-22T13:00:00.000Z"
        );
    }

    #[test]
    fn every_two_weeks_keeps_its_cycle() {
        let ny = "America/New_York";
        let iso = |ms: i64| super::super::iso_ms(ms);
        let v = json!({"frequency":"biweekly","weekday":4,"time":"08:00"});
        // The first run: the next Thursday at 08:00.
        let first = next_run(&v, AT, ny).expect("first");
        assert_eq!(iso(first), "2026-12-24T13:00:00.000Z");
        // Each after: exactly 14 days on.
        let second = on_cycle(&v, first, first, ny).expect("second");
        assert_eq!(iso(second), "2027-01-07T13:00:00.000Z");
        // Skip next (from the run that was due), then undo: back to its own slot, not the week after today.
        let skipped = on_cycle(&v, first, first + 60_000, ny).expect("skip");
        assert_eq!(skipped, second);
        assert_eq!(on_cycle(&v, skipped, AT, ny), Some(first));
        // Woken up long after: the next slot on the cycle.
        let late = on_cycle(&v, first, first + 17 * 86_400_000, ny).expect("late");
        assert_eq!(iso(late), "2027-01-21T13:00:00.000Z");
        // A new time keeps the weeks.
        let v9 = json!({"frequency":"biweekly","weekday":4,"time":"09:30"});
        assert_eq!(
            iso(on_cycle(&v9, second, AT, ny).expect("time")),
            "2026-12-24T14:30:00.000Z"
        );
        assert_eq!(when_line(&v), "Every 2 weeks on Thursday 08:00");
        assert_eq!(when_said(&v), "Every 2 weeks on Thursday 8:00 AM");
        assert_eq!(
            when_said(
                &json!({"frequency":"custom","unit":"week","every":1,"weekdays":[4],"times":["00:30","09:00","15:00"],"time":"00:30"})
            ),
            "Thursdays 12:30 AM, 9:00 AM and 3:00 PM"
        );
        assert_eq!(when_said(&json!({"frequency":"hourly"})), "Every hour");
        assert_eq!(
            when_line(&json!({"frequency":"biweekly","weekday":0,"time":"09:00"})),
            "Every 2 weeks on Sunday 09:00"
        );
        assert_eq!(cycle_days(&json!({"frequency":"weekly"})), None);
    }

    /// The wall-clock time on a daylight-saving Sunday was an hour off (03:30 on 14 March 2027 in
    /// New York came out as 04:30). Both 2027 US changes, every two weeks on Sundays, with skip, undo and a new time.
    #[test]
    fn every_two_weeks_across_both_2027_clock_changes() {
        let ny = "America/New_York";
        let iso = |ms: i64| super::super::iso_ms(ms);
        let ms = |s: &str| {
            DateTime::parse_from_rfc3339(s)
                .expect("time")
                .timestamp_millis()
        };
        // Sundays at 03:30, every two weeks; due Sun 28 Feb 2027 (EST). 14 Mar and 7 Nov 2027 are 2 and 36 weeks on.
        let v = json!({"frequency":"biweekly","weekday":0,"time":"03:30"});
        let feb28 = ms("2027-02-28T08:30:00Z");
        assert_eq!(next_run(&v, ms("2027-02-27T12:00:00Z"), ny), Some(feb28));
        // Spring forward: 03:30 EDT is 07:30Z (the old sum gave 08:30Z, 04:30 local).
        let mar14 = on_cycle(&v, feb28, feb28, ny).expect("mar 14");
        assert_eq!(iso(mar14), "2027-03-14T07:30:00.000Z");
        // Skip it: 14 days on, still 03:30 EDT. Undo: back to its own slot.
        let skipped = on_cycle(&v, mar14, mar14 + 60_000, ny).expect("skip");
        assert_eq!(iso(skipped), "2027-03-28T07:30:00.000Z");
        assert_eq!(
            on_cycle(&v, skipped, ms("2027-03-01T00:00:00Z"), ny),
            Some(mar14)
        );
        // A new time on the same cycle: 04:00 EDT on the change day.
        let v4 = json!({"frequency":"biweekly","weekday":0,"time":"04:00"});
        assert_eq!(
            iso(on_cycle(&v4, feb28, ms("2027-03-01T00:00:00Z"), ny).expect("time")),
            "2027-03-14T08:00:00.000Z"
        );
        // Fall back, 36 weeks after 28 Feb: 03:30 EST is 08:30Z (the old sum gave 07:30Z, 02:30 local).
        let nov7 = on_cycle(&v, feb28, ms("2027-11-01T00:00:00Z"), ny).expect("nov 7");
        assert_eq!(iso(nov7), "2027-11-07T08:30:00.000Z");
        let v3 = json!({"frequency":"biweekly","weekday":0,"time":"03:00"});
        assert_eq!(
            iso(on_cycle(&v3, feb28, ms("2027-11-01T00:00:00Z"), ny).expect("03:00")),
            "2027-11-07T08:00:00.000Z"
        );
        // A skip and an undo across it.
        let after = on_cycle(&v, nov7, nov7 + 60_000, ny).expect("skip");
        assert_eq!(iso(after), "2027-11-21T08:30:00.000Z");
        assert_eq!(
            on_cycle(&v, after, ms("2027-11-01T00:00:00Z"), ny),
            Some(nov7)
        );
        // The fixed policies: a time the clocks skip runs just after the jump (02:30 → 03:30 EDT); a time that happens
        // twice runs the first time (01:30 EDT).
        let gap = json!({"frequency":"biweekly","weekday":0,"time":"02:30"});
        assert_eq!(
            iso(on_cycle(
                &gap,
                ms("2027-02-28T07:30:00Z"),
                ms("2027-03-01T00:00:00Z"),
                ny
            )
            .expect("gap")),
            "2027-03-14T07:30:00.000Z"
        );
        let twice = json!({"frequency":"biweekly","weekday":0,"time":"01:30"});
        assert_eq!(
            iso(on_cycle(
                &twice,
                ms("2027-02-28T06:30:00Z"),
                ms("2027-11-01T00:00:00Z"),
                ny
            )
            .expect("overlap")),
            "2027-11-07T05:30:00.000Z"
        );
        // Weekly and daily on the change days resolve the same way.
        assert_eq!(
            iso(next_run(
                &json!({"frequency":"weekly","weekday":0,"time":"03:30"}),
                ms("2027-03-13T12:00:00Z"),
                ny
            )
            .expect("weekly")),
            "2027-03-14T07:30:00.000Z"
        );
        assert_eq!(
            iso(next_run(
                &json!({"frequency":"daily","time":"03:30"}),
                ms("2027-11-06T12:00:00Z"),
                ny
            )
            .expect("daily")),
            "2027-11-07T08:30:00.000Z"
        );
    }
}
