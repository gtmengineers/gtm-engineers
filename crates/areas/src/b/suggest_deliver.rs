//! Delivery: keep reading, and speak only when it's worth it. After each
//! pass, every new card becomes at most one message from its agent, in a lane:
//! - **now**: urgent, sure and fades if it waits; a chat message plus a desktop notification (at most 2 a day, 2 hours
//!   apart);
//! - **next**: worth doing, not urgent; a chat message at the next break;
//! - **digest**: everything else and anything over the cap (3 messages a day outside digests), rolled into the
//!   morning brief or a "since this morning" digest (about 13:00 and 17:00, only when something new waits).
//!
//! Silence rules: quiet hours (19:00–08:00 unless picked) and weekends hold messages for the brief (urgent ones break
//! through only if the person allows it); a pause holds everything until tomorrow; a dismissal in the last 30 minutes
//! holds the pass; new data that landed under 10 minutes ago waits for the rest to land. The same thing in the same
//! direction is said once a week unless it doubles ("It got worse"); what was said is kept 30 days ("Last time I
//! mentioned this was …"). After the app was closed for over 2 hours the first pass rolls everything into one "While
//! you were away" message, never a burst. A pass with nothing to say leaves one line in the activity list.
//!
//! The words: the template sentence, or, when the person's own AI is connected, its wording of up to 10 messages in
//! one ask, checked number by number against the evidence (a mismatch keeps the template). The AI never changes,
//! sends or spends anything: the button is still the card's, and paid ones still ask for a yes.
use super::suggest::{Card, W, agent_name, day_of, day_start, en, mdm};
use super::suggest_rules::{self as rules, Lane, Rng};
use super::{Error, R, hash_of, iso, now_iso, page, same_or};
use crate::competitors::net::BoxFut;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use gtm_core::i18n::{self, join, msg, msgn};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// "Now" notifications a day, and the gap between them. These caps are for what nobody asked for: a kind a person asked
/// to be told about as it happens (`asked` on its watcher) comes each time and uses none of them up.
pub const NOW_A_DAY: i64 = 2;
pub const NOW_GAP_HOURS: i64 = 2;
/// Messages a day outside digests.
pub const SHOWN_A_DAY: i64 = 3;
/// The same thing in the same direction is said once in this many days, unless it doubles.
pub const COOL_DAYS: i64 = 7;
/// What was said is remembered this long.
pub const MEMORY_DAYS: i64 = 30;
/// A pass after a gap this long rolls up into "while you were away".
pub const AWAY_HOURS: i64 = 2;
/// New data waits this long so every source's sync can land.
pub const SETTLE_MIN: i64 = 10;
/// Quiet hours when none were picked.
pub const QUIET_DEFAULT: (i16, i16) = (19, 8);
/// The "since this morning" digests (local hours).
pub const DIGESTS: [u32; 2] = [13, 17];
/// The AI words at most this many messages in one ask.
pub const AI_BATCH: usize = 10;

// ---- prefs -------------------------------------------------------------------------------------------------------

/// Everything the pass reads from `suggestion_prefs`.
#[derive(Debug, Clone, Default)]
pub struct Prefs {
    pub muted: Vec<String>,
    /// As stored (the brief uses these).
    pub quiet_from: Option<i16>,
    pub quiet_to: Option<i16>,
    pub quiet_default: bool,
    pub weekends_off: bool,
    pub urgent_breaks: bool,
    pub paused_until: Option<DateTime<Utc>>,
    pub known: Value,
    pub writer: String,
    pub watchers: Value,
    pub checked_at: Option<DateTime<Utc>>,
    pub ai_wait_until: Option<DateTime<Utc>>,
    pub ai_wait_min: i32,
    pub swept_on: Option<NaiveDate>,
    pub weekly_on: Option<NaiveDate>,
    pub version: i64,
}
impl Prefs {
    /// Quiet hours in force (the person's, else 19:00–08:00 unless they turned them off).
    pub fn quiet(&self) -> Option<(i16, i16)> {
        match (self.quiet_from, self.quiet_to) {
            (Some(f), Some(t)) => Some((f, t)),
            _ if self.quiet_default => Some(QUIET_DEFAULT),
            _ => None,
        }
    }
    /// Kinds that make no card: muted, or a watcher switched off.
    pub fn off_kinds(&self) -> Vec<String> {
        let mut out = self.muted.clone();
        if let Some(o) = self.watchers.as_object() {
            for (k, v) in o {
                if v["on"] == false || v["lane"] == "off" {
                    out.push(k.clone());
                }
            }
        }
        out
    }
}

pub async fn prefs<'e>(db: impl sqlx::PgExecutor<'e>, co: &str) -> R<Prefs> {
    let r = sqlx::query(
        "select muted, quiet_from, quiet_to, quiet_default, weekends_off, urgent_breaks, paused_until, known_changes, writer, watchers,
                checked_at, ai_wait_until, ai_wait_min, swept_on, weekly_on, extract(epoch from updated_at)::bigint as v
           from suggestion_prefs where company_id = $1::uuid",
    )
    .bind(co)
    .fetch_optional(db)
    .await?;
    Ok(match r {
        Some(r) => Prefs {
            muted: r.get("muted"),
            quiet_from: r.get("quiet_from"),
            quiet_to: r.get("quiet_to"),
            quiet_default: r.get("quiet_default"),
            weekends_off: r.get("weekends_off"),
            urgent_breaks: r.get("urgent_breaks"),
            paused_until: r.get("paused_until"),
            known: r.get("known_changes"),
            writer: r.get("writer"),
            watchers: r.get("watchers"),
            checked_at: r.get("checked_at"),
            ai_wait_until: r.get("ai_wait_until"),
            ai_wait_min: r.get("ai_wait_min"),
            swept_on: r.get("swept_on"),
            weekly_on: r.get("weekly_on"),
            version: r.get("v"),
        },
        None => Prefs {
            quiet_default: true,
            weekends_off: true,
            known: json!([]),
            writer: "auto".into(),
            watchers: json!({}),
            ..Default::default()
        },
    })
}

/// Local minutes since midnight.
fn local_min(tz: &str, t: DateTime<Utc>) -> i64 {
    let ms = t.timestamp_millis();
    (ms / 60_000 + super::schedules::offset_min(tz, ms)).rem_euclid(1440)
}
/// Saturday or Sunday in the company's time zone.
pub fn weekend(tz: &str, t: DateTime<Utc>) -> bool {
    let (_, _, _, wd) = super::schedules::local(tz, t.timestamp_millis());
    wd == 0 || wd == 6
}
/// Quiet now: quiet hours, a weekend (when off), or paused.
pub fn quiet_now(p: &Prefs, tz: &str, now: DateTime<Utc>) -> bool {
    let q = p
        .quiet()
        .is_some_and(|(f, t)| super::coworker::is_quiet(tz, now, Some(f), Some(t)));
    q || (p.weekends_off && weekend(tz, now)) || p.paused_until.is_some_and(|u| u > now)
}
/// When tomorrow's brief comes (its time, else 08:00), in UTC.
pub async fn tomorrow_brief(
    db: &PgPool,
    co: &str,
    tz: &str,
    now: DateTime<Utc>,
) -> R<DateTime<Utc>> {
    let at = super::coworker::brief_at(db, co).await?;
    let mins = at
        .split_once(':')
        .and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?))
        .unwrap_or(8 * 60);
    Ok(day_start(tz, day_start(tz, now) + Duration::hours(36)) + Duration::minutes(mins))
}

// ---- the AI --------------------------------------------------------------------------------------------------------

/// The person's own AI: (system, prompt) → its answer.
pub type AiFn =
    Arc<dyn Fn(String, String) -> BoxFut<'static, Result<String, String>> + Send + Sync>;
/// The AI that words messages, and the plan it runs on ("Claude", "ChatGPT").
#[derive(Clone)]
pub struct Writer {
    pub ai: AiFn,
    pub by: Option<String>,
}
/// How a pass gets its AI.
#[derive(Clone, Default)]
pub enum Ai {
    /// The company's own AI when one is connected.
    #[default]
    Live,
    /// Templates only.
    Off,
    Use(Writer),
}

/// Which plan the words come from: the person's pick, else the key's provider, else the Mac app's engine.
pub async fn words_by(db: &PgPool, co: &str, writer: &str) -> Option<String> {
    match writer {
        "claude" => return Some("Claude".into()),
        "codex" => return Some("ChatGPT".into()),
        _ => {}
    }
    if let Ok(Some(k)) = super::ai::key_for(db, "", co).await {
        return match k.provider.as_str() {
            "anthropic" => Some("Claude".into()),
            "openai" => Some("ChatGPT".into()),
            _ => None,
        };
    }
    match std::env::var("GTM_DESKTOP_AI_ENGINE")
        .unwrap_or_default()
        .as_str()
    {
        "claude" => Some("Claude".into()),
        "codex" => Some("ChatGPT".into()),
        _ => None,
    }
}

/// The company's AI for wording messages (its quick tier), or None when none is connected.
pub async fn live_writer(db: &PgPool, co: &str, writer: &str) -> Option<Writer> {
    if !super::site_first::ai_ready(db, co, None).await {
        return None;
    }
    let (d, c) = (db.clone(), co.to_owned());
    let ai: AiFn = Arc::new(move |system: String, prompt: String| {
        let (d, c) = (d.clone(), c.clone());
        Box::pin(async move {
            let a = super::ai::ask(
                &d,
                &c,
                None,
                super::ai::Ask {
                    system: Some(&system),
                    prompt: &prompt,
                    max_tokens: Some(2000),
                    effort: Some("medium"),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| match e {
                Error::Bad(m) => m,
                other => other.to_string(),
            })?;
            if a.recorded {
                return Err(super::ai::NO_AI.to_owned());
            }
            Ok(a.text)
        })
    });
    Some(Writer {
        ai,
        by: words_by(db, co, writer).await,
    })
}

/// One message's evidence for the AI: numbered facts, each a sentence from the card.
#[derive(Debug, Clone)]
pub struct Pack {
    pub id: String,
    pub agent: String,
    pub kind: String,
    pub facts: Vec<String>,
    pub fingerprint: String,
}
/// The AI's checked words for one message.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub headline: String,
    pub why: String,
    pub next: String,
}

const SYSTEM: &str = "You write short messages from a marketing team's AI coworkers to the person they work for. \
Rules: use only the facts given; every number you write must appear in the facts; no exclamation marks; dry, short, \
specific; one sentence for the headline, one for why, one short next step. Never promise to send, spend, publish or \
change anything: the person decides. If none of the messages is worth the person's time, answer exactly: nothing worth saying. \
Otherwise answer only JSON: {\"items\":[{\"id\":\"…\",\"headline\":\"…\",\"why\":\"…\",\"next\":\"…\",\"facts_used\":[\"f1\"]}]}";

fn prompt_of(company: &str, packs: &[&Pack]) -> String {
    let items: Vec<Value> = packs
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "agent": agent_name(&p.agent), "kind": p.kind,
                "facts": p.facts.iter().enumerate().map(|(i, f)| json!({ "id": format!("f{}", i + 1), "text": f })).collect::<Vec<_>>(),
            })
        })
        .collect();
    format!(
        "Company: {company}.\nWord each message below for the person. Messages:\n{}",
        serde_json::to_string_pretty(&items).unwrap_or_default()
    )
}

/// What the AI answered: words per message id, or "nothing worth saying".
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Nothing,
    Items(HashMap<String, Words>),
}

/// Reads and checks the AI's answer: each item's numbers must all be in its facts (the ones it says it used, else
/// all of the message's); an item that fails keeps the template.
pub fn check(answer: &str, packs: &[&Pack]) -> Said {
    let t = answer.trim();
    let (a, b) = (t.find('{'), t.rfind('}'));
    let parsed: Option<Value> = match (a, b) {
        (Some(a), Some(b)) if b > a => serde_json::from_str(&t[a..=b]).ok(),
        _ => None,
    };
    let Some(v) = parsed else {
        return if t.to_lowercase().contains("nothing worth saying") {
            Said::Nothing
        } else {
            Said::Items(HashMap::new())
        };
    };
    let mut out = HashMap::new();
    for it in v["items"].as_array().into_iter().flatten() {
        let id = it["id"].as_str().unwrap_or("");
        let Some(p) = packs.iter().find(|p| p.id == id) else {
            continue;
        };
        let clean = |k: &str| -> String {
            it[k]
                .as_str()
                .unwrap_or("")
                .replace('!', ".")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let (headline, why, next) = (clean("headline"), clean("why"), clean("next"));
        if headline.is_empty() || headline.chars().count() > 240 {
            continue;
        }
        let used: Vec<String> = it["facts_used"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str())
            .filter_map(|f| f.strip_prefix('f')?.parse::<usize>().ok())
            .filter_map(|i| p.facts.get(i.wrapping_sub(1)).cloned())
            .collect();
        let facts = if used.is_empty() {
            p.facts.clone()
        } else {
            used
        };
        let text = format!("{headline} {why} {next}");
        if !rules::unchecked(&text, &facts).is_empty() {
            continue;
        }
        out.insert(
            id.to_owned(),
            Words {
                headline,
                why,
                next,
            },
        );
    }
    Said::Items(out)
}

/// A plan limit or a busy service: wait before asking again.
fn plan_limit(e: &str) -> bool {
    let e = e.to_lowercase();
    ["limit", "429", "quota", "busy", "usage", "credit", "rate"]
        .iter()
        .any(|k| e.contains(k))
}

/// Word the messages with the person's AI: cached words first (same evidence, same words), then one ask for the rest.
/// Returns words per pack id, the plan's name, and whether the AI said nothing was worth saying.
pub async fn word(
    db: &PgPool,
    co: &str,
    now: DateTime<Utc>,
    p: &Prefs,
    packs: &[Pack],
    w: Option<&Writer>,
) -> R<(HashMap<String, (Words, Option<String>)>, bool)> {
    let mut out = HashMap::new();
    if packs.is_empty() {
        return Ok((out, false));
    }
    let fps: Vec<String> = packs.iter().map(|p| p.fingerprint.clone()).collect();
    let cached: Vec<(String, Value, Option<String>)> = sqlx::query_as(
        "select fingerprint, words, words_by from suggest_words where company_id = $1::uuid and fingerprint = any($2)",
    )
    .bind(co)
    .bind(&fps)
    .fetch_all(db)
    .await?;
    for (fp, v, by) in cached {
        for pk in packs.iter().filter(|x| x.fingerprint == fp) {
            out.insert(
                pk.id.clone(),
                (
                    Words {
                        headline: v["headline"].as_str().unwrap_or("").into(),
                        why: v["why"].as_str().unwrap_or("").into(),
                        next: v["next"].as_str().unwrap_or("").into(),
                    },
                    by.clone(),
                ),
            );
        }
    }
    let Some(w) = w else {
        return Ok((out, false));
    };
    if p.ai_wait_until.is_some_and(|u| u > now) {
        return Ok((out, false));
    }
    let ask: Vec<&Pack> = packs
        .iter()
        .filter(|x| !out.contains_key(&x.id))
        .take(AI_BATCH)
        .collect();
    if ask.is_empty() {
        return Ok((out, false));
    }
    let company = super::profile::load_a(db, co).await.name();
    match (w.ai)(SYSTEM.to_owned(), prompt_of(&company, &ask)).await {
        Ok(text) => {
            if p.ai_wait_min > 0 {
                sqlx::query("update suggestion_prefs set ai_wait_min = 0, ai_wait_until = null where company_id = $1::uuid")
                    .bind(co)
                    .execute(db)
                    .await?;
            }
            match check(&text, &ask) {
                Said::Nothing => return Ok((out, true)),
                Said::Items(m) => {
                    for (id, words) in m {
                        if let Some(pk) = ask.iter().find(|x| x.id == id) {
                            sqlx::query(
                                "insert into suggest_words (company_id, fingerprint, words, words_by, at) values ($1::uuid, $2, $3, $4, $5)
                                 on conflict (company_id, fingerprint) do update set words = excluded.words, words_by = excluded.words_by, at = excluded.at",
                            )
                            .bind(co)
                            .bind(&pk.fingerprint)
                            .bind(json!({ "headline": words.headline, "why": words.why, "next": words.next }))
                            .bind(&w.by)
                            .bind(now)
                            .execute(db)
                            .await?;
                            out.insert(id, (words, w.by.clone()));
                        }
                    }
                }
            }
        }
        Err(e) if plan_limit(&e) => {
            // 5 minutes, doubling to a day.
            let min = (p.ai_wait_min * 2).clamp(5, 1440);
            sqlx::query(
                "insert into suggestion_prefs (company_id, ai_wait_min, ai_wait_until) values ($1::uuid, $2, $3)
                 on conflict (company_id) do update set ai_wait_min = excluded.ai_wait_min, ai_wait_until = excluded.ai_wait_until",
            )
                .bind(co)
                .bind(min)
                .bind(now + Duration::minutes(min as i64))
                .execute(db)
                .await?;
        }
        Err(_) => {}
    }
    Ok((out, false))
}

// ---- the pass --------------------------------------------------------------------------------------------------

/// The direction and size of a card's change (from the watcher), for the cool-down.
pub type Sizes = HashMap<(String, String), (&'static str, f64)>;

/// What delivery did in one pass.
#[derive(Debug, Default, Clone)]
pub struct Delivered {
    pub shown: usize,
    pub held: usize,
    pub notified: usize,
    pub away: bool,
    pub digest: bool,
    /// Why the whole pass held back (settling, a recent dismissal), if it did.
    pub waited: Option<&'static str>,
}

struct Cand {
    id: String,
    agent: String,
    kind: String,
    subject: String,
    texts: Value,
    action: Value,
    paid: Option<Value>,
    urgent: bool,
    evidence: Value,
    lane: Lane,
    held: bool,
    held_back: bool,
    /// A person asked to be told about this kind as it happens.
    asked: bool,
    worse: bool,
    since: Option<DateTime<Utc>>,
    dir: &'static str,
    size: f64,
    score: f64,
}

/// The button a message carries: the card's own action through the suggestion buttons (a paid one asks for a yes).
fn button(id: &str, action: &Value, paid: &Option<Value>) -> Value {
    match paid {
        Some(p) => json!({
            "label": msg("{label} · {price}", &[("label", action["label"].clone()), ("price", super::suggest::money(p["cents"].as_i64().unwrap_or(0)).into())]),
            "action": "chief.suggestionSpend", "args": { "id": id, "cents": p["cents"] },
        }),
        None => {
            json!({ "label": action["label"], "action": "chief.suggestionDone", "args": { "id": id } })
        }
    }
}

/// The evidence the AI may use: the card's sentences in English.
fn pack_of(c: &Cand) -> Pack {
    let mut facts: Vec<String> = vec![];
    let mut add = |s: String| {
        for line in s.split('\n') {
            let l = line.trim().to_owned();
            if !l.is_empty() && !facts.contains(&l) {
                facts.push(l);
            }
        }
    };
    add(en(&c.texts["title"]));
    add(en(&c.texts["why"]));
    for e in c.evidence.as_array().into_iter().flatten() {
        add(en(&e["text"]));
    }
    let fp = hash_of(&json!([c.kind, c.subject, facts])).to_string();
    Pack {
        id: c.id.clone(),
        agent: c.agent.clone(),
        kind: c.kind.clone(),
        facts,
        fingerprint: fp,
    }
}

/// Activity: one line. A pass with nothing to say updates the last such line when it is under an hour old.
pub async fn activity(
    db: &PgPool,
    co: &str,
    now: DateTime<Utc>,
    text: &Value,
    nothing: bool,
) -> R<()> {
    if nothing {
        let r = sqlx::query(
            "update suggest_activity set at = $2, texts = $3 where id = (select id from suggest_activity where company_id = $1::uuid order by at desc limit 1)
               and nothing and at > $2 - interval '1 hour'",
        )
        .bind(co)
        .bind(now)
        .bind(text)
        .execute(db)
        .await?;
        if r.rows_affected() > 0 {
            return Ok(());
        }
    }
    sqlx::query("insert into suggest_activity (company_id, at, texts, nothing) values ($1::uuid, $2, $3, $4)")
        .bind(co)
        .bind(now)
        .bind(text)
        .bind(nothing)
        .execute(db)
        .await?;
    // Two weeks is enough to look back on.
    sqlx::query(
        "delete from suggest_activity where company_id = $1::uuid and at < $2 - interval '14 days'",
    )
    .bind(co)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// A message from Chief (a roll-up or a notice), written straight to the inbox.
#[allow(clippy::too_many_arguments)]
pub async fn notice(
    db: &PgPool,
    co: &str,
    now: DateTime<Utc>,
    kind: &str,
    subject: &str,
    lane: Lane,
    text: Value,
    why: Value,
    button: Option<Value>,
    ids: &[String],
    held: bool,
) -> R<String> {
    Ok(sqlx::query_scalar(
        "insert into suggest_inbox (company_id, agent, kind, subject_key, lane, at, texts, button, ids, held)
         values ($1::uuid, 'chief', $2, $3, $4, $5, $6, $7, $8::uuid[], $9) returning id::text",
    )
    .bind(co)
    .bind(kind)
    .bind(subject)
    .bind(lane.as_str())
    .bind(now)
    .bind(json!({ "text": text, "why": why }))
    .bind(button)
    .bind(ids)
    .bind(held)
    .fetch_one(db)
    .await?)
}

/// "6 sources" (the watchers that ran).
fn checked_line(tz: &str, now: DateTime<Utc>, sources: usize, said: usize) -> Value {
    let m = local_min(tz, now);
    let at = format!("{}:{:02}", m / 60, m % 60);
    if said == 0 {
        msgn(
            sources as i64,
            "Checked {count} source at {time}. Nothing unusual.",
            "Checked {count} sources at {time}. Nothing unusual.",
            &[("time", at.into())],
        )
    } else {
        msgn(
            said as i64,
            "Checked at {time}. {count} thing worth a word.",
            "Checked at {time}. {count} things worth a word.",
            &[("time", at.into())],
        )
    }
}

/// Who the account in a Chief story is.
async fn account_name(db: &PgPool, co: &str, domain: &str) -> R<String> {
    let n: Option<String> = sqlx::query_scalar(
        "select coalesce((select nullif(name, '') from abm_accounts where company_id::text = $1 and domain = $2 limit 1),
                         (select attrs->>'name' from entities where workspace_id::text = $1 and kind = 'company' and key = $2 limit 1))",
    )
    .bind(co)
    .bind(domain)
    .fetch_one(db)
    .await?;
    Ok(n.unwrap_or_else(|| domain.to_owned()))
}
/// A Chief card's story: the account and the sources its folded cards came from.
async fn story(db: &PgPool, co: &str, id: &str, subject: &str) -> R<Option<Value>> {
    let Some(domain) = subject.strip_prefix("account:") else {
        return Ok(None);
    };
    let kinds: Vec<(String, String)> = sqlx::query_as(
        "select kind, agent from suggestions where company_id = $1::uuid and folded_into = $2::uuid order by created_at",
    )
    .bind(co)
    .bind(id)
    .fetch_all(db)
    .await?;
    let mut sources: Vec<String> = vec![];
    for (k, a) in kinds {
        let s = rules::meta(&k)
            .and_then(|m| m.story)
            .map(str::to_owned)
            .unwrap_or_else(|| agent_name(&a).to_owned());
        if !sources.contains(&s) {
            sources.push(s);
        }
    }
    if sources.len() < 2 {
        return Ok(None);
    }
    Ok(Some(
        json!({ "account": account_name(db, co, domain).await?, "sources": sources }),
    ))
}

/// Deliver this pass: pick what to say from the new cards, by the rules above. `prev` is when the last pass ran,
/// `sources` how many watchers looked, `brief` whether this pass made the morning brief.
#[allow(clippy::too_many_arguments)]
pub async fn deliver(
    w: &W<'_>,
    p: &Prefs,
    prev: Option<DateTime<Utc>>,
    sizes: &Sizes,
    sources: usize,
    brief: bool,
    writer: Option<&Writer>,
) -> R<Delivered> {
    let (db, co, now) = (w.db, w.co, w.now);
    let mut d = Delivered::default();
    // New data that landed under 10 minutes ago: wait so the other sources land with it.
    let landed: Option<DateTime<Utc>> = sqlx::query_scalar(
        "select max(finished_at) from wh.sync_runs where company_id::text = $1 and status = 'done' and rows_in > 0 and finished_at <= $2",
    )
    .bind(co)
    .bind(now)
    .fetch_one(db)
    .await?;
    if landed.is_some_and(|t| now - t < Duration::minutes(SETTLE_MIN)) {
        d.waited = Some("settling");
        return Ok(d);
    }
    // A dismissal in the last 30 minutes: hold this pass.
    let dismissed: bool = sqlx::query_scalar(
        "select exists (select 1 from suggest_log where company_id = $1::uuid and outcome = 'dismissed' and outcome_at > $2 - interval '30 minutes' and outcome_at <= $2)",
    )
    .bind(co)
    .bind(now)
    .fetch_one(db)
    .await?;
    if dismissed {
        d.waited = Some("dismissed");
        return Ok(d);
    }
    let rows = sqlx::query(
        "select s.id::text as id, s.agent, s.kind, s.subject_key, s.texts, s.title, s.why, s.source, s.action, s.paid, s.urgent, s.evidence
           from suggestions s
          where s.company_id = $1::uuid and s.status = 'open'
            and not exists (select 1 from suggest_inbox i where i.company_id = s.company_id and i.suggestion_id = s.id)
            and not exists (select 1 from suggest_log l where l.company_id = s.company_id and l.suggestion_id = s.id and l.why is not null)
          order by s.urgent desc, s.created_at, s.id limit 100",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let scores: HashMap<String, (f64, f64, bool)> = sqlx::query_as::<_, (String, f64, f64, bool)>(
        "select kind, acted, dismissed, (demoted_at is not null and (undone_at is null or undone_at < demoted_at)) from suggest_scores where company_id = $1::uuid",
    )
    .bind(co)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|(k, a, b, dm)| (k, (a, b, dm)))
    .collect();
    let mut rng = Rng::new(u64::from(hash_of(&json!([co, now.timestamp() / 60]))));
    let quiet = quiet_now(p, &w.tz, now);
    let paused = p.paused_until.is_some_and(|u| u > now);
    let mut cands: Vec<Cand> = vec![];
    for r in &rows {
        let id: String = r.get("id");
        let kind: String = r.get("kind");
        let subject: String = r.get("subject_key");
        let urgent: bool = r.get("urgent");
        let skip = |why: &'static str| (why, id.clone(), kind.clone(), subject.clone());
        let setting = &p.watchers[&kind];
        let mut out: Option<(&str, String, String, String)> = None;
        if setting["on"] == false || setting["lane"] == "off" {
            out = Some(skip("off"));
        }
        let muted: bool = sqlx::query_scalar(
            "select exists (select 1 from suggest_mutes where company_id = $1::uuid and kind = $2 and subject_key = $3 and until > $4)",
        )
        .bind(co)
        .bind(&kind)
        .bind(&subject)
        .bind(now)
        .fetch_one(db)
        .await?;
        if out.is_none() && muted {
            out = Some(skip("muted"));
        }
        let (dir, size) = sizes
            .get(&(kind.clone(), subject.clone()))
            .copied()
            .unwrap_or(("", 0.0));
        let last: Option<(DateTime<Utc>, String, f64)> = sqlx::query_as(
            "select said_at, direction, size from suggest_said where company_id = $1::uuid and kind = $2 and subject_key = $3
               and said_at > $4 - make_interval(days => $5::int) order by said_at desc limit 1",
        )
        .bind(co)
        .bind(&kind)
        .bind(&subject)
        .bind(now)
        .bind(MEMORY_DAYS as i32)
        .fetch_optional(db)
        .await?;
        let (mut worse, mut since) = (false, None);
        if let Some((at, ldir, lsize)) = &last {
            if now - *at < Duration::days(COOL_DAYS) && ldir == dir {
                if size > 0.0 && *lsize > 0.0 && size >= 2.0 * lsize {
                    worse = true;
                } else if out.is_none() {
                    out = Some(skip("cooldown"));
                }
            } else {
                since = Some(*at);
            }
        }
        if let Some((why, id, kind, subject)) = out {
            sqlx::query(
                "insert into suggest_log (company_id, at, kind, subject_key, suggestion_id, shown, why) values ($1::uuid, $2, $3, $4, $5::uuid, false, $6)",
            )
            .bind(co)
            .bind(now)
            .bind(&kind)
            .bind(&subject)
            .bind(&id)
            .bind(why)
            .execute(db)
            .await?;
            continue;
        }
        let (acted, dism, demoted) = scores.get(&kind).copied().unwrap_or((0.0, 0.0, false));
        let mut lane = rules::lane_for(&kind, urgent);
        if setting["lane"] == "digest" || demoted {
            lane = Lane::Digest;
        }
        let held =
            lane == Lane::Digest || paused || (quiet && !(lane == Lane::Now && p.urgent_breaks));
        let asked = setting["asked"] == true && lane != Lane::Digest;
        if asked {
            lane = Lane::Now;
        }
        cands.push(Cand {
            agent: r.get("agent"),
            texts: r
                .get::<Option<Value>, _>("texts")
                .unwrap_or_else(|| json!({ "title": r.get::<String, _>("title"), "why": r.get::<String, _>("why"), "source": r.get::<String, _>("source") })),
            action: r.get("action"),
            paid: r.get("paid"),
            evidence: r.get("evidence"),
            id,
            kind,
            subject,
            urgent,
            lane,
            held,
            held_back: false,
            asked,
            worse,
            since,
            dir,
            size,
            score: rng.beta(acted + 1.0, dism + 1.0),
        });
    }
    // Most important first: lane, urgency, then (among equals) a Thompson draw of how often this kind gets acted on.
    cands.sort_by(|a, b| {
        a.lane.cmp(&b.lane).then(b.urgent.cmp(&a.urgent)).then(
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    // Caps: 3 messages a day outside digests; "now" notifications 2 a day, 2 hours apart. Not for what a person asked for.
    let asked_kinds: Vec<&str> = p
        .watchers
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, s)| s["asked"] == true)
        .map(|(k, _)| k.as_str())
        .collect();
    let today = day_start(&w.tz, now);
    let (shown_today, notified_today, last_notified): (i64, i64, Option<DateTime<Utc>>) =
        sqlx::query_as(
            "select count(*) filter (where not held and suggestion_id is not null),
                count(*) filter (where notify),
                max(at) filter (where notify)
           from suggest_inbox where company_id = $1::uuid and at >= $2 and kind <> all($3)",
        )
        .bind(co)
        .bind(today)
        .bind(&asked_kinds)
        .fetch_one(db)
        .await?;
    let mut room = (SHOWN_A_DAY - shown_today).max(0);
    let mut now_room = (NOW_A_DAY - notified_today).max(0);
    let mut last_now = last_notified;
    let away = prev.is_some_and(|t| now - t > Duration::hours(AWAY_HOURS));
    let mut notify_ids: HashSet<String> = HashSet::new();
    for c in cands.iter_mut().filter(|c| !c.held) {
        if c.asked {
            if away {
                c.lane = Lane::Next;
            } else {
                notify_ids.insert(c.id.clone());
            }
            continue;
        }
        if room == 0 {
            c.held = true;
            c.held_back = true;
            continue;
        }
        room -= 1;
        if c.lane == Lane::Now {
            let gap_ok = last_now.is_none_or(|t| now - t >= Duration::hours(NOW_GAP_HOURS));
            if now_room > 0 && gap_ok && !away {
                now_room -= 1;
                last_now = Some(now);
                notify_ids.insert(c.id.clone());
            } else {
                c.lane = Lane::Next;
            }
        }
    }
    // The words for what is shown now (the person's AI, checked; else the template).
    let shown: Vec<&Cand> = cands.iter().filter(|c| !c.held).collect();
    let packs: Vec<Pack> = shown.iter().map(|c| pack_of(c)).collect();
    let (words, silent) = word(db, co, now, p, &packs, writer).await?;
    let mut inbox_ids: Vec<(String, String)> = vec![];
    for c in &cands {
        // The AI found nothing worth saying: "next" items wait (now items are always said).
        if silent && !c.held && c.lane != Lane::Now {
            sqlx::query(
                "insert into suggest_log (company_id, at, kind, subject_key, suggestion_id, lane, shown, why) values ($1::uuid, $2, $3, $4, $5::uuid, $6, false, 'ai_silent')",
            )
            .bind(co)
            .bind(now)
            .bind(&c.kind)
            .bind(&c.subject)
            .bind(&c.id)
            .bind(c.lane.as_str())
            .execute(db)
            .await?;
            continue;
        }
        let mut text = c.texts["title"].clone();
        let mut why = c.texts["why"].clone();
        if c.worse {
            text = msg("It got worse: {text}", &[("text", text)]);
        }
        if let Some(t) = c.since {
            why = join(
                vec![
                    why,
                    msg(
                        "Last time I mentioned this was {date}.",
                        &[("date", mdm(&w.tz, t))],
                    ),
                ],
                " ",
            );
        }
        let (wd, by) = match words.get(&c.id) {
            Some((wd, by)) if !c.held && !c.worse && c.since.is_none() => (
                Some(json!({ "headline": wd.headline, "why": wd.why, "next": wd.next })),
                by.clone(),
            ),
            _ => (None, None),
        };
        let story = if c.kind == "chief.together" {
            story(db, co, &c.id, &c.subject).await?
        } else {
            None
        };
        let lane = if c.held { Lane::Digest } else { c.lane };
        let notify = notify_ids.contains(&c.id);
        let iid: String = sqlx::query_scalar(
            "insert into suggest_inbox (company_id, suggestion_id, agent, kind, subject_key, lane, at, texts, words, words_by, button, story, notify, held)
             values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) returning id::text",
        )
        .bind(co)
        .bind(&c.id)
        .bind(&c.agent)
        .bind(&c.kind)
        .bind(&c.subject)
        .bind(lane.as_str())
        .bind(now)
        .bind(json!({ "text": text, "why": why }))
        .bind(wd)
        .bind(by)
        .bind(button(&c.id, &c.action, &c.paid))
        .bind(story)
        .bind(notify)
        .bind(c.held)
        .fetch_one(db)
        .await?;
        sqlx::query(
            "insert into suggest_said (company_id, kind, subject_key, said_at, direction, size, fingerprint) values ($1::uuid, $2, $3, $4, $5, $6, $7)
             on conflict do nothing",
        )
        .bind(co)
        .bind(&c.kind)
        .bind(&c.subject)
        .bind(now)
        .bind(c.dir)
        .bind(c.size)
        .bind(pack_of(c).fingerprint)
        .execute(db)
        .await?;
        sqlx::query(
            "insert into suggest_log (company_id, at, kind, subject_key, suggestion_id, inbox_id, lane, shown, held_back) values ($1::uuid, $2, $3, $4, $5::uuid, $6::uuid, $7, $8, $9)",
        )
        .bind(co)
        .bind(now)
        .bind(&c.kind)
        .bind(&c.subject)
        .bind(&c.id)
        .bind(&iid)
        .bind(lane.as_str())
        .bind(!c.held)
        .bind(c.held_back)
        .execute(db)
        .await?;
        if c.held {
            d.held += 1;
        } else {
            d.shown += 1;
            d.notified += usize::from(notify);
            inbox_ids.push((iid, en(&c.texts["title"])));
        }
    }
    // After a gap: one "while you were away" message instead of a burst.
    if away && !inbox_ids.is_empty() {
        let since = prev.unwrap_or(now);
        let first = cands
            .iter()
            .find(|c| !c.held)
            .map(|c| c.texts["title"].clone())
            .unwrap_or(Value::Null);
        let text = msgn(
            inbox_ids.len() as i64,
            "While you were away: {count} thing since {date}. {first}",
            "While you were away: {count} things since {date}. First: {first}",
            &[("date", mdm(&w.tz, since)), ("first", first)],
        );
        let ids: Vec<String> = inbox_ids.iter().map(|x| x.0.clone()).collect();
        let id = notice(
            db,
            co,
            now,
            "chief.away",
            "away",
            Lane::Next,
            text,
            Value::from(""),
            None,
            &ids,
            false,
        )
        .await?;
        sqlx::query("update suggest_inbox set away_since = $2 where id = $1::uuid")
            .bind(&id)
            .bind(since)
            .execute(db)
            .await?;
        d.away = true;
    }
    // Digests: the morning brief, then about 13:00 and 17:00, each only when something new waits.
    let lm = local_min(&w.tz, now);
    let slot = DIGESTS
        .iter()
        .rev()
        .find(|h| lm >= **h as i64 * 60)
        .copied();
    if brief || (slot.is_some() && !quiet) {
        let held: Vec<(String, Value)> = sqlx::query_as(
            "select id::text, texts->'text' from suggest_inbox where company_id = $1::uuid and held and rolled_into is null and at <= $2 order by at limit 50",
        )
        .bind(co)
        .bind(now)
        .fetch_all(db)
        .await?;
        let key = if brief {
            format!("brief:{}", day_of(&w.tz, now))
        } else {
            format!("digest:{}:{}", day_of(&w.tz, now), slot.unwrap_or(0))
        };
        let made: bool = sqlx::query_scalar("select exists (select 1 from suggest_inbox where company_id = $1::uuid and subject_key = $2)")
            .bind(co)
            .bind(&key)
            .fetch_one(db)
            .await?;
        if !held.is_empty() && !made {
            let ids: Vec<String> = held.iter().map(|h| h.0.clone()).collect();
            let list = join(held.iter().take(3).map(|h| h.1.clone()).collect(), " · ");
            let text = if brief {
                msgn(
                    ids.len() as i64,
                    "{count} thing waited for this morning's brief.",
                    "{count} things waited for this morning's brief.",
                    &[],
                )
            } else {
                msgn(
                    ids.len() as i64,
                    "Since this morning: {count} thing.",
                    "Since this morning: {count} things.",
                    &[],
                )
            };
            let more = if ids.len() > 3 {
                msgn(
                    ids.len() as i64 - 3,
                    "and {count} more",
                    "and {count} more",
                    &[],
                )
            } else {
                Value::from("")
            };
            let id = notice(
                db,
                co,
                now,
                if brief { "chief.brief" } else { "chief.digest" },
                &key,
                Lane::Digest,
                text,
                join(vec![list, more], " · "),
                None,
                &ids,
                false,
            )
            .await?;
            sqlx::query("update suggest_inbox set rolled_into = $2::uuid where company_id = $1::uuid and id = any($3::uuid[])")
                .bind(co)
                .bind(&id)
                .bind(&ids)
                .execute(db)
                .await?;
            d.digest = true;
        }
    }
    let said = d.shown + d.held;
    activity(
        db,
        co,
        now,
        &checked_line(&w.tz, now, sources, said),
        said == 0,
    )
    .await?;
    Ok(d)
}

// ---- the view and "seen" ----------------------------------------------------------------------------------------

/// A message's words in `lang`: the AI's checked words (English) for English readers, else the template.
fn text_of(lang: &str, r: &sqlx::postgres::PgRow) -> (String, String, Option<String>) {
    let t: Value = r.get("texts");
    let words: Option<Value> = r.get("words");
    match words {
        Some(wd) if lang.is_empty() || lang == "en" => {
            let why = [
                wd["why"].as_str().unwrap_or(""),
                wd["next"].as_str().unwrap_or(""),
            ]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
            (
                wd["headline"].as_str().unwrap_or("").to_owned(),
                why,
                r.get("words_by"),
            )
        }
        _ => (
            i18n::render(lang, &t["text"]),
            i18n::render(lang, &t["why"]),
            None,
        ),
    }
}

/// `chief.inbox`: the agents' messages to speak in the chats (not yet shown, or shown in the last 2 days), oldest
/// first, and the "while you were away" roll-up if one waits.
pub async fn view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let lang = q.lang;
    let rows = sqlx::query(
        "select id::text as id, agent, kind, lane, at, texts, words, words_by, button, story, notify, notified_at, delivered_at
           from suggest_inbox where company_id = $1::uuid and not held and kind <> 'chief.away'
            and (delivered_at is null or at > now() - interval '2 days')
          order by at, id limit 60",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            let (text, why, by) = text_of(lang, r);
            let mut v = json!({
                "id": r.get::<String, _>("id"), "agent": r.get::<String, _>("agent"), "kind": r.get::<String, _>("kind"),
                "lane": r.get::<String, _>("lane"), "at": iso(r.get("at")), "text": text, "why": why, "wordsBy": by,
                "delivered": r.get::<Option<DateTime<Utc>>, _>("delivered_at").is_some(),
                "notify": r.get::<bool, _>("notify") && r.get::<Option<DateTime<Utc>>, _>("notified_at").is_none(),
            });
            if let Some(b) = r.get::<Option<Value>, _>("button") {
                v["button"] = json!({ "label": i18n::render(lang, &b["label"]), "action": b["action"], "args": b["args"] });
            }
            if let Some(s) = r.get::<Option<Value>, _>("story") {
                v["story"] = s;
            }
            v
        })
        .collect();
    let away = sqlx::query(
        "select texts, ids::text[] as ids, away_since from suggest_inbox where company_id = $1::uuid and kind = 'chief.away' and delivered_at is null
          order by at desc limit 1",
    )
    .bind(co)
    .fetch_optional(db)
    .await?
    .map(|r| {
        let t: Value = r.get("texts");
        json!({
            "since": r.get::<Option<DateTime<Utc>>, _>("away_since").map(iso),
            "text": i18n::render(lang, &t["text"]),
            "ids": r.get::<Vec<String>, _>("ids"),
        })
    });
    let summary = json!({ "rows": out, "away": away });
    let version = i64::from(hash_of(&summary));
    Ok(same_or(q.since, page(version, summary, out, &now_iso())))
}

fn uuids(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
        .map(str::to_owned)
        .collect()
}

/// `chief.inboxSeen`: these were shown in a chat; those were sent as a desktop notification. A "while you were away"
/// roll-up counts as shown once any message in it is.
pub async fn seen(db: &PgPool, co: &str, ids: &Value, notified: &Value) -> R<()> {
    let (ids, notified) = (uuids(ids), uuids(notified));
    sqlx::query(
        "update suggest_inbox set delivered_at = coalesce(delivered_at, now()) where company_id = $1::uuid and (id = any($2::uuid[]) or id = any($3::uuid[]))",
    )
    .bind(co)
    .bind(&ids)
    .bind(&notified)
    .execute(db)
    .await?;
    sqlx::query("update suggest_inbox set notified_at = coalesce(notified_at, now()) where company_id = $1::uuid and id = any($2::uuid[])")
        .bind(co)
        .bind(&notified)
        .execute(db)
        .await?;
    sqlx::query(
        "update suggest_inbox set delivered_at = now() where company_id = $1::uuid and kind = 'chief.away' and delivered_at is null and ids && $2::uuid[]",
    )
    .bind(co)
    .bind(&ids)
    .execute(db)
    .await?;
    Ok(())
}

/// The template card for a message (tests and previews read it).
pub fn line_of(c: &Card) -> String {
    en(&c.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pk() -> Pack {
        Pack {
            id: "a".into(),
            agent: "search".into(),
            kind: "search.pageClicks".into(),
            facts: vec![
                "Clicks to /pricing fell 38% this week (412 → 255), the second week down.".into(),
                "Search Console, the 7 settled days to Dec 21.".into(),
            ],
            fingerprint: "x".into(),
        }
    }

    #[test]
    fn the_check_keeps_only_numbers_from_the_facts() {
        let p = pk();
        let good = r#"{"items":[{"id":"a","headline":"/pricing lost 38% of its clicks (412 to 255)!","why":"Second week down.","next":"Refresh it.","facts_used":["f1"]}]}"#;
        match check(good, &[&p]) {
            Said::Items(m) => {
                let w = &m["a"];
                assert!(!w.headline.contains('!'), "no exclamation marks");
            }
            x => panic!("{x:?}"),
        }
        let wrong = r#"{"items":[{"id":"a","headline":"/pricing lost 45% of its clicks","why":"","next":"","facts_used":["f1"]}]}"#;
        assert_eq!(
            check(wrong, &[&p]),
            Said::Items(HashMap::new()),
            "45 is not in the facts"
        );
        // A number from a fact it didn't say it used fails too.
        let other = r#"{"items":[{"id":"a","headline":"Down since Dec 21, 38%","why":"","next":"","facts_used":["f1"]}]}"#;
        assert_eq!(check(other, &[&p]), Said::Items(HashMap::new()));
        assert_eq!(check("Nothing worth saying.", &[&p]), Said::Nothing);
        assert_eq!(check("garbled", &[&p]), Said::Items(HashMap::new()));
    }
}
