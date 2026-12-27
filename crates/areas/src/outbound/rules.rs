//! Outbound thresholds as cards (Node `outbound/rules.ts`). Every card says why it fired and what one click does, and
//! can be dismissed. Two moves are automatic, each with undo: bounces over 10% pause the campaign (here), and a ramp
//! step-up followed by a reply-rate drop steps back (ramp.rs). Each card fires once per key.

use super::metrics::{Numbers, POSITIVE, load_events, monday, numbers_by, parse_at};
use super::sender::sender_for;
use super::{Result, s, say};
use crate::toolkit::js;
use chrono::{DateTime, Datelike, Utc};
use gtm_db::effects::Who;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

pub fn default_thresholds() -> Map<String, Value> {
    json!({
        "spam_reply_rate": 0.005, "spam_window": 500, "drop_ratio": 0.5, "bounce_warn": 0.03, "bounce_stop": 0.1,
        "variant_early": 500, "variant_firm": 2000, "winner_share": 0.8, "min_leads": 5,
        "hours_from": "09:00", "hours_to": "17:00", "days": [1, 2, 3, 4, 5], "timezone": "America/New_York", "alert_channel": "#outbound-replies",
    })
    .as_object()
    .cloned()
    .unwrap_or_default()
}

pub async fn get_thresholds(db: &PgPool, ws: &str) -> Result<Value> {
    let mut out = default_thresholds();
    out.insert(
        "timezone".into(),
        json!(crate::schedules::cards::tz_of(db, ws).await),
    );
    out.extend(saved(db, ws).await?);
    out.remove(CHOSEN);
    Ok(Value::Object(out))
}
/// On rows that hold only what a person chose.
const CHOSEN: &str = "_chosen";
/// What was saved. Rows from before `CHOSEN` hold every default too, so New York there may be nobody's choice: the
/// company's own zone is used instead.
async fn saved(db: &PgPool, ws: &str) -> Result<Map<String, Value>> {
    let r: Option<Value> =
        sqlx::query_scalar("select vals from outbound_rule_settings where workspace_id::text = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?;
    let Some(Value::Object(mut v)) = r else {
        return Ok(Map::new());
    };
    if !v.contains_key(CHOSEN) && v.get("timezone") == default_thresholds().get("timezone") {
        v.remove("timezone");
    }
    Ok(v)
}

/// When Outbound's emails go out: Settings' days, hours and time zone (the company's own zone until one is saved).
#[derive(Debug, Clone, PartialEq)]
pub struct SendHours {
    pub timezone: String,
    pub from: String,
    pub to: String,
    /// 0 is Sunday.
    pub days: Vec<i64>,
}
/// Minutes into the day of "09:00".
fn minutes(t: &str) -> Option<i64> {
    let (h, m) = t.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}
fn hours_of(t: &Value) -> std::result::Result<SendHours, &'static str> {
    let (from, to) = (s(&t["hours_from"]), s(&t["hours_to"]));
    match (minutes(&from), minutes(&to)) {
        (Some(a), Some(b)) if a < b => {}
        _ => return Err("Pick a start time before the end time"),
    }
    let mut days: Vec<i64> = t["days"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .filter(|d| (0..7).contains(d))
        .collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() {
        return Err("Pick at least one day");
    }
    let timezone = s(&t["timezone"]);
    if timezone.is_empty() || jiff::tz::TimeZone::get(&timezone).is_err() {
        return Err("Pick a time zone from the list");
    }
    Ok(SendHours {
        timezone,
        from,
        to,
        days,
    })
}
pub async fn send_hours(db: &PgPool, ws: &str) -> Result<SendHours> {
    let t = get_thresholds(db, ws).await?;
    if let Ok(h) = hours_of(&t) {
        return Ok(h);
    }
    // Something unusable was saved before it was checked: the defaults, in the company's own zone.
    let mut d = Value::Object(default_thresholds());
    d["timezone"] = json!(crate::schedules::cards::tz_of(db, ws).await);
    hours_of(&d).or_else(say)
}
impl SendHours {
    /// "Monday to Friday, 9 AM to 5 PM New York time".
    pub fn words(&self) -> String {
        const DAY: [&str; 7] = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        let name = |d: &i64| DAY[*d as usize % 7];
        let run = self.days.windows(2).all(|w| w[1] == w[0] + 1);
        let days = match self.days.as_slice() {
            [_, _, _, _, _, _, _] => "Every day".to_owned(),
            [a, .., b] if run && self.days.len() > 2 => format!("{} to {}", name(a), name(b)),
            all => all.iter().map(name).collect::<Vec<_>>().join(", "),
        };
        let at = |t: &str| {
            let m = minutes(t).unwrap_or(0);
            let (h, m) = (m / 60, m % 60);
            let min = if m == 0 {
                String::new()
            } else {
                format!(":{m:02}")
            };
            format!(
                "{}{min} {}",
                if h % 12 == 0 { 12 } else { h % 12 },
                if h < 12 { "AM" } else { "PM" }
            )
        };
        let place = self
            .timezone
            .rsplit('/')
            .next()
            .unwrap_or("")
            .replace('_', " ");
        format!(
            "{days}, {} to {} {place} time",
            at(&self.from),
            at(&self.to)
        )
    }
    /// A new campaign's days, hours and zone.
    pub fn on(self, spec: super::sender::CampaignSpec) -> super::sender::CampaignSpec {
        super::sender::CampaignSpec {
            timezone: self.timezone,
            hours: Some((self.from, self.to)),
            days: Some(self.days),
            ..spec
        }
    }
}

pub async fn save_thresholds(db: &PgPool, ws: &str, patch: &Value) -> Result<Value> {
    // Only what was chosen is kept, so the rest follows the company (its zone) and our defaults.
    let mut next = saved(db, ws).await?;
    for k in default_thresholds().keys() {
        if let Some(v) = patch.get(k).filter(|v| !v.is_null()) {
            next.insert(k.clone(), v.clone());
        }
    }
    next.insert(CHOSEN.into(), json!(true));
    if ["hours_from", "hours_to", "days", "timezone"]
        .iter()
        .any(|k| patch.get(*k).is_some_and(|v| !v.is_null()))
    {
        let mut all = get_thresholds(db, ws).await?;
        for (k, v) in &next {
            all[k] = v.clone();
        }
        if let Err(e) = hours_of(&all) {
            return say(e);
        }
    }
    sqlx::query(
        "insert into outbound_rule_settings (workspace_id, vals) values ($1::uuid, $2) on conflict (workspace_id) do update set vals = excluded.vals, updated_at = now()",
    )
    .bind(ws)
    .bind(Value::Object(next))
    .execute(db)
    .await?;
    get_thresholds(db, ws).await
}

pub async fn list_cards(db: &PgPool, ws: &str, all: bool) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select to_jsonb(x) from (select id, rule, key, title, why, next, action, auto, undo, status, created_at from outbound_cards where workspace_id::text = $1 {} order by created_at desc limit 50) x",
        if all { "" } else { "and (status = 'open' or (status = 'done' and (auto or undo is not null) and coalesce(resolved_at, created_at) > now() - interval '7 days'))" }
    ))
    .bind(ws)
    .fetch_all(db)
    .await?)
}

/// `pct`: 0.034 → "3.4%", 0.25 → "25%".
pub fn pct(x: f64) -> String {
    format!("{}%", js::to_fixed(x * 100., if x < 0.1 { 1 } else { 0 }))
}

/// Adds a card once per (rule, key). True when it's new.
pub(crate) async fn add_card(db: &PgPool, ws: &str, c: &Value) -> Result<bool> {
    let auto = js::truthy(&c["auto"]);
    let opt = |v: &Value| (!v.is_null()).then(|| v.clone());
    let r: Option<String> = sqlx::query_scalar(
        "insert into outbound_cards (workspace_id, rule, key, title, why, next, action, auto, undo, status) values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9,$10)
         on conflict (workspace_id, rule, key) do nothing returning id::text",
    )
    .bind(ws)
    .bind(s(&c["rule"]))
    .bind(s(&c["key"]))
    .bind(s(&c["title"]))
    .bind(s(&c["why"]))
    .bind(c["next"].as_str())
    .bind(opt(&c["action"]))
    .bind(auto)
    .bind(opt(&c["undo"]))
    .bind(if auto { "done" } else { "open" })
    .fetch_optional(db)
    .await?;
    Ok(r.is_some())
}

/// Adds the card and keeps it in `fired` when it's new.
pub(crate) async fn fire(db: &PgPool, ws: &str, fired: &mut Vec<Value>, c: Value) -> Result<bool> {
    let new = add_card(db, ws, &c).await?;
    if new {
        fired.push(c);
    }
    Ok(new)
}

fn at_ms(e: &Value) -> f64 {
    parse_at(&e["at"]).map_or(f64::NAN, |d| d.timestamp_millis() as f64)
}
fn email(e: &Value) -> String {
    s(&e["email"])
}
fn is_reply(e: &Value) -> bool {
    e["kind"] == "reply" || e["kind"] == "interest"
}

/// P(X ≤ k) for a Poisson count with mean λ.
pub fn poisson_le(k: f64, lambda: f64) -> f64 {
    if k < 0. {
        return 0.;
    }
    let mut term = (-lambda).exp();
    let mut total = term;
    let mut i = 1.;
    while i <= k {
        term *= lambda / i;
        total += term;
        i += 1.;
    }
    total.min(1.)
}

/// One group's counts with the inbox's positives.
fn sum(list: &[&Value], pos: &HashSet<String>) -> Numbers {
    let (mut contacts, mut replied, mut positive) =
        (HashSet::new(), HashSet::new(), HashSet::new());
    let mut n = Numbers::default();
    for e in list {
        let em = email(e);
        match e["kind"].as_str().unwrap_or("") {
            "sent" => {
                n.sent += 1.;
                contacts.insert(em);
            }
            k @ ("reply" | "interest") => {
                replied.insert(em.clone());
                if k == "interest" || pos.contains(&em) {
                    positive.insert(em);
                }
            }
            "auto_reply" => n.auto += 1.,
            "bounce" => n.bounces += 1.,
            "opt_out" => n.optouts += 1.,
            _ => {}
        }
    }
    Numbers {
        contacts: contacts.len() as f64,
        replies: replied.len() as f64,
        positive: positive.len() as f64,
        ..n
    }
    .rated()
}

/// Runs every rule for one workspace. Returns the cards that fired this time.
pub async fn evaluate(db: &PgPool, ws: &str, now: DateTime<Utc>) -> Result<Vec<Value>> {
    let t = get_thresholds(db, ws).await?;
    let num = |k: &str| js::to_number(&t[k]);
    let ev = load_events(db, ws, 60).await?;
    let mut fired: Vec<Value> = vec![];
    let mut order: Vec<String> = vec![];
    let mut by_campaign: HashMap<String, Vec<&Value>> = HashMap::new();
    for e in &ev {
        let c = s(&e["campaign_id"]);
        if js::truthy(&e["campaign_id"]) {
            if !by_campaign.contains_key(&c) {
                order.push(c.clone());
            }
            by_campaign.entry(c).or_default().push(e);
        }
    }
    let pos: HashSet<String> = sqlx::query_scalar::<_, Option<String>>(
        "select lower(email) from outbound_replies where workspace_id::text = $1 and intent = any($2)",
    )
    .bind(ws)
    .bind(POSITIVE.map(String::from).to_vec())
    .fetch_all(db)
    .await?
    .into_iter()
    .flatten()
    .collect();
    let now_ms = now.timestamp_millis() as f64;
    let day = 86_400_000.;

    for cid in &order {
        let list = &by_campaign[cid];
        let name = list
            .iter()
            .find(|e| js::truthy(&e["campaign_name"]))
            .map(|e| s(&e["campaign_name"]))
            .unwrap_or_else(|| "this campaign".into());
        let sent: Vec<&Value> = list
            .iter()
            .copied()
            .filter(|e| e["kind"] == "sent")
            .collect();
        // 1) Likely landing in spam: reply rate under 0.5% over the last 500 emails.
        let window = num("spam_window");
        if sent.len() as f64 >= window && window > 0. {
            let last_n = &sent[sent.len() - window as usize..];
            let since = at_ms(last_n[0]);
            let people: HashSet<String> = last_n.iter().map(|e| email(e)).collect();
            let replied: HashSet<String> = list
                .iter()
                .filter(|e| is_reply(e) && people.contains(&email(e)) && at_ms(e) >= since)
                .map(|e| email(e))
                .collect();
            let rate = replied.len() as f64 / people.len() as f64;
            if rate < num("spam_reply_rate") {
                fire(db, ws, &mut fired, json!({ "rule": "spam", "key": format!("{cid}:{}", (sent.len() as f64 / window).floor()), "title": format!("{name}: likely landing in spam"),
                    "why": format!("{} replied over the last {} emails (under {})", pct(rate), js::num_str(window), pct(num("spam_reply_rate"))),
                    "next": "Open the deliverability checklist", "action": { "kind": "checklist", "campaign_id": cid } })).await?;
            }
        }
        // 2) Sudden drop: the last 3 days' reply rate under half the 14 days before.
        let win = |from: f64, to: f64| {
            let people: HashSet<String> = sent
                .iter()
                .filter(|e| {
                    let x = at_ms(e);
                    x >= from && x < to
                })
                .map(|e| email(e))
                .collect();
            let r: HashSet<String> = list
                .iter()
                .filter(|e| is_reply(e) && people.contains(&email(e)))
                .map(|e| email(e))
                .collect();
            let n = people.len() as f64;
            (n, if n > 0. { r.len() as f64 / n } else { 0. })
        };
        let recent = win(now_ms - 3. * day, now_ms + day);
        let before = win(now_ms - 17. * day, now_ms - 3. * day);
        if recent.0 >= 100.
            && before.0 >= 200.
            && before.1 > 0.
            && recent.1 < before.1 * num("drop_ratio")
        {
            let since = (now - chrono::Duration::days(3))
                .format("%a, %b %-d")
                .to_string();
            fire(db, ws, &mut fired, json!({ "rule": "drop", "key": format!("{cid}:{}", monday(now)), "title": format!("{name}: sudden drop since {since}"),
                "why": format!("Reply rate {} in the last 3 days vs {} the 14 days before", pct(recent.1), pct(before.1)),
                "next": "Pause the campaign", "action": { "kind": "pause_campaign", "campaign_id": cid } })).await?;
        }
        // 3) Bounces over the campaign's last 500 emails: 3% card, 10% automatic pause with undo.
        // Only what was sent since it was last paused or resumed: a person's resume wins over the old bounces.
        let since = super::goes::last_switch(db, ws, cid).await?;
        let since_ms = since.map_or(f64::NEG_INFINITY, |d| d.timestamp_millis() as f64);
        let sent_since: Vec<&Value> = sent
            .iter()
            .copied()
            .filter(|e| at_ms(e) > since_ms)
            .collect();
        let last_sent = &sent_since[sent_since.len().saturating_sub(500)..];
        let from_at = last_sent.first().map_or(0., |e| at_ms(e));
        let bounces = list
            .iter()
            .filter(|e| e["kind"] == "bounce" && at_ms(e) >= from_at)
            .count() as f64;
        let ls = last_sent.len() as f64;
        let br = if ls > 0. { bounces / ls } else { 0. };
        if ls >= 100. && br > num("bounce_stop") {
            let mut paused = false;
            if let Ok(Some(snd)) = sender_for(db, ws, "instantly").await
                && super::goes::switch(
                    db,
                    ws,
                    &snd,
                    cid,
                    false,
                    Some(&format!("bounces:{}", since.map_or(0, |d| d.timestamp()))),
                    &Who::rule("bounce_stop"),
                    "Too many emails bounced",
                )
                .await
                .is_ok()
            {
                paused = true;
            }
            let key = since.map_or(cid.clone(), |d| format!("{cid}:{}", d.timestamp()));
            let why = format!(
                "{} of the last {} emails bounced (over {})",
                pct(br),
                last_sent.len(),
                pct(num("bounce_stop"))
            );
            if paused {
                say_paused(
                    db,
                    ws,
                    cid,
                    &format!("{name}: paused to protect your domain"),
                    &format!("{why}. Clean the list before you resume"),
                )
                .await?;
            }
            fire(db, ws, &mut fired, json!({ "rule": "bounce_stop", "key": key, "title": format!("{name}: domain at risk"),
                "why": why,
                "next": if paused { "Paused. Clean the list before resuming" } else { "Pause it in your sending tool" }, "auto": paused,
                "undo": if paused { json!({ "kind": "resume_campaign", "campaign_id": cid }) } else { Value::Null },
                "action": if paused { Value::Null } else { json!({ "kind": "pause_campaign", "campaign_id": cid }) } })).await?;
        } else if ls >= 100. && br > num("bounce_warn") {
            fire(db, ws, &mut fired, json!({ "rule": "bounce", "key": cid, "title": format!("{name}: list problem"),
                "why": format!("{} of the last {} emails bounced (over {})", pct(br), last_sent.len(), pct(num("bounce_warn"))),
                "next": "Pause and re-check the list's emails", "action": { "kind": "pause_campaign", "campaign_id": cid, "recheck": true } })).await?;
        }
        // 7) A mailbox well behind its campaign: replies under a third, or bounces over twice and over 3%.
        let camp = sum(list, &pos);
        let mut box_of: HashMap<String, Value> = HashMap::new();
        for e in &sent {
            box_of.insert(email(e), e["mailbox"].clone());
        }
        let mut box_order: Vec<String> = vec![];
        let mut by_box: HashMap<String, Vec<&Value>> = HashMap::new();
        for e in list {
            let b = if e["kind"] == "sent" {
                e["mailbox"].clone()
            } else {
                match box_of.get(&email(e)) {
                    Some(b) if !b.is_null() => b.clone(),
                    _ => e["mailbox"].clone(),
                }
            };
            if js::truthy(&b) {
                let b = s(&b);
                if !by_box.contains_key(&b) {
                    box_order.push(b.clone());
                }
                by_box.entry(b).or_default().push(e);
            }
        }
        for b in &box_order {
            let m = sum(&by_box[b], &pos);
            if m.sent < 100. {
                continue;
            }
            let slow = camp.reply_rate >= 0.01
                && m.reply_rate < camp.reply_rate / 2.
                && poisson_le(m.replies, m.contacts * camp.reply_rate) < 0.01;
            let bouncy = m.bounce_rate > num("bounce_warn").max(camp.bounce_rate * 2.)
                && 1. - poisson_le(m.bounces - 1., m.sent * camp.bounce_rate.max(0.005)) < 0.01;
            if slow || bouncy {
                let why = if slow {
                    format!(
                        "{} replies vs {} for {name}",
                        pct(m.reply_rate),
                        pct(camp.reply_rate)
                    )
                } else {
                    format!(
                        "{} bounces vs {} for {name}",
                        pct(m.bounce_rate),
                        pct(camp.bounce_rate)
                    )
                };
                fire(db, ws, &mut fired, json!({ "rule": "mailbox", "key": format!("{cid}:{b}"), "title": format!("{b} looks burned"), "why": why,
                    "next": "Pause this mailbox (swap in a reserve from Sending)", "action": { "kind": "pause_mailbox", "mailbox": b } })).await?;
            }
        }
    }

    // 5–6) Variants: early read at 500 each, firm at 2,000; one variant bringing 80%+ of leads.
    let variants = numbers_by(db, ws, "variant", &ev).await?;
    let mut plan_order: Vec<String> = vec![];
    let mut by_plan: HashMap<String, Vec<(String, Numbers)>> = HashMap::new();
    for (k, n) in variants {
        let mut it = k.splitn(2, '|');
        let plan = it.next().unwrap_or("").to_owned();
        let v = it.next().unwrap_or("").to_owned();
        if !by_plan.contains_key(&plan) {
            plan_order.push(plan.clone());
        }
        by_plan.entry(plan).or_default().push((v, n));
    }
    for plan_id in &plan_order {
        let vs = &by_plan[plan_id];
        let on: HashSet<String> = sqlx::query_scalar(
            "select key from campaign_variants where plan_id::text = $1 and status = 'on'",
        )
        .bind(plan_id)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();
        let live: Vec<&(String, Numbers)> = vs.iter().filter(|x| on.contains(&x.0)).collect();
        if live.len() < 2 {
            continue;
        }
        let plan: String =
            sqlx::query_scalar::<_, String>("select name from campaign_plans where id::text = $1")
                .bind(plan_id)
                .fetch_optional(db)
                .await?
                .unwrap_or_else(|| "Campaign".into());
        let leads: f64 = live.iter().map(|x| x.1.positive).sum();
        let by_positive = leads >= num("min_leads");
        let metric = |n: &Numbers| {
            if by_positive {
                n.positive_rate
            } else {
                n.reply_rate
            }
        };
        let mut sorted = live.clone();
        sorted.sort_by(|a, b| {
            metric(&b.1)
                .partial_cmp(&metric(&a.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let best = sorted[0];
        let worst = sorted[sorted.len() - 1];
        let min_sent = live
            .iter()
            .map(|x| x.1.contacts)
            .fold(f64::INFINITY, f64::min);
        for (stage, at) in [
            ("firm", num("variant_firm")),
            ("early", num("variant_early")),
        ] {
            if min_sent >= at && metric(&best.1) > 0. && metric(&best.1) >= metric(&worst.1) * 1.3 {
                let word = if by_positive {
                    "positive replies"
                } else {
                    "replies"
                };
                fire(db, ws, &mut fired, json!({ "rule": format!("variant_{stage}"), "key": format!("{plan_id}:{}", worst.0),
                    "title": format!("{plan}: {stage} read, {} beats {}", best.0, worst.0),
                    "why": format!("{} {} {word} vs {} {} {word}, {}+ people each", best.0, pct(metric(&best.1)), worst.0, pct(metric(&worst.1)), js::locale(min_sent))
                        ,
                    "next": format!("Stop {}; new people go to the others", worst.0),
                    "action": { "kind": "stop_variant", "plan_id": plan_id, "variant": worst.0, "why": format!("{stage} read: {} beat it", best.0) } })).await?;
                break;
            }
        }
        if by_positive && leads > 0. && best.1.positive / leads >= num("winner_share") {
            fire(db, ws, &mut fired, json!({ "rule": "winner", "key": format!("{plan_id}:{}", best.0),
                "title": format!("{plan}: {} brings {}% of leads", best.0, js::num_str(js::round((100. * best.1.positive) / leads))),
                "why": format!("{} of {} positive replies", js::num_str(best.1.positive), js::num_str(leads)),
                "next": format!("Put all volume on {}", best.0), "action": { "kind": "only_variant", "plan_id": plan_id, "variant": best.0 } })).await?;
        }
    }

    // 9) Segment fully emailed: an approved plan with nobody left to send and no push for 3 days.
    let plans: Vec<(String, String)> = sqlx::query_as(
        "select id::text, name from campaign_plans where workspace_id::text = $1 and status = 'approved'",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    for (pid, pname) in plans {
        let left: i32 = sqlx::query_scalar("select count(*)::int from outbound_emails e where e.plan_id::text = $1 and not exists (select 1 from sends s where s.row_id = e.row_id)")
            .bind(&pid)
            .fetch_one(db)
            .await?;
        let last: Option<DateTime<Utc>> =
            sqlx::query_scalar("select max(created_at) from sends where plan_id::text = $1")
                .bind(&pid)
                .fetch_one(db)
                .await?;
        if left == 0
            && let Some(last) = last
            && (now - last).num_milliseconds() > 3 * 86_400_000
        {
            fire(db, ws, &mut fired, json!({ "rule": "segment_done", "key": pid, "title": format!("{pname}: everyone emailed"),
                "why": "Nobody left in this segment who hasn't been emailed", "next": "Plan the next campaign: a new segment or a new angle",
                "action": { "kind": "plan_next", "plan_id": pid } })).await?;
        }
    }

    // 11–12) Contacts per lead by play and by segment (scale it, or pause with undo), and circle back 6 weeks on.
    Box::pin(super::r#loop::pcpl_rules(db, ws, &ev, &mut fired)).await?;
    Box::pin(super::r#loop::circle_back_rules(db, ws, &mut fired, now)).await?;

    // 10) Monday: the weekly audit.
    if now.weekday().num_days_from_sunday() == 1
        && ev
            .iter()
            .any(|e| e["kind"] == "sent" && now_ms - at_ms(e) < 7. * day)
    {
        fire(db, ws, &mut fired, json!({ "rule": "weekly", "key": monday(now), "title": "Weekly audit", "why": "Last week's numbers by campaign, variant and mailbox",
            "next": "Open Results", "action": { "kind": "open_results" } })).await?;
    }
    Ok(fired)
}

async fn switch_by_person(
    db: &PgPool,
    ws: &str,
    snd: &super::sender::Sender,
    campaign: &str,
    on: bool,
) -> Result<()> {
    let who = Who::approval(None, "card");
    super::goes::switch(db, ws, snd, campaign, on, None, &who, "Set by a person").await?;
    if on {
        sqlx::query(
            "update needs_attention set grp = 'done', done_at = now(), urgent = null, sub = 'Resumed' where company_id = $1::uuid and id = $2 and grp <> 'done'",
        )
        .bind(ws)
        .bind(format!("bounce-pause:{campaign}"))
        .execute(db)
        .await?;
    }
    Ok(())
}

/// "Resume campaign" on the Work card of an automatic pause: the same as Undo on its Outbound card.
pub async fn resume_campaign(db: &PgPool, ws: &str, campaign: &str) -> Result<()> {
    let card: Option<String> = sqlx::query_scalar(
        "select id::text from outbound_cards where workspace_id::text = $1 and rule = 'bounce_stop' and status = 'done' and undo->>'campaign_id' = $2
          order by created_at desc limit 1",
    )
    .bind(ws)
    .bind(campaign)
    .fetch_optional(db)
    .await?;
    if let Some(c) = card {
        act_on_card(db, ws, &c, "undo").await?;
        return Ok(());
    }
    let Some(snd) = sender_for(db, ws, "instantly").await? else {
        return say("Instantly isn't connected");
    };
    switch_by_person(db, ws, &snd, campaign, true).await
}

/// The person hears about an automatic pause at once: Work, marked urgent, with why and one button to resume.
async fn say_paused(db: &PgPool, ws: &str, campaign: &str, title: &str, why: &str) -> Result<()> {
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, secondary_action, source, action, alt_action)
           values ($1::uuid, $2, 'outbound', 'needs', 'stopped', $3, $4, $5, $6, $2, $7, $8)
         on conflict (company_id, id) do update set grp = 'needs', urgent = 'stopped', title = excluded.title, sub = excluded.sub,
           primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, done_at = null,
           action = excluded.action, alt_action = excluded.alt_action",
    )
    .bind(ws)
    .bind(format!("bounce-pause:{campaign}"))
    .bind(title)
    .bind(why)
    .bind(json!({ "label": "Resume campaign" }))
    .bind(json!({ "label": "Keep it paused" }))
    .bind(json!({ "kind": "action", "name": "effects.resumeCampaign", "body": { "campaign": campaign }, "say": "Resumed" }))
    .bind(json!({ "kind": "done", "say": "Kept paused" }))
    .execute(db)
    .await?;
    Ok(())
}

// ---- cards: act, dismiss, undo --------------------------------------------------------------------------------------
pub async fn act_on_card(db: &PgPool, ws: &str, id: &str, what: &str) -> Result<Value> {
    let c: Value = sqlx::query_scalar(
        "select to_jsonb(c) from outbound_cards c where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_one(db)
    .await?;
    if what == "dismiss" {
        sqlx::query("update outbound_cards set status = 'dismissed', resolved_at = now() where id::text = $1")
            .bind(id)
            .execute(db)
            .await?;
        return Ok(json!({ "ok": true }));
    }
    let a = if what == "undo" {
        c["undo"].clone()
    } else {
        c["action"].clone()
    };
    if a.is_null() {
        return say(if what == "undo" {
            "Nothing to undo"
        } else {
            "Nothing to do"
        });
    }
    let snd = sender_for(db, ws, "instantly").await?;
    let need = || {
        snd.as_ref()
            .ok_or_else(|| super::Error::Say("Instantly isn't connected".into()))
    };
    let mut result = Value::Null;
    let kind = a["kind"].as_str().unwrap_or("");
    let undo: Value = match kind {
        "pause_campaign" => {
            switch_by_person(db, ws, need()?, &s(&a["campaign_id"]), false).await?;
            json!({ "kind": "resume_campaign", "campaign_id": a["campaign_id"] })
        }
        "resume_campaign" => {
            switch_by_person(db, ws, need()?, &s(&a["campaign_id"]), true).await?;
            json!({ "kind": "pause_campaign", "campaign_id": a["campaign_id"] })
        }
        "pause_mailbox" => {
            need()?.pause_mailbox(&s(&a["mailbox"])).await?;
            json!({ "kind": "resume_mailbox", "mailbox": a["mailbox"] })
        }
        "resume_mailbox" => {
            need()?.resume_mailbox(&s(&a["mailbox"])).await?;
            json!({ "kind": "pause_mailbox", "mailbox": a["mailbox"] })
        }
        "stop_variant" => {
            sqlx::query("update campaign_variants set status = 'stopped', why_stopped = $3 where plan_id::text = $1 and key = $2")
                .bind(s(&a["plan_id"]))
                .bind(s(&a["variant"]))
                .bind(if a["why"].is_null() { "Stopped from a card".to_owned() } else { s(&a["why"]) })
                .execute(db)
                .await?;
            json!({ "kind": "start_variants", "plan_id": a["plan_id"], "variants": [a["variant"]] })
        }
        "only_variant" => {
            let others: Vec<String> = sqlx::query_scalar("select key from campaign_variants where plan_id::text = $1 and key <> $2 and status = 'on'")
                .bind(s(&a["plan_id"]))
                .bind(s(&a["variant"]))
                .fetch_all(db)
                .await?;
            sqlx::query("update campaign_variants set status = 'stopped', why_stopped = $3 where plan_id::text = $1 and key = any($2)")
                .bind(s(&a["plan_id"]))
                .bind(&others)
                .bind(format!("All volume on {}", s(&a["variant"])))
                .execute(db)
                .await?;
            json!({ "kind": "start_variants", "plan_id": a["plan_id"], "variants": others })
        }
        "start_variants" => {
            let keys: Vec<String> = a["variants"]
                .as_array()
                .map(|x| x.iter().map(s).collect())
                .unwrap_or_default();
            sqlx::query("update campaign_variants set status = 'on', why_stopped = null where plan_id::text = $1 and key = any($2)")
                .bind(s(&a["plan_id"]))
                .bind(&keys)
                .execute(db)
                .await?;
            Value::Null
        }
        "ramp_undo" => {
            super::ramp::undo_step_back(db, ws, &s(&a["ramp_id"])).await?;
            Value::Null
        }
        "checklist" | "plan_next" | "open_results" | "open" => Value::Null,
        "pause_play" | "resume_play" | "pause_segment" | "resume_segment" | "scale_play"
        | "unscale_play" | "circle_back" | "drop_circle_back" | "find_more" | "drop_more" => {
            let (u, r) = Box::pin(super::r#loop::do_action(db, ws, &a)).await?;
            result = r;
            u
        }
        _ => return say("That action isn't available"),
    };
    let line = result["line"]
        .as_str()
        .filter(|l| !l.is_empty())
        .map(str::to_owned);
    sqlx::query("update outbound_cards set status = $2, undo = $3, resolved_at = now(), next = coalesce($4, next) where id::text = $1")
        .bind(id)
        .bind(if what == "undo" { "undone" } else { "done" })
        .bind(if what == "undo" || undo.is_null() { None } else { Some(&undo) })
        .bind(line)
        .execute(db)
        .await?;
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    out.insert("undo".into(), json!(!undo.is_null()));
    if kind == "circle_back" && js::truthy(&undo["table_id"]) {
        out.insert("table_id".into(), undo["table_id"].clone());
    }
    if !result.is_null() {
        out.insert("more".into(), result);
    }
    Ok(Value::Object(out))
}

/// The daily `outbound_rules` task: every workspace that sent or heard back lately, then the quiet benchmark share.
pub async fn rules_tick(db: &PgPool, now: DateTime<Utc>) -> Result<usize> {
    let ws: Vec<String> = sqlx::query_scalar(
        "select distinct workspace_id::text from outbound_events where at > now() - interval '30 days'
         union select distinct workspace_id::text from sends where workspace_id is not null and created_at > now() - interval '80 days'",
    )
    .fetch_all(db)
    .await?;
    let mut fired = 0;
    for w in &ws {
        if let Ok(f) = evaluate(db, w, now).await {
            fired += f.len();
        }
    }
    let plans: Vec<String> =
        sqlx::query_scalar("select distinct workspace_id::text from list_plans")
            .fetch_all(db)
            .await?;
    for w in plans {
        super::shared::contribute_quietly(db, &w).await;
    }
    Ok(fired)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hours_in_words_and_checked() {
        let mut t = Value::Object(default_thresholds());
        let w = |t: &Value| hours_of(t).map(|h| h.words());
        assert_eq!(
            w(&t).as_deref(),
            Ok("Monday to Friday, 9 AM to 5 PM New York time")
        );
        t["days"] = json!([4, 2]);
        t["hours_from"] = json!("08:30");
        t["timezone"] = json!("America/Los_Angeles");
        assert_eq!(
            w(&t).as_deref(),
            Ok("Tuesday, Thursday, 8:30 AM to 5 PM Los Angeles time")
        );
        t["hours_to"] = json!("08:00");
        assert!(w(&t).is_err());
        t["hours_to"] = json!("18:00");
        t["days"] = json!([]);
        assert!(w(&t).is_err());
        t["days"] = json!([1]);
        t["timezone"] = json!("Mars/Base");
        assert!(w(&t).is_err());
    }
}
