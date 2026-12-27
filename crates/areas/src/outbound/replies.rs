//! The reply inbox (Node `outbound/replies.ts`): every reply gets an intent (the judge, or plain rules on mock data), a
//! one-line reason and a draft from the company's AI. Nothing is sent until a person clicks Send; the sending tool
//! answers in the same thread and mailbox. Hot intents alert now (Slack + badge), with a second Slack message at 5
//! minutes; opt-outs become never-contact.

use super::goes::{REPLY, fail_of, not_out};
use super::sender::{Out, ReceivedEmail, Reply, sender_for};
use super::{Error, Result, s, say};
use crate::toolkit::js;
use chrono::{Datelike, Duration, Utc};
use gtm_db::effects::{self, Fail, Key, Who};
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// Intent → (label, hot, tone), in Node's order.
pub const INTENT: [(&str, &str, bool, &str); 11] = [
    ("interested", "Interested", true, "good"),
    ("meeting", "Wants a meeting", true, "good"),
    ("more_info", "Wants more info", true, "acc"),
    ("price", "Asks the price", true, "acc"),
    ("wrong_person", "Wrong person", true, "warn"),
    ("not_now", "Not now", false, "mute"),
    ("no", "No", false, "mute"),
    ("opt_out", "Opted out", false, "bad"),
    ("ooo", "Out of office", false, "mute"),
    ("left", "Left the company", false, "mute"),
    ("other", "Needs a look", true, "warn"),
];
pub fn intent_label(i: &str) -> Option<&'static str> {
    INTENT.iter().find(|x| x.0 == i).map(|x| x.1)
}
pub fn is_hot(i: &str) -> bool {
    INTENT.iter().any(|x| x.0 == i && x.2)
}
pub fn intents_json() -> Value {
    Value::Object(
        INTENT
            .iter()
            .map(|(k, l, h, t)| ((*k).into(), json!({ "label": l, "hot": h, "tone": t })))
            .collect(),
    )
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("re")
}
pub(crate) static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| re(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+"));
static OPT_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^\s*(pass|no thanks|no thank you|unsubscribe|remove me|stop)\s*[.!]?\s*$")
});
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)\n>.*$"));
static WROTE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)On .{5,80} wrote:[\s\S]*$"));
static LEFT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(no longer (with|at|works? (at|for|here)|employed)|(has|have) left (the company|the business|the firm|the team)|left the company|moved on from|is no longer here|isn't with us anymore)\b",
    )
});
static OOO: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(out of (the )?office|on (annual |parental )?leave|on vacation|away until|limited access to email|automatic reply|auto-reply)\b",
    )
});
static OPT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(unsubscribe|remove me|stop (emailing|contacting|writing)|take me off|opt me out|(don['’]?t|do not|never) (email|contact|write to) (me|us)|don't email|do not email)\b",
    )
});
/// "Don't contact me until March" is a date to come back, not a stop.
static UNTIL: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(don['’]?t|do not) (email|contact|write to) (me|us) (again )?(until|till|before)\b")
});
static WRONG: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(wrong person|not the right person|not the (best|right) contact|you should (talk|speak) to|reach out to|best person|handles (this|that)|in charge of)\b",
    )
});
static ASK_WORDS: LazyLock<Regex> = LazyLock::new(|| re(r"\b(contact|talk|speak|email|cc|loop)\b"));
static NO: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(not interested|no interest|we('| a)re (all )?set|already (have|use|work with)|no need|don't need|not a fit|not for us)\b",
    )
});
static NOT_NOW: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(not now|not right now|not at the moment|later this year|next (quarter|year|month)|q[1-4]\b|circle back|reach out in|check back|after (the|our) )",
    )
});
static PRICE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(price|pricing|cost|how much|rates?|budget|quote)\b"));
static MEET: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(call|meet|meeting|chat|calendar|calendly|book|zoom|teams|monday|tuesday|wednesday|thursday|friday|tomorrow|next week|\d{1,2}(:\d\d)?\s?(am|pm))\b",
    )
});
static MORE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(send (it|me|over|more|the)|more info|more information|details|tell me more|case study|deck|link|share)\b",
    )
});
static YES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(interested|sounds good|sounds interesting|sure|yes|keen|open to|happy to|let'?s|love to|go ahead|curious)\b",
    )
});

/// A reply's own words: the quoted thread and "On … wrote:" cut off, trimmed.
pub fn own_words(text: &str) -> String {
    let t = QUOTED.replace(text, "");
    let t = WROTE.replace(&t, "");
    js::trim(&t).to_owned()
}

/// Plain rules: intent and a one-line reason.
pub fn rule_intent(t: &str, auto_reply: bool) -> (&'static str, String) {
    let s = t.to_lowercase();
    if LEFT.is_match(&s) {
        return ("left", "Left the company".into());
    }
    if auto_reply || OOO.is_match(&s) {
        return ("ooo", "Automatic out-of-office reply".into());
    }
    if UNTIL.is_match(&s) && !OPT_WORDS.is_match(t) {
        return ("not_now", "Maybe later".into());
    }
    if OPT_WORDS.is_match(t) || OPT.is_match(&s) {
        return ("opt_out", "Asked to stop".into());
    }
    if WRONG.is_match(&s) || (EMAIL_RE.is_match(t) && ASK_WORDS.is_match(&s)) {
        return (
            "wrong_person",
            match EMAIL_RE.find(t) {
                Some(m) => format!("Named {}", m.as_str()),
                None => "Says someone else handles it".into(),
            },
        );
    }
    if NO.is_match(&s) {
        return ("no", "Not interested".into());
    }
    if NOT_NOW.is_match(&s) {
        return ("not_now", "Maybe later".into());
    }
    if PRICE.is_match(&s) {
        return ("price", "Asks the price".into());
    }
    if MEET.is_match(&s) {
        return ("meeting", "Asks for a call or gives a time".into());
    }
    if MORE.is_match(&s) {
        return ("more_info", "Asks for more".into());
    }
    if YES.is_match(&s) {
        return ("interested", "Positive reply".into());
    }
    ("other", "Unclear, needs a look".into())
}

/// Intent with a one-line reason and the email it names. Mock data: plain rules; otherwise the judge.
pub async fn classify_reply(
    db: &PgPool,
    ws: &str,
    text: &str,
    auto_reply: bool,
) -> Result<(String, String, Option<String>)> {
    let t = own_words(text);
    let named = EMAIL_RE.find(&t).map(|m| m.as_str().to_lowercase());
    let (ri, rr) = rule_intent(&t, auto_reply);
    if !Out::for_ws(ws).live_judge || t.is_empty() {
        return Ok((ri.into(), rr, named));
    }
    let labels: Vec<String> = [
        "interested",
        "more_info",
        "meeting",
        "wrong_person",
        "price",
        "not_now",
        "no",
        "opt_out",
        "ooo",
        "left",
    ]
    .map(String::from)
    .to_vec();
    let ctx: gtm_ai::judgments::Context = vec![
        ("reply".into(), json!(t)),
        ("automatic".into(), json!(auto_reply)),
    ];
    let (label, cost) = crate::abm::classify(
        "Classify this reply to a cold email. interested = positive, open to it; more_info = asks for details, a link or material; meeting = asks for a call or gives a time; wrong_person = says someone else handles it or names them; price = asks what it costs; not_now = maybe later, or only \"not now\"; no = not interested; opt_out = asks to stop, or answers only with an opt-out word (pass, no thanks, unsubscribe); ooo = out-of-office or automatic reply; left = the person no longer works there.",
        &labels,
        ctx,
        ws,
    )
    .await
    .map_err(|e| Error::Say(e.to_string()))?;
    gtm_engine::credits::charge(db, ws, cost, "judge", crate::abm::credits()).await?;
    let reason = if ri == label {
        rr
    } else {
        format!(
            "Read as {}",
            intent_label(&label).unwrap_or("Reply").to_lowercase()
        )
    };
    Ok((label, reason, named))
}

/// `fmtHour`: 14 → "2 PM".
fn fmt_hour(h: i64) -> String {
    format!(
        "{} {}",
        if h % 12 == 0 { 12 } else { h % 12 },
        if h < 12 { "AM" } else { "PM" }
    )
}

/// Two specific times, tomorrow and the day after (working days, working hours from Settings).
pub fn propose_slots(t: &Value, from: chrono::DateTime<Utc>) -> Vec<String> {
    let h1 = js::to_number(&json!(s(&t["hours_from"]).split(':').next().unwrap_or(""))) as i64;
    let hours = [h1 + 1, h1 + 5];
    let tzs = s(&t["timezone"]);
    let tz = match tzs.as_str() {
        "America/New_York" => "ET".to_owned(),
        "Europe/London" => "UK time".to_owned(),
        _ => tzs,
    };
    let days: Vec<i64> = t["days"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    let mut out = vec![];
    let mut d = from;
    if days.is_empty() {
        return out;
    }
    while out.len() < 2 {
        d += Duration::days(1);
        if !days.contains(&i64::from(d.weekday().num_days_from_sunday())) {
            continue;
        }
        let day = d.format("%a, %b %-d").to_string();
        out.push(format!("{day} at {} {tz}", fmt_hour(hours[out.len()])));
    }
    out
}

/// "Not now": a date to come back, from what they said (next quarter, Q3, next month), else 90 days.
pub fn snooze_date(text: &str, from: chrono::DateTime<Utc>) -> String {
    let s = text.to_lowercase();
    static Q: LazyLock<Regex> = LazyLock::new(|| re(r"\bq([1-4])\b"));
    if let Some(c) = Q.captures(&s) {
        let m = (c[1].parse::<i32>().unwrap_or(1) - 1) * 3;
        let y = if from.month0() as i32 >= m {
            from.year() + 1
        } else {
            from.year()
        };
        return format!("{y}-{:02}-01", m + 1);
    }
    let first_of = |y: i32, m0: i32| {
        let y = y + m0.div_euclid(12);
        let m = m0.rem_euclid(12) as u32 + 1;
        chrono::NaiveDate::from_ymd_opt(y, m, 1).expect("date")
    };
    let d = if s.contains("next month") {
        first_of(from.year(), from.month0() as i32 + 1)
    } else if s.contains("next year") {
        chrono::NaiveDate::from_ymd_opt(from.year() + 1, 1, 15).expect("date")
    } else if s.contains("next quarter") {
        first_of(from.year(), from.month0() as i32 + 3)
    } else {
        (from + Duration::days(90)).date_naive()
    };
    d.format("%Y-%m-%d").to_string()
}

fn first_name(n: &Value) -> String {
    let n = s(n);
    js::trim(&n)
        .split(js::is_ws)
        .next()
        .filter(|x| !x.is_empty())
        .unwrap_or("there")
        .to_owned()
}
fn cap(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The reply templates (Node `draftFor`'s `tmpl`), before the AI fits them to what they said.
pub fn template(
    intent: &str,
    r: &Value,
    slots: &[String],
    offer: Option<&Value>,
) -> Option<String> {
    let (s1, s2) = (
        slots.first().cloned().unwrap_or_default(),
        slots.get(1).cloned().unwrap_or_default(),
    );
    let nm = if js::truthy(&r["name"]) {
        format!(", {}", first_name(&r["name"]))
    } else {
        String::new()
    };
    let promise = offer.map(|o| s(&o["promise"])).unwrap_or_default();
    let asset = offer.map(|o| s(&o["asset_url"])).unwrap_or_default();
    Some(match intent {
        "interested" => format!(
            "Great to hear{nm}. Would {s1} or {s2} work for a short call? I'll send the invite."
        ),
        "more_info" => format!(
            "Here it is{}. Happy to walk you through it on a short call, {s1} or {s2}?",
            if asset.is_empty() {
                String::new()
            } else {
                format!(": {asset}")
            }
        ),
        "meeting" => format!(
            "That works{nm}. I'll send an invite for {s1}. If another time suits you better, just say which."
        ),
        "wrong_person" => {
            let local = s(&r["named_email"]);
            let local = local.split('@').next().unwrap_or("");
            let w = local.split(['.', '_', '-']).next().unwrap_or("");
            let who = cap(if w.is_empty() { "there" } else { w });
            let colleague = if js::truthy(&r["name"]) {
                first_name(&r["name"])
            } else {
                "Your colleague".into()
            };
            let about = if promise.is_empty() {
                String::new()
            } else {
                let mut c = promise.chars();
                let f = c
                    .next()
                    .map(|f| f.to_lowercase().collect::<String>())
                    .unwrap_or_default();
                let rest = c.as_str();
                format!(" about this: {f}{}", rest.strip_suffix('.').unwrap_or(rest))
            };
            format!(
                "Hi {who},\n\n{colleague} suggested I reach out to you{about}. Open to a short call {s1}?"
            )
        }
        "price" => format!(
            "It depends on what you need, so I'd rather not guess. A 7-minute call would let me give you a real number: {s1} or {s2}?"
        ),
        "other" => format!("Thanks{nm}. Happy to help. Would a short call {s1} be useful?"),
        _ => return None,
    })
}

/// The company's AI writing one field (Node `writeOrExtract`), with the raw reply for the "Used: [ids]" line.
pub(crate) async fn write_field(
    o: &Out,
    prompt: &str,
    schema: Option<&Value>,
    context: &Value,
) -> Result<(Value, String)> {
    if o.writer_mock {
        return Ok((gtm_ai::writer::mock_write(context), String::new()));
    }
    let c = o.ai_client()?;
    if !c.config.configured() {
        return Err(Error::NotConnected(gtm_ai::NOT_CONFIGURED.into()));
    }
    let prompt = gtm_ai::writer::field_prompt(prompt, context, schema, false);
    let text = c
        .complete(
            &prompt,
            None,
            true,
            &gtm_ai::ChatOptions {
                timeout_ms: Some(120_000),
                ..Default::default()
            },
        )
        .await?;
    let v =
        super::json_in(&text).ok_or_else(|| Error::Say("The writer did not return JSON".into()))?;
    Ok((v, text))
}

/// The draft: the AI writes it from the template, thread, offer and research. WRITER=mock: the templates.
pub async fn draft_for(db: &PgPool, ws: &str, r: &Value) -> Result<Option<String>> {
    let t = super::rules::get_thresholds(db, ws).await?;
    let slots = propose_slots(&t, Utc::now());
    let offer: Option<Value> = sqlx::query_scalar(
        "select jsonb_build_object('promise', promise, 'asset_url', asset_url) from outbound_offers where workspace_id::text = $1 order by created_at limit 1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let intent = s(&r["intent"]);
    let Some(base) = template(&intent, r, &slots, offer.as_ref()) else {
        return Ok(None);
    };
    let o = Out::for_ws(ws);
    if o.writer_mock {
        return Ok(Some(base));
    }
    let k = crate::write::knowledge::knowledge_for(db, ws, "outbound").await;
    // Answer in the language they wrote in; when that's unclear, the company's "Write in" language.
    let lang = crate::b::write_in::line_for(db, ws).await;
    let prompt = crate::write::knowledge::with_knowledge(
        &format!(
            "Write the reply to this person's answer to our cold email. Start from this template and keep its meaning, times and length; make it fit what they actually said. Plain words, no dashes, no exclamation marks, under 60 words. Nothing invented. Reply in the language they wrote in; if that's unclear: {lang} Template:\n{base}"
        ),
        &k,
    );
    let ctx = json!({
        "their_reply": s(&r["body"]), "their_name": s(&r["name"]), "company": s(&r["company"]),
        "offer": offer.as_ref().map(|o| s(&o["promise"])).unwrap_or_default(), "intent": intent,
    });
    match write_field(&o, &prompt, None, &ctx).await {
        Ok((out, _)) => {
            let text = if out["text"].is_null() {
                base
            } else {
                js::string(&out["text"])
            };
            Ok(Some(text.replace(['—', '–'], ",")))
        }
        Err(Error::NotConnected(_)) => Ok(Some(base)),
        Err(e) => Err(e),
    }
}

/// Who this is: name, company and title from our send.
async fn person_for(db: &PgPool, ws: &str, email: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar(
        "select jsonb_build_object('send_id', s.id, 'campaign_id', s.campaign_id, 'name', coalesce(c.value->'data'->>'name', rw.data->>'full_name'), 'company', rw.data->>'company', 'title', c.value->'data'->>'title')
           from sends s join tables t on t.id = s.table_id join rows rw on rw.id = s.row_id
           left join lateral (select c.value from cells c where c.row_id = s.row_id and c.value->'data' ? 'title' and c.value->'data' ? 'name' limit 1) c on true
          where t.workspace_id::text = $1 and lower(s.email) = $2 order by s.created_at desc limit 1",
    )
    .bind(ws)
    .bind(email.to_lowercase())
    .fetch_optional(db)
    .await?)
}

fn safe(at: &str) -> chrono::DateTime<Utc> {
    js::parse_date(at)
        .and_then(|ms| chrono::DateTime::from_timestamp_millis(ms as i64))
        .unwrap_or_else(Utc::now)
}

/// Takes in new replies for these leads (or everything since a date), classifies, acts, drafts and alerts.
pub async fn intake(
    db: &PgPool,
    ws: &str,
    app: &str,
    leads: &[String],
    since: Option<&str>,
) -> Result<usize> {
    let Some(snd) = sender_for(db, ws, app).await? else {
        return Ok(0);
    };
    let mut got: Vec<ReceivedEmail> = vec![];
    if let Some(since) = since {
        got.extend(snd.received(Some(since), None).await?);
    }
    let mut seen: Vec<String> = vec![];
    for l in leads {
        let l = l.to_lowercase();
        if seen.contains(&l) {
            continue;
        }
        got.extend(snd.received(None, Some(&l)).await?);
        seen.push(l);
    }
    let mut added = 0;
    for e in got {
        if e.from.is_empty() {
            continue;
        }
        let p = person_for(db, ws, &e.from).await?.unwrap_or(Value::Null);
        let campaign = e
            .campaign_id
            .clone()
            .or_else(|| p["campaign_id"].as_str().map(str::to_owned));
        let ins: Option<Value> = sqlx::query_scalar(
            "insert into outbound_replies (workspace_id, app, external_id, thread_id, mailbox, email, name, company, title, campaign_id, send_id, subject, body, received_at)
             values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::uuid,$12,$13,$14) on conflict (workspace_id, app, external_id) do nothing returning to_jsonb(outbound_replies.*)",
        )
        .bind(ws)
        .bind(app)
        .bind(&e.id)
        .bind(&e.thread_id)
        .bind(&e.mailbox)
        .bind(&e.from)
        .bind(p["name"].as_str())
        .bind(p["company"].as_str())
        .bind(p["title"].as_str())
        .bind(campaign)
        .bind(p["send_id"].as_str())
        .bind(&e.subject)
        .bind(&e.text)
        .bind(safe(&e.at))
        .fetch_optional(db)
        .await?;
        let Some(row) = ins else { continue };
        added += 1;
        settle(db, ws, &row, e.auto_reply, None).await?;
    }
    Ok(added)
}

/// Only "not now", to an email whose own opt-out line offered those words ("Reply “not now” and I'll stop"): it was
/// promised to stop them, so it does. Any other "not now" means later.
async fn offered_not_now(db: &PgPool, ws: &str, r: &Value) -> Result<bool> {
    static ONLY: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)^[\s"'“”‘’]*not now[\s"'“”‘’.!]*$"#));
    if !ONLY.is_match(&own_words(&s(&r["body"]))) {
        return Ok(false);
    }
    Ok(sqlx::query_scalar(
        r#"select exists(select 1 from sends s join tables t on t.id = s.table_id
             where t.workspace_id::text = $1 and lower(s.email) = $2
               and concat_ws(' ', s.body, s.followup) ~* '(["''“‘]|&quot;)not now(["''”’]|&quot;)')"#,
    )
    .bind(ws)
    .bind(s(&r["email"]).to_lowercase())
    .fetch_one(db)
    .await?)
}

/// Classify, act (never-contact, snooze, close), draft and alert. Also used when a person changes the intent.
async fn settle(
    db: &PgPool,
    ws: &str,
    r: &Value,
    auto_reply: bool,
    forced: Option<&str>,
) -> Result<()> {
    let (intent, reason, named) = match forced {
        Some(f) => (
            f.to_owned(),
            "Set by you".to_owned(),
            r["named_email"].as_str().map(str::to_owned),
        ),
        None => {
            let read = classify_reply(db, ws, &s(&r["body"]), auto_reply).await?;
            if read.0 == "not_now" && offered_not_now(db, ws, r).await? {
                ("opt_out".into(), "Asked to stop".into(), read.2)
            } else {
                read
            }
        }
    };
    let mut status = "open";
    let mut snooze: Option<String> = None;
    let id = s(&r["id"]);
    let email = s(&r["email"]);
    if intent == "opt_out" || intent == "no" {
        status = "closed";
        super::settings::add_do_not_contact(db, ws, &[json!(email)]).await?;
        if let Ok(Some(sn)) = sender_for(db, ws, &s(&r["app"])).await {
            let _ = sn.block(std::slice::from_ref(&email)).await;
        }
    } else if intent == "ooo" || intent == "left" {
        status = "closed";
    } else if intent == "not_now" {
        status = "snoozed";
        snooze = Some(snooze_date(&s(&r["body"]), Utc::now()));
    }
    let mut rr = r.clone();
    rr["intent"] = json!(intent);
    rr["named_email"] = match &named {
        Some(n) => json!(n),
        None => r["named_email"].clone(),
    };
    let draft = draft_for(db, ws, &rr).await?;
    sqlx::query("update outbound_replies set intent = $2, reason = $3, intent_by = $4, status = $5, snooze_until = $6::date, named_email = coalesce($7, named_email), draft = $8 where id::text = $1")
        .bind(&id)
        .bind(&intent)
        .bind(&reason)
        .bind(if forced.is_some() { "person" } else { "ai" })
        .bind(status)
        .bind(snooze)
        .bind(&named)
        .bind(draft)
        .execute(db)
        .await?;
    if is_hot(&intent) && r["alerted_at"].is_null() {
        alert(db, ws, &id, false).await?;
    }
    // Reply mining: a reply that names someone else adds them and proposes them for the same play.
    let mut mined = r.clone();
    mined["intent"] = json!(intent);
    if let Err(e) = Box::pin(super::r#loop::mine_reply(db, ws, &mined, &intent)).await {
        eprintln!("reply mining {e}");
    }
    // After a positive reply: the person goes to the CRM with the source campaign (HubSpot today).
    if ["interested", "meeting", "more_info", "price"].contains(&intent.as_str())
        && super::settings::is_connected(db, ws, "hubspot").await?
        && let Err(e) = to_crm(db, ws, &id).await
    {
        eprintln!("reply {id} to the CRM: {e}");
    }
    Ok(())
}

/// Slack (if connected) and the in-app badge. `late`: the 5-minute second message.
async fn alert(db: &PgPool, ws: &str, id: &str, late: bool) -> Result<()> {
    let r: Value =
        sqlx::query_scalar("select to_jsonb(r) from outbound_replies r where id::text = $1")
            .bind(id)
            .fetch_one(db)
            .await?;
    if super::settings::is_connected(db, ws, "slack").await? {
        let t = super::rules::get_thresholds(db, ws).await?;
        let first_line = s(&r["body"]);
        let first_line = first_line.split('\n').next().unwrap_or("");
        let who = if r["name"].is_null() {
            s(&r["email"])
        } else {
            s(&r["name"])
        };
        let text = format!(
            "{}*{}* · {who}{}{}\n> {}\nAnswer: /outbound/inbox?r={}",
            if late { "Still waiting 5+ min: " } else { "" },
            intent_label(&s(&r["intent"])).unwrap_or("Reply"),
            if js::truthy(&r["title"]) {
                format!(", {}", s(&r["title"]))
            } else {
                String::new()
            },
            if js::truthy(&r["company"]) {
                format!(" at {}", s(&r["company"]))
            } else {
                String::new()
            },
            js::slice(first_line, 280),
            s(&r["id"]),
        );
        slack_once(
            db,
            ws,
            "outbound.slack.reply",
            id,
            &format!(
                "{}{}",
                if late { "late:" } else { "" },
                js::string(&r["snooze_until"])
            ),
            &s(&t["alert_channel"]),
            &text,
        )
        .await?;
    }
    sqlx::query(&format!(
        "update outbound_replies set {} = now() where id::text = $1",
        if late { "late_alert_at" } else { "alerted_at" }
    ))
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// One Slack message to the team, once per target and revision. A failed or unsure post never stops the work it is about.
pub(crate) async fn slack_once(
    db: &PgPool,
    ws: &str,
    kind: &str,
    target: &str,
    rev: &str,
    channel: &str,
    text: &str,
) -> Result<bool> {
    let live = destinations_for(db, ws);
    let a = effects::act(
        db,
        &Key::new(ws, kind, target, rev),
        &Who::rule("slack.alerts"),
        &format!("Slack message in {channel}"),
        &json!({ "channel": channel, "text": text }),
        |_| async {
            use crate::plays::engine::Destinations;
            let said = live
                .slack(ws, channel, text)
                .await
                .map_err(Fail::from_text)?;
            Ok((None, json!({ "said": said })))
        },
    )
    .await?;
    Ok(a.out().is_some())
}

/// Where Slack posts and CRM adds go: the company's connections (demo: what it would do).
pub(crate) fn destinations_for(db: &PgPool, ws: &str) -> crate::plays::destinations::Live {
    let o = Out::for_ws(ws);
    crate::plays::destinations::Live {
        db: db.clone(),
        base: o.composio_base.clone(),
        mock: o.mock,
    }
}

/// Every minute: hot replies still open after 5 minutes get the second message; snoozes that are due come back.
pub async fn reply_clock(db: &PgPool, now: chrono::DateTime<Utc>) -> Result<Value> {
    let hot: Vec<String> = INTENT
        .iter()
        .filter(|x| x.2)
        .map(|x| x.0.to_owned())
        .collect();
    let late: Vec<(String, String)> = sqlx::query_as(
        "select id::text, workspace_id::text from outbound_replies where status = 'open' and intent = any($1) and late_alert_at is null and received_at < $2",
    )
    .bind(&hot)
    .bind(now - Duration::minutes(5))
    .fetch_all(db)
    .await?;
    for (id, ws) in &late {
        alert(db, ws, id, true).await?;
    }
    sqlx::query("update outbound_replies set status = 'open', alerted_at = null where status = 'snoozed' and snooze_until <= $1::date")
        .bind(now.format("%Y-%m-%d").to_string())
        .execute(db)
        .await?;
    Ok(json!({ "late": late.len() }))
}

/// Every 5 minutes: the backup poll of each connected tool's received mail.
pub async fn poll_replies(db: &PgPool) -> Result<usize> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select workspace_id::text from client_secrets where name = 'INSTANTLY_API_KEY'",
    )
    .fetch_all(db)
    .await?;
    let since = (Utc::now() - Duration::days(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let mut n = 0;
    for ws in rows {
        if let Ok(k) = intake(db, &ws, "instantly", &[], Some(&since)).await {
            n += k;
        }
    }
    Ok(n)
}

// ---- the screen -------------------------------------------------------------------------------------------------------
pub async fn inbox(db: &PgPool, ws: &str) -> Result<Value> {
    let mut rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select r.id, r.email, r.name, r.company, r.title, r.mailbox, r.subject, r.body, r.intent, r.reason, r.intent_by, r.status, r.snooze_until, r.named_email, r.draft, r.answer, r.received_at, r.alerted_at, r.answered_at,
                case when x.id is null then null else jsonb_build_object('id', x.id, 'status', x.status, 'name', x.name, 'email', x.email, 'title', x.title, 'why', x.why, 'play_id', x.play_id, 'table_id', x.table_id, 'play', p.name) end as mined
           from outbound_replies r left join outbound_reply_contacts x on x.reply_id = r.id left join plays p on p.id = x.play_id
          where r.workspace_id::text = $1 order by r.received_at desc limit 300) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let hot = rows
        .iter()
        .filter(|r| r["status"] == "open" && is_hot(&s(&r["intent"])))
        .count();
    // One message per person: a "wrong person" answer goes to someone new; if Review already has a draft for them, or
    // they're in another thread, the thread says so instead of offering a second email.
    for r in rows.iter_mut() {
        if r["intent"] == "wrong_person"
            && js::truthy(&r["named_email"])
            && (r["status"] == "open" || r["status"] == "snoozed")
        {
            let taken = super::onemessage::taken_for_thread(
                db,
                ws,
                &s(&r["named_email"]),
                Some(&s(&r["id"])),
            )
            .await?;
            r["taken"] = taken.unwrap_or(Value::Null);
        }
    }
    Ok(json!({ "replies": rows, "hot": hot, "intents": intents_json() }))
}

async fn reply_row(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(r) from outbound_replies r where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_one(db)
    .await?)
}

/// The person changes the intent in one click: everything that follows from it runs again.
pub async fn set_intent(db: &PgPool, ws: &str, id: &str, intent: &Value) -> Result<Value> {
    let i = intent.as_str().unwrap_or("");
    if intent_label(i).is_none() {
        return say("Pick a reply type from the list");
    }
    let r = reply_row(db, ws, id).await?;
    settle(db, ws, &r, false, Some(i)).await?;
    Ok(
        sqlx::query_scalar("select to_jsonb(r) from outbound_replies r where id::text = $1")
            .bind(id)
            .fetch_one(db)
            .await?,
    )
}

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| re(r"\{\{|\[[A-Z ]+\]"));
static RE_PREFIX: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^re:"));

/// Send: the sending tool answers in the same thread, from the same mailbox. Wrong person: a new email to them, the
/// original contact cc'd.
///
/// Claimed before the call (`goes::REPLY`), so it never goes twice: one Instantly took whose "answered" write failed is
/// only saved on the next press; one whose outcome is unknown (the app stopped mid-send, a lost answer) is looked up in
/// Instantly's sent mail, and until it's found there, a person says on its "Check this first" card.
pub async fn send_reply(db: &PgPool, ws: &str, id: &str, text: &str) -> Result<Value> {
    let r = reply_row(db, ws, id).await?;
    if r["status"] == "answered" {
        return say("Already answered");
    }
    let body = js::trim(text).to_owned();
    if body.is_empty() {
        return say("Write the reply first");
    }
    if PLACEHOLDER.is_match(&body) {
        return say("Fill the placeholder first");
    }
    let Some(snd) = sender_for(db, ws, &s(&r["app"])).await? else {
        return say("Instantly isn't connected");
    };
    let subj = s(&r["subject"]);
    let subject = if RE_PREFIX.is_match(&subj) {
        if r["subject"].is_null() {
            String::new()
        } else {
            subj
        }
    } else {
        js::trim(&format!("Re: {subj}")).to_owned()
    };
    let mut rep = Reply {
        reply_to: s(&r["external_id"]),
        mailbox: s(&r["mailbox"]),
        subject,
        text: body.clone(),
        ..Default::default()
    };
    if r["intent"] == "wrong_person" {
        let named = s(&r["named_email"]);
        if !js::truthy(&r["named_email"]) {
            return say("Add the email of the person they named");
        }
        if let Some(t) = super::onemessage::taken_for_thread(db, ws, &named, Some(id)).await? {
            return say(s(&t["label"]));
        }
        rep.to = vec![named];
        rep.cc = vec![s(&r["email"])];
    }
    let who = Who::approval(None, "inbox");
    let to = if rep.to.is_empty() {
        s(&r["email"])
    } else {
        rep.to.join(", ")
    };
    // One answer per reply, whatever its words: a retry or a second window gets the one that went.
    let a = effects::act(
        db,
        &Key::new(ws, REPLY, id, "answer"),
        &who,
        &format!("Reply to {to}"),
        &json!({ "text": body, "to": rep.to, "cc": rep.cc }),
        |_| async {
            let mid = snd.reply(&rep).await.map_err(|e| fail_of(&e))?;
            Ok((mid.clone(), json!({ "id": mid, "text": rep.text })))
        },
    )
    .await?;
    if let gtm_db::effects::Act::Uncertain(_) = &a
        && let Some(x) = effects::open_for(db, ws, REPLY, id).await?
        && x.state == "uncertain"
    {
        let mut leads = vec![s(&r["email"])];
        leads.extend(rep.to.iter().cloned());
        let since = (chrono::Utc::now() - chrono::Duration::seconds(x.age + 120))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let thread = r["thread_id"].as_str();
        let there = snd
            .sent_in_thread(&rep.reply_to, thread, &rep.mailbox, &leads, &since)
            .await;
        // Not there (or Instantly can't say): it stays held, its card asks a person.
        if matches!(there, Ok(true)) {
            let text = s(&x.input["text"]);
            effects::settle_found(db, ws, &x.id, None, &json!({ "text": text })).await?;
            answered(db, ws, id, &text).await?;
            return Ok(json!({ "ok": true }));
        }
    }
    let Some((_, v)) = a.out() else {
        return not_out(&a);
    };
    let went = v["text"].as_str().unwrap_or(&body);
    answered(db, ws, id, went).await?;
    Ok(json!({ "ok": true }))
}

async fn answered(db: &PgPool, ws: &str, id: &str, text: &str) -> Result<()> {
    sqlx::query("update outbound_replies set status = 'answered', answer = $3, answered_at = coalesce(answered_at, now()) where id::text = $1 and workspace_id::text = $2")
        .bind(id)
        .bind(ws)
        .bind(text)
        .execute(db)
        .await?;
    Ok(())
}
/// A person checked an unsure answer and it did go out.
pub async fn it_went(db: &PgPool, ws: &str, id: &str) -> Result<()> {
    let text = effects::latest(db, ws, REPLY, id)
        .await?
        .map(|x| s(&x.input["text"]))
        .unwrap_or_default();
    answered(db, ws, id, &text).await
}

/// A positive reply's person, for HubSpot.
fn crm_person(r: &Value) -> Value {
    let mut p = Map::new();
    p.insert("email".into(), json!(s(&r["email"])));
    for (k, f) in [
        ("full_name", "name"),
        ("company", "company"),
        ("title", "title"),
    ] {
        if js::truthy(&r[f]) {
            p.insert(k.into(), r[f].clone());
        }
    }
    Value::Object(p)
}

/// Add a positive reply's person to HubSpot: only with the standing rule or a yes for this one, once.
pub async fn to_crm(db: &PgPool, ws: &str, id: &str) -> Result<()> {
    let r = reply_row(db, ws, id).await?;
    let p = crm_person(&r);
    let hash = Key::content_revision(&p);
    let who = if r["name"].is_null() {
        s(&r["email"])
    } else {
        s(&r["name"])
    };
    if !crate::sent::crm_allowed(db, ws, &hash).await? {
        crate::sent::ask(
            db,
            ws,
            &crate::sent::Ask {
                id: &format!("crm.write:reply:{id}"),
                agent: "outbound",
                title: &format!("Add {who} to HubSpot?"),
                sub: &format!("They replied: {}", intent_label(&s(&r["intent"])).unwrap_or("interested")),
                yes: (
                    "Add to HubSpot",
                    "effects.allowCrm",
                    json!({ "writes": [hash], "run": { "kind": "reply", "id": id } }),
                    "Added to HubSpot",
                ),
                other: (
                    "Always add",
                    "effects.setRule",
                    json!({ "rule": crate::sent::CRM_RULE, "on": true, "run": { "kind": "reply", "id": id } }),
                    "New ones are added from now on",
                ),
            },
        )
        .await?;
        return Ok(());
    }
    let live = destinations_for(db, ws);
    effects::act(
        db,
        &Key::new(ws, "hubspot.contact", format!("reply:{id}"), &hash),
        &Who::approval(None, crate::sent::CRM_RULE),
        &format!("{who} to HubSpot"),
        &p,
        |_| async {
            use crate::plays::engine::Destinations;
            let said = live
                .crm(ws, "hubspot", vec![p.clone()])
                .await
                .map_err(Fail::from_text)?;
            Ok((None, json!({ "said": said })))
        },
    )
    .await?;
    Ok(())
}

pub async fn snooze(db: &PgPool, ws: &str, id: &str, until: Option<&str>) -> Result<()> {
    sqlx::query("update outbound_replies set status = $3, snooze_until = $4::date where id::text = $1 and workspace_id::text = $2")
        .bind(id)
        .bind(ws)
        .bind(if until.is_some() { "snoozed" } else { "closed" })
        .bind(until)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_named(db: &PgPool, ws: &str, id: &str, email: &str) -> Result<()> {
    if !EMAIL_RE.is_match(email) {
        return say("That doesn't look like an email");
    }
    sqlx::query("update outbound_replies set named_email = $3 where id::text = $1 and workspace_id::text = $2")
        .bind(id)
        .bind(ws)
        .bind(js::trim(email).to_lowercase())
        .execute(db)
        .await?;
    Ok(())
}
