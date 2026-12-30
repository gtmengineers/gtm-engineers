//! Learning and controls for proactive suggestions. Every "no" changes something the person can see:
//! - **Not now** snoozes to tomorrow's brief; **Already done** closes it and checks the result in 14 days; **Not
//!   useful** mutes this kind for this thing for 30 days; **Wrong** mutes it and keeps the evidence for review. Each
//!   answer returns the line the person sees.
//! - Per kind, a score (acted against dismissed). Three dismissals in 14 days with nothing acted on moves the kind to
//!   the digest, said once with an undo.
//! - "What I watch": per watcher on/off, threshold in words, lane, and a 90-day preview (the watcher replayed over
//!   stored history). Plain words in chat ("tell me less about rankings") change the same settings.
//! - A watcher that keeps failing pauses (5 in a row, 1 for an expired sign-in) and says so once.
//! - A daily sweep of work left open, a Monday roll-up of slow trends, and the local measuring log.
use super::suggest::{self, W, day_of, en, mdm, tz_of};
use super::suggest_deliver::{self as deliver, AiFn, Prefs};
use super::suggest_more as more;
use super::suggest_rules::{self as rules, Lane, META};
use super::{Error, R, hash_of, iso, now_iso, page, same_or};
use chrono::{DateTime, Duration, Utc};
use gtm_core::i18n::{self, join, msg, msgn};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::HashMap;

// ---- watchers that fail ----------------------------------------------------------------------------------------

/// A watcher's name in a sentence.
pub fn watcher_name(w: &str) -> &'static str {
    match w {
        "search" => "rank checks",
        "outbound" => "Outbound's data",
        "abm" => "ABM's data",
        "linkedin" => "your LinkedIn posts",
        "competitors" => "competitor data",
        "schedules" => "your schedules",
        "crm" => "your CRM",
        "searchConsole" => "Search Console",
        "analytics" => "Analytics",
        "site" => "your published pages",
        "newsletter" => "your newsletter",
        "posts" => "your posts' results",
        _ => "a source",
    }
}
/// Failures in a row before a watcher pauses (an expired sign-in pauses at once).
pub const FAILS: i32 = 5;

/// A paused watcher tries again once a day; otherwise it runs.
pub async fn may_run(db: &PgPool, co: &str, watcher: &str, now: DateTime<Utc>) -> R<bool> {
    let paused: Option<DateTime<Utc>> = sqlx::query_scalar(
        "select paused_at from suggest_watchers where company_id = $1::uuid and watcher = $2",
    )
    .bind(co)
    .bind(watcher)
    .fetch_optional(db)
    .await?
    .flatten();
    Ok(paused.is_none_or(|p| now - p > Duration::days(1)))
}

/// The sign-in behind these sources expired (the sync says so): the error, if it did.
pub async fn signin_expired(db: &PgPool, co: &str, sources: &[&str]) -> R<Option<String>> {
    Ok(sqlx::query_scalar(
        "select last_error from wh.sources where company_id::text = $1 and source = any($2) and enabled and status = 'failing'
            and last_error ~* '(sign.?in|expired|reconnect|not connected|unauthori[sz]ed|401|token)' limit 1",
    )
    .bind(co)
    .bind(sources)
    .fetch_optional(db)
    .await?)
}

/// Record a watcher's run: a success clears its failures; a failure counts, and the 5th in a row (the 1st for an
/// expired sign-in) pauses it and says so once.
pub async fn ran(
    db: &PgPool,
    co: &str,
    watcher: &str,
    failed: Option<(&str, bool)>,
    now: DateTime<Utc>,
) -> R<()> {
    let Some((err, signin)) = failed else {
        sqlx::query(
            "update suggest_watchers set fails = 0, paused_at = null, said = false, last_error = null, updated_at = $3
              where company_id = $1::uuid and watcher = $2 and (fails > 0 or paused_at is not null)",
        )
        .bind(co)
        .bind(watcher)
        .bind(now)
        .execute(db)
        .await?;
        return Ok(());
    };
    let err = crate::toolkit::js::slice(err, 160);
    let (fails, paused, said): (i32, Option<DateTime<Utc>>, bool) = sqlx::query_as(
        "insert into suggest_watchers (company_id, watcher, fails, last_error, updated_at) values ($1::uuid, $2, 1, $3, $4)
         on conflict (company_id, watcher) do update set fails = suggest_watchers.fails + 1, last_error = excluded.last_error, updated_at = excluded.updated_at
         returning fails, paused_at, said",
    )
    .bind(co)
    .bind(watcher)
    .bind(&err)
    .bind(now)
    .fetch_one(db)
    .await?;
    if fails >= if signin { 1 } else { FAILS } {
        if paused.is_none() {
            sqlx::query("update suggest_watchers set paused_at = $3 where company_id = $1::uuid and watcher = $2")
                .bind(co)
                .bind(watcher)
                .bind(now)
                .execute(db)
                .await?;
        }
        if !said {
            let text = if signin {
                msg(
                    "I stopped checking {what}: the sign-in expired. Connect it again in Connections and I'll pick up where I left off.",
                    &[("what", watcher_name(watcher).into())],
                )
            } else {
                msgn(
                    fails as i64,
                    "I stopped checking {what} after {count} failed try in a row.",
                    "I stopped checking {what} after {count} failed tries in a row.",
                    &[("what", watcher_name(watcher).into())],
                )
            };
            let why = msg("Last error: {error}", &[("error", err.clone().into())]);
            deliver::notice(
                db,
                co,
                now,
                "chief.paused",
                &format!("paused:{watcher}"),
                Lane::Next,
                text.clone(),
                why,
                None,
                &[],
                false,
            )
            .await?;
            deliver::activity(db, co, now, &text, false).await?;
            sqlx::query("update suggest_watchers set said = true where company_id = $1::uuid and watcher = $2")
                .bind(co)
                .bind(watcher)
                .execute(db)
                .await?;
        }
    }
    Ok(())
}

/// What a paused watcher shows on "What I watch".
async fn paused_lines(db: &PgPool, co: &str) -> R<HashMap<String, String>> {
    let rows: Vec<(String, i32, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "select watcher, fails, last_error, paused_at from suggest_watchers where company_id = $1::uuid and paused_at is not null",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(w, f, e, at)| {
            let line = format!(
                "Paused {} after {} failed {}{}",
                at.format("%b %-d"),
                f,
                if f == 1 { "try" } else { "tries" },
                e.map(|e| format!(": {e}")).unwrap_or_default()
            );
            (w, line)
        })
        .collect())
}

// ---- answers ----------------------------------------------------------------------------------------------------

/// The log and score for a card acted on (Done, Spend, a run).
pub async fn acted(db: &PgPool, co: &str, sid: &str) -> R<()> {
    acted_at(db, co, sid, Utc::now()).await
}
async fn acted_at(db: &PgPool, co: &str, sid: &str, now: DateTime<Utc>) -> R<()> {
    let kind: Option<String> = sqlx::query_scalar(
        "select kind from suggestions where company_id = $1::uuid and id::text = $2",
    )
    .bind(co)
    .bind(sid)
    .fetch_optional(db)
    .await?;
    let Some(kind) = kind else { return Ok(()) };
    outcome(db, co, sid, &kind, "acted", None, now).await?;
    sqlx::query(
        "insert into suggest_scores (company_id, kind, acted) values ($1::uuid, $2, 1)
         on conflict (company_id, kind) do update set acted = suggest_scores.acted + 1",
    )
    .bind(co)
    .bind(&kind)
    .execute(db)
    .await?;
    Ok(())
}
/// The log for an old "Not now" (hidden for today).
pub async fn snoozed(db: &PgPool, co: &str, sid: &str) -> R<()> {
    let kind: Option<String> = sqlx::query_scalar(
        "select kind from suggestions where company_id = $1::uuid and id::text = $2",
    )
    .bind(co)
    .bind(sid)
    .fetch_optional(db)
    .await?;
    if let Some(k) = kind {
        outcome(db, co, sid, &k, "dismissed", Some("not_now"), Utc::now()).await?;
    }
    Ok(())
}
async fn outcome(
    db: &PgPool,
    co: &str,
    sid: &str,
    kind: &str,
    what: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> R<()> {
    let r = sqlx::query(
        "update suggest_log set outcome = $3, reason = $4, outcome_at = $5 where company_id = $1::uuid and suggestion_id::text = $2 and why is null and outcome is null",
    )
    .bind(co)
    .bind(sid)
    .bind(what)
    .bind(reason)
    .bind(now)
    .execute(db)
    .await?;
    if r.rows_affected() == 0 {
        // Answered from the cards list before any message about it: logged now.
        sqlx::query(
            "insert into suggest_log (company_id, at, kind, subject_key, suggestion_id, shown, outcome, reason, outcome_at)
             select $1::uuid, $6, $3, subject_key, id, false, $4, $5, $6 from suggestions where company_id = $1::uuid and id::text = $2",
        )
        .bind(co)
        .bind(sid)
        .bind(kind)
        .bind(what)
        .bind(reason)
        .bind(now)
        .execute(db)
        .await?;
    }
    Ok(())
}

/// What an answer did: the line to show, and until when (a snooze, a check, a mute).
pub struct Answered {
    pub said: Value,
    pub until: Option<DateTime<Utc>>,
}

/// `chief.suggestionAnswer`: Not now, Already done, Not useful or Wrong, on a message (its id) or a card (its id).
pub async fn answer(
    db: &PgPool,
    co: &str,
    id: &str,
    answer: &str,
    note: Option<&str>,
    who: &str,
    now: DateTime<Utc>,
) -> R<Answered> {
    if !matches!(answer, "not_now" | "done" | "not_useful" | "wrong") {
        return Err(Error::Bad(
            "Pick Not now, Already done, Not useful or Wrong".into(),
        ));
    }
    if !(id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')) {
        return Err(Error::Bad("That suggestion is gone".into()));
    }
    // A message points at its card; a roll-up or notice has none.
    let msg_row: Option<(Option<String>, String)> = sqlx::query_as(
        "select suggestion_id::text, kind from suggest_inbox where company_id = $1::uuid and id = $2::uuid",
    )
    .bind(co)
    .bind(id)
    .fetch_optional(db)
    .await?;
    if let Some((_, _)) = &msg_row {
        sqlx::query("update suggest_inbox set delivered_at = coalesce(delivered_at, $3) where company_id = $1::uuid and id = $2::uuid")
            .bind(co)
            .bind(id)
            .bind(now)
            .execute(db)
            .await?;
    }
    let sid = match &msg_row {
        Some((Some(s), _)) => s.clone(),
        Some((None, _)) => {
            return Ok(Answered {
                said: msg("Noted.", &[]),
                until: None,
            });
        }
        None => id.to_owned(),
    };
    let r = sqlx::query(
        "select kind, subject_key, status, evidence, texts, title from suggestions where company_id = $1::uuid and id = $2::uuid",
    )
    .bind(co)
    .bind(&sid)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::Bad("That suggestion is gone".into()))?;
    let kind: String = r.get("kind");
    let subject: String = r.get("subject_key");
    let status: String = r.get("status");
    let tz = tz_of(db, co).await?;
    let set = |st: &'static str, until: Option<DateTime<Utc>>| {
        let (db, co, sid, who) = (db, co, sid.clone(), who.to_owned());
        async move {
            sqlx::query(
                "update suggestions set status = $3, acted_at = $5, acted_by = $4, updated_at = $5, hidden_until = $6 where company_id = $1::uuid and id = $2::uuid",
            )
            .bind(co)
            .bind(&sid)
            .bind(st)
            .bind(&who)
            .bind(now)
            .bind(until)
            .execute(db)
            .await?;
            sqlx::query(
                "update suggestions set status = $3, acted_at = $4, hidden_until = $5, updated_at = $4 where company_id = $1::uuid and folded_into = $2::uuid and status = 'folded'",
            )
            .bind(co)
            .bind(&sid)
            .bind(st)
            .bind(now)
            .bind(until)
            .execute(db)
            .await?;
            Ok::<(), Error>(())
        }
    };
    let out = match answer {
        "not_now" => {
            let until = deliver::tomorrow_brief(db, co, &tz, now).await?;
            if matches!(status.as_str(), "open" | "folded") {
                set("hidden", Some(until)).await?;
            }
            // It may come back: the cool-down forgets it.
            sqlx::query("delete from suggest_said where company_id = $1::uuid and kind = $2 and subject_key = $3")
                .bind(co)
                .bind(&kind)
                .bind(&subject)
                .execute(db)
                .await?;
            outcome(db, co, &sid, &kind, "dismissed", Some("not_now"), now).await?;
            Answered {
                said: msg("I'll bring this back tomorrow.", &[]),
                until: Some(until),
            }
        }
        "done" => {
            if matches!(status.as_str(), "open" | "folded") {
                set("done", None).await?;
                super::coworker::check_back(db, co, &sid).await?;
            }
            // Every "done" gets a result check in 14 days (a watcher with its own check keeps that one if sooner).
            let due: DateTime<Utc> = sqlx::query_scalar(
                "insert into suggestion_checks (company_id, suggestion_id, agent, kind, subject_key, metric, baseline, acted_at, due_at)
                 select $1::uuid, id, agent, kind, subject_key, 'recheck', '{}'::jsonb, $3, $3 + interval '14 days' from suggestions where company_id = $1::uuid and id = $2::uuid
                 on conflict (suggestion_id) do update set due_at = least(suggestion_checks.due_at, excluded.due_at), status = 'waiting', updated_at = now()
                 returning due_at",
            )
            .bind(co)
            .bind(&sid)
            .bind(now)
            .fetch_one(db)
            .await?;
            acted_at(db, co, &sid, now).await?;
            Answered {
                said: msg(
                    "Noted. I'll check how it went on {date}.",
                    &[("date", mdm(&tz, due))],
                ),
                until: Some(due),
            }
        }
        _ => {
            let wrong = answer == "wrong";
            let until = now + Duration::days(30);
            if matches!(status.as_str(), "open" | "folded" | "hidden") {
                set("hidden", Some(until)).await?;
            }
            let evidence = wrong.then(|| json!({ "texts": r.get::<Option<Value>, _>("texts"), "title": r.get::<String, _>("title"), "evidence": r.get::<Value, _>("evidence") }));
            sqlx::query(
                "insert into suggest_mutes (company_id, kind, subject_key, until, reason, note, evidence, at) values ($1::uuid, $2, $3, $4, $5, $6, $7, $8)
                 on conflict (company_id, kind, subject_key) do update set until = excluded.until, reason = excluded.reason, note = excluded.note,
                   evidence = coalesce(excluded.evidence, suggest_mutes.evidence), at = excluded.at",
            )
            .bind(co)
            .bind(&kind)
            .bind(&subject)
            .bind(until)
            .bind(answer)
            .bind(note.map(|n| crate::toolkit::js::slice(n, 500)))
            .bind(evidence)
            .bind(now)
            .execute(db)
            .await?;
            outcome(db, co, &sid, &kind, "dismissed", Some(answer), now).await?;
            sqlx::query(
                "insert into suggest_scores (company_id, kind, dismissed) values ($1::uuid, $2, $3)
                 on conflict (company_id, kind) do update set dismissed = suggest_scores.dismissed + excluded.dismissed",
            )
            .bind(co)
            .bind(&kind)
            .bind(if wrong { 2.0 } else { 1.0 })
            .execute(db)
            .await?;
            let base = if wrong {
                msg("Thanks. I've stopped this one and logged why.", &[])
            } else {
                msg("I'll show fewer of these.", &[])
            };
            let said = if demote(db, co, &kind, now).await? {
                join(
                    vec![base, msg("From now on they go in the digest.", &[])],
                    " ",
                )
            } else {
                base
            };
            Answered {
                said,
                until: Some(until),
            }
        }
    };
    Ok(out)
}

/// Three dismissals in 14 days with nothing acted on: the kind goes to the digest, said once with an undo. Counted
/// again only after an undo.
pub async fn demote(db: &PgPool, co: &str, kind: &str, now: DateTime<Utc>) -> R<bool> {
    let (dismissed, acted, demoted, undone): (i64, i64, Option<DateTime<Utc>>, Option<DateTime<Utc>>) = sqlx::query_as(
        "select (select count(*) from suggest_log l where l.company_id = $1::uuid and l.kind = $2 and l.outcome = 'dismissed' and l.reason in ('not_useful', 'wrong')
                   and l.outcome_at > $3 - interval '14 days' and l.outcome_at > coalesce(s.undone_at, '-infinity')),
                (select count(*) from suggest_log l where l.company_id = $1::uuid and l.kind = $2 and l.outcome = 'acted' and l.outcome_at > $3 - interval '14 days'),
                s.demoted_at, s.undone_at
           from (select 1) one left join suggest_scores s on s.company_id = $1::uuid and s.kind = $2",
    )
    .bind(co)
    .bind(kind)
    .bind(now)
    .fetch_one(db)
    .await?;
    let already = demoted.is_some_and(|d| undone.is_none_or(|u| u < d));
    if already || dismissed < 3 || acted > 0 {
        return Ok(false);
    }
    sqlx::query(
        "insert into suggest_scores (company_id, kind, demoted_at) values ($1::uuid, $2, $3)
         on conflict (company_id, kind) do update set demoted_at = excluded.demoted_at",
    )
    .bind(co)
    .bind(kind)
    .bind(now)
    .execute(db)
    .await?;
    let title = rules::meta(kind).map_or(kind, |m| m.title);
    deliver::notice(
        db,
        co,
        now,
        "chief.demoted",
        &format!("demoted:{kind}"),
        Lane::Next,
        msg(
            "“{what}” goes in the digest from now on: the last 3 were dismissed and none was acted on.",
            &[("what", title.into())],
        ),
        Value::from(""),
        Some(json!({ "label": msg("Undo", &[]), "action": "chief.watcherSet", "args": { "kind": kind, "lane": "now" } })),
        &[],
        false,
    )
    .await?;
    Ok(true)
}

// ---- What I watch --------------------------------------------------------------------------------------------------

async fn set_watchers<'e>(db: impl sqlx::PgExecutor<'e>, co: &str, v: &Value) -> R<()> {
    sqlx::query(
        "insert into suggestion_prefs (company_id, watchers, updated_at) values ($1::uuid, $2, now())
         on conflict (company_id) do update set watchers = excluded.watchers, updated_at = now()",
    )
    .bind(co)
    .bind(v)
    .execute(db)
    .await?;
    Ok(())
}

/// `chief.watchers` (param agent): each kind's on/off, lane, threshold in words, last 90-day count, score, demoted.
pub async fn watchers_view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let p = deliver::prefs(db, co).await?;
    let agent = q.param("agent").filter(|a| !a.is_empty());
    let scores: HashMap<String, (f64, f64, bool)> = sqlx::query_as::<_, (String, f64, f64, bool)>(
        "select kind, acted, dismissed, (demoted_at is not null and (undone_at is null or undone_at < demoted_at)) from suggest_scores where company_id = $1::uuid",
    )
    .bind(co)
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|(k, a, d, x)| (k, (a, d, x)))
    .collect();
    let paused = paused_lines(db, co).await?;
    let rows: Vec<Value> = META
        .iter()
        .filter(|m| agent.is_none_or(|a| a == m.agent))
        .map(|m| {
            let s = &p.watchers[m.kind];
            let (a, d, demoted) = scores.get(m.kind).copied().unwrap_or((0.0, 0.0, false));
            let on = s["on"] != false && s["lane"] != "off" && !p.muted.iter().any(|x| x == m.kind);
            let lane = if !on {
                "off"
            } else if s["lane"] == "digest" || demoted || m.lane == Lane::Digest && s["lane"] != "now" {
                "digest"
            } else {
                "now"
            };
            let mut v = json!({
                "kind": m.kind, "agent": m.agent, "title": i18n::tr(q.lang, m.title, &[]), "on": on, "lane": lane,
                "score": { "acted": a, "dismissed": d }, "demoted": demoted,
            });
            if let Some(t) = m.th {
                let val = rules::threshold(m.kind, &p.watchers).unwrap_or(t.value);
                v["threshold"] = json!({ "value": val, "unit": t.unit, "label": rules::th_label(&t, val) });
            }
            if let Some(c) = s["preview"]["count"].as_i64() {
                v["preview"] = json!({ "count": c });
            }
            if let Some(line) = paused.get(m.watcher) {
                v["paused"] = json!(line);
            }
            v
        })
        .collect();
    let summary = json!({ "total": rows.len() });
    let version = i64::from(hash_of(&json!([summary, rows])));
    Ok(same_or(q.since, page(version, summary, rows, &now_iso())))
}

/// `chief.watcherSet`: on/off, lane (now = as the rules say, digest, off) and threshold. "now" also undoes a move to
/// the digest and wakes a paused watcher.
pub async fn watcher_set(
    db: &PgPool,
    co: &str,
    kind: &str,
    on: Option<bool>,
    lane: Option<&str>,
    threshold: Option<f64>,
) -> R<()> {
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    watcher_set_in(&mut tx, co, kind, on, lane, threshold).await?;
    tx.commit().await?;
    Ok(())
}

/// `watcher_set` inside the caller's transaction (steer applies all its changes in one).
async fn watcher_set_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    kind: &str,
    on: Option<bool>,
    lane: Option<&str>,
    threshold: Option<f64>,
) -> R<()> {
    let Some(m) = rules::meta(kind) else {
        return Err(Error::Bad("No suggestions of that kind".into()));
    };
    let mut p = deliver::prefs(&mut *c, co).await?;
    let mut s = p.watchers[kind].clone();
    if !s.is_object() {
        s = json!({});
    }
    if let Some(o) = on {
        s["on"] = json!(o);
        if !o {
            s["asked"] = Value::Null;
        }
        if o && s["lane"] == "off" {
            s["lane"] = Value::Null;
        }
    }
    if let Some(l) = lane {
        match l {
            "now" => {
                s["lane"] = Value::Null;
                s["on"] = json!(true);
                // Asked for by a person: told each time, past the day's caps (`deliver`).
                s["asked"] = json!(true);
                sqlx::query("update suggest_scores set undone_at = now() where company_id = $1::uuid and kind = $2 and demoted_at is not null")
                    .bind(co)
                    .bind(kind)
                    .execute(&mut *c)
                    .await?;
            }
            "digest" | "off" => {
                s["lane"] = json!(l);
                s["asked"] = Value::Null;
            }
            _ => return Err(Error::Bad("Pick now, digest or off".into())),
        }
    }
    if let Some(v) = threshold {
        let Some(t) = m.th else {
            return Err(Error::Bad("That one has no threshold to change".into()));
        };
        if !(t.min..=t.max).contains(&v) {
            return Err(Error::Bad(format!(
                "Pick a number from {} to {}",
                rules::num(t.min),
                rules::num(t.max)
            )));
        }
        s["threshold"] = json!(v);
        s["preview"] = Value::Null;
    }
    if s["on"] == true {
        sqlx::query("update suggest_watchers set fails = 0, paused_at = null, said = false where company_id = $1::uuid and watcher = $2")
            .bind(co)
            .bind(m.watcher)
            .execute(&mut *c)
            .await?;
        if p.muted.iter().any(|x| x == kind) {
            suggest::mute(&mut *c, co, kind, false).await?;
        }
    }
    if !p.watchers.is_object() {
        p.watchers = json!({});
    }
    p.watchers[kind] = s;
    set_watchers(&mut *c, co, &p.watchers).await
}

/// What a replay found: (when, line).
pub type Sample = (DateTime<Utc>, String);
/// A replay's hits: (when, subject, line).
type Hits = Vec<(DateTime<Utc>, String, String)>;

/// The watcher has any stored data to replay.
async fn has_data(db: &PgPool, co: &str, watcher: &str) -> R<bool> {
    let q = match watcher {
        "crm" => "select exists (select 1 from wh.deals where company_id::text = $1)",
        "searchConsole" => {
            "select exists (select 1 from wh.metrics_daily where company_id::text = $1 and source = 'search_console')"
        }
        "analytics" => {
            "select exists (select 1 from wh.metrics_daily where company_id::text = $1 and source = 'google_analytics')"
        }
        "site" => "select exists (select 1 from page_seo_checks where company_id = $1)",
        _ => {
            "select exists (select 1 from wh.metrics_daily where company_id::text = $1 and source = 'newsletter') or exists (select 1 from wh.events where company_id::text = $1 and kind = 'newsletter_click')"
        }
    };
    Ok(sqlx::query_scalar(q).bind(co).fetch_one(db).await?)
}

/// Replays one watcher day by day over the last 90 days (metric watchers a week at a time). The same thing counts
/// again only after a week, as the cool-down does. Returns (when, subject, line) per kind.
async fn replay(
    db: &PgPool,
    co: &str,
    watcher: &str,
    watchers: &Value,
    now: DateTime<Utc>,
) -> R<HashMap<String, Hits>> {
    let mut hits: HashMap<String, Hits> = HashMap::new();
    if !has_data(db, co, watcher).await? {
        return Ok(hits);
    }
    let tz = tz_of(db, co).await?;
    let step = if matches!(watcher, "searchConsole" | "analytics") {
        7
    } else {
        1
    };
    let mut d = 90;
    while d >= 0 {
        let t = now - Duration::days(d);
        let w = W {
            db,
            co,
            now: t,
            tz: tz.clone(),
            watchers: watchers.clone(),
            known: json!([]),
        };
        let seen = match watcher {
            "crm" => more::crm_watch(&w).await?,
            "searchConsole" => more::search_console_watch(&w).await?,
            "analytics" => more::analytics_watch(&w).await?,
            "site" => more::site_watch(&w).await?,
            _ => more::newsletter_watch(&w).await?,
        };
        for s in seen {
            let h = hits.entry(s.card.kind.to_owned()).or_default();
            if !h
                .iter()
                .any(|x| x.1 == s.card.subject && t - x.0 < Duration::days(deliver::COOL_DAYS))
            {
                h.push((t, s.card.subject.clone(), en(&s.card.title)));
            }
        }
        d -= step;
    }
    Ok(hits)
}
fn replays(watcher: &str) -> bool {
    matches!(
        watcher,
        "crm" | "searchConsole" | "analytics" | "site" | "newsletter"
    )
}

/// How often a kind would have spoken in the last 90 days: its watcher replayed over stored history. Kinds whose
/// watcher reads only today's state count the cards they really made.
pub async fn preview(
    db: &PgPool,
    co: &str,
    kind: &str,
    threshold: Option<f64>,
    now: DateTime<Utc>,
) -> R<(usize, Vec<Sample>)> {
    let Some(m) = rules::meta(kind) else {
        return Err(Error::Bad("No suggestions of that kind".into()));
    };
    let p = deliver::prefs(db, co).await?;
    let mut watchers = p.watchers.clone();
    if !watchers.is_object() {
        watchers = json!({});
    }
    if let Some(t) = threshold {
        if let Some(th) = m.th
            && !(th.min..=th.max).contains(&t)
        {
            return Err(Error::Bad(format!(
                "Pick a number from {} to {}",
                rules::num(th.min),
                rules::num(th.max)
            )));
        }
        watchers[kind]["threshold"] = json!(t);
    }
    let hits: Hits = if replays(m.watcher) {
        replay(db, co, m.watcher, &watchers, now)
            .await?
            .remove(kind)
            .unwrap_or_default()
    } else {
        history(db, co, kind, now).await?
    };
    let n = hits.len();
    let samples: Vec<Sample> = hits.into_iter().rev().take(5).map(|h| (h.0, h.2)).collect();
    if threshold.is_none() || threshold == rules::threshold(kind, &p.watchers) {
        let mut all = p.watchers.clone();
        if !all.is_object() {
            all = json!({});
        }
        all[kind]["preview"] = json!({ "count": n, "at": iso(now) });
        set_watchers(db, co, &all).await?;
    }
    Ok((n, samples))
}
/// The cards a kind really made in 90 days (a week apart per thing).
async fn history(db: &PgPool, co: &str, kind: &str, now: DateTime<Utc>) -> R<Hits> {
    let rows: Vec<(DateTime<Utc>, String, String)> = sqlx::query_as(
        "select created_at, subject_key, title from suggestions where company_id = $1::uuid and kind = $2 and created_at > $3 - interval '90 days'
          order by created_at",
    )
    .bind(co)
    .bind(kind)
    .bind(now)
    .fetch_all(db)
    .await?;
    let mut hits: Hits = vec![];
    for (t, s, line) in rows {
        if !hits
            .iter()
            .any(|h| h.1 == s && t - h.0 < Duration::days(deliver::COOL_DAYS))
        {
            hits.push((t, s, line));
        }
    }
    Ok(hits)
}

/// The 90-day counts for What I watch, for kinds that have none yet: one replay per watcher.
pub async fn refresh_previews(db: &PgPool, co: &str, now: DateTime<Utc>) -> R<()> {
    let p = deliver::prefs(db, co).await?;
    let mut all = if p.watchers.is_object() {
        p.watchers.clone()
    } else {
        json!({})
    };
    let missing: Vec<&rules::Meta> = META
        .iter()
        .filter(|m| all[m.kind]["preview"]["count"].is_null())
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let mut done: HashMap<&str, HashMap<String, Hits>> = HashMap::new();
    for m in &missing {
        let n = if replays(m.watcher) {
            if !done.contains_key(m.watcher) {
                done.insert(
                    m.watcher,
                    replay(db, co, m.watcher, &p.watchers, now).await?,
                );
            }
            done[m.watcher].get(m.kind).map_or(0, Vec::len)
        } else {
            history(db, co, m.kind, now).await?.len()
        };
        all[m.kind]["preview"] = json!({ "count": n, "at": iso(now) });
    }
    set_watchers(db, co, &all).await
}

// ---- steering in words -------------------------------------------------------------------------------------------

/// Words that point at kinds.
const TOPICS: &[(&[&str], &[&str])] = &[
    (
        &["ranking", "rank", "position", "seo", "keyword"],
        &["search.rankDrop", "search.nearPage1", "search.pageClicks"],
    ),
    (
        &["search console", "clicks", "traffic"],
        &["search.pageClicks", "search.pageDropped"],
    ),
    (
        &["competitor"],
        &["pr.competitorChanges", "ads.competitorAds"],
    ),
    (
        &["linkedin", "post"],
        &["linkedin.hotPost", "linkedin.nothingScheduled"],
    ),
    (
        &["newsletter", "unsubscribe", "open rate"],
        &[
            "newsletter.openDrop",
            "newsletter.unsubSpike",
            "newsletter.accountEngaged",
        ],
    ),
    (&["renewal"], &["abm.renewalRisk"]),
    (
        &["deal", "crm", "pipeline"],
        &[
            "abm.dealQuiet",
            "outbound.buyerQuiet",
            "abm.renewalRisk",
            "abm.newWin",
            "abm.bigDealLost",
        ],
    ),
    (
        &["repl", "inbox"],
        &["outbound.replyWaiting", "outbound.buyerQuiet"],
    ),
    (&["visit", "pricing page"], &["abm.pricingVisits"]),
    (
        &["email finding", "find email", "missing email"],
        &["abm.findEmails", "abm.emailSetup"],
    ),
    (
        &["mailbox", "campaign"],
        &["outbound.underPlan", "outbound.mailboxCap"],
    ),
    (&["sign-up", "signup", "form"], &["search.signupsFalling"]),
    (
        &["broken", "error", "index"],
        &["search.brokenPage", "search.indexProblem"],
    ),
    (
        &["follow-up", "follow up", "how it went"],
        &[
            "search.followUp",
            "outbound.followUp",
            "abm.followUp",
            "linkedin.followUp",
            "newsletter.followUp",
            "ads.followUp",
            "chief.followUp",
        ],
    ),
    (&["stale", "open work", "untouched"], &["chief.staleWork"]),
    (
        &["lesson", "what works"],
        &["chief.lesson", "chief.lessonCheck"],
    ),
];

/// One change steering made.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: Option<String>,
    pub what: String,
}

/// Plain words to settings by simple rules (used when no AI is connected, and to check the AI's answer).
pub fn steer_rules(text: &str) -> Vec<(Option<&'static str>, &'static str, Value)> {
    let t = text.to_lowercase();
    let mut out: Vec<(Option<&'static str>, &'static str, Value)> = vec![];
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    if t.contains("weekend") {
        let allow = has(&[
            "on weekends",
            "weekends are fine",
            "weekends too",
            "allow",
            "ok on",
        ]) && !has(&["no ", "not ", "don't", "off"]);
        out.push((None, "weekendsOff", json!(!allow)));
    }
    if t.contains("urgent") && has(&["break", "always", "even at night", "anytime", "any time"]) {
        out.push((
            None,
            "urgentBreaksThrough",
            json!(!has(&["don't", "do not", "never"])),
        ));
    }
    if has(&[
        "pause today",
        "quiet today",
        "nothing today",
        "not today",
        "pause for today",
    ]) {
        out.push((None, "pauseToday", json!(true)));
    }
    if t.contains("big deal") && has(&["only", "just"]) {
        for k in [
            "abm.dealQuiet",
            "outbound.buyerQuiet",
            "abm.renewalRisk",
            "abm.newWin",
        ] {
            out.push((Some(k), "lane", json!("digest")));
        }
        out.push((Some("abm.bigDealLost"), "lane", json!("now")));
        return out;
    }
    let lane = if has(&[
        "stop",
        "no more",
        "never",
        "turn off",
        "don't tell",
        "do not tell",
        "mute",
    ]) {
        Some("off")
    } else if has(&[
        "less",
        "fewer",
        "only in the digest",
        "in the digest",
        "not so often",
        "too many",
        "too much",
    ]) {
        Some("digest")
    } else if has(&[
        "more",
        "right away",
        "straight away",
        "tell me when",
        "always tell",
    ]) {
        Some("now")
    } else {
        None
    };
    if let Some(l) = lane {
        for (words, kinds) in TOPICS {
            if words.iter().any(|w| t.contains(w)) {
                for k in *kinds {
                    if !out.iter().any(|o| o.0 == Some(*k)) {
                        out.push((Some(*k), "lane", json!(l)));
                    }
                }
            }
        }
    }
    out
}

/// `chief.steer`: plain words ("tell me less about rankings", "only big deals", "no notifications on weekends") to
/// settings, with the company's AI when connected (checked against what exists), else simple rules. Returns what
/// changed, in words.
pub async fn steer(
    db: &PgPool,
    co: &str,
    text: &str,
    ai: Option<AiFn>,
    now: DateTime<Utc>,
) -> R<(Value, Vec<Change>)> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Bad("Say what to change".into()));
    }
    let mut plan: Vec<(Option<String>, String, Value)> = vec![];
    if let Some(ai) = ai {
        let kinds: Vec<Value> = META
            .iter()
            .map(|m| json!({ "kind": m.kind, "title": m.title }))
            .collect();
        let system = "Map the person's words to settings for their AI coworkers' suggestions. Answer only JSON: \
            {\"changes\":[{\"kind\":\"<kind or null>\",\"set\":\"lane|on|threshold|weekendsOff|urgentBreaksThrough|pauseToday\",\"value\":…}]}. \
            lane is now, digest or off. Only kinds from the list. No change you are unsure of.";
        let prompt = format!(
            "Kinds: {}\nThe person said: {text}",
            serde_json::to_string(&kinds).unwrap_or_default()
        );
        if let Ok(a) = ai(system.to_owned(), prompt).await
            && let (Some(i), Some(j)) = (a.find('{'), a.rfind('}'))
            && j > i
            && let Ok(v) = serde_json::from_str::<Value>(&a[i..=j])
        {
            for c in v["changes"].as_array().into_iter().flatten() {
                let kind = c["kind"]
                    .as_str()
                    .filter(|k| rules::meta(k).is_some())
                    .map(str::to_owned);
                let set = c["set"].as_str().unwrap_or("");
                let ok = match set {
                    "lane" => {
                        kind.is_some()
                            && matches!(c["value"].as_str(), Some("now" | "digest" | "off"))
                    }
                    "on" => kind.is_some() && c["value"].is_boolean(),
                    "threshold" => kind.is_some() && c["value"].is_number(),
                    "weekendsOff" | "urgentBreaksThrough" | "pauseToday" => c["value"].is_boolean(),
                    _ => false,
                };
                if ok {
                    plan.push((kind, set.to_owned(), c["value"].clone()));
                }
            }
        }
    }
    if plan.is_empty() {
        plan = steer_rules(text)
            .into_iter()
            .map(|(k, s, v)| (k.map(str::to_owned), s.to_owned(), v))
            .collect();
    }
    // Reads first (when a pause ends), then every change and the tool call's applied mark in one transaction that
    // checks the run still holds its job: a Stop or a lost lease while a write waits stops all of them (a claim before pool writes was not enough).
    let pause_until = if plan.iter().any(|(_, s, _)| s == "pauseToday") {
        Some(pause_end(db, co, now).await?)
    } else {
        None
    };
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    let mut changed: Vec<Change> = vec![];
    for (kind, set, v) in plan {
        let what = match (set.as_str(), kind.as_deref()) {
            ("lane", Some(k)) => {
                let l = v.as_str().unwrap_or("now");
                watcher_set_in(&mut tx, co, k, None, Some(l), None).await?;
                let title = rules::meta(k).map_or(k, |m| m.title);
                match l {
                    "off" => format!("Off: {title}"),
                    "digest" => format!("Digest only: {title}"),
                    _ => format!("Told as it happens: {title}"),
                }
            }
            ("on", Some(k)) => {
                let on = v.as_bool().unwrap_or(true);
                watcher_set_in(&mut tx, co, k, Some(on), None, None).await?;
                format!(
                    "{}: {}",
                    if on { "On" } else { "Off" },
                    rules::meta(k).map_or(k, |m| m.title)
                )
            }
            ("threshold", Some(k)) => {
                let x = v.as_f64().unwrap_or(0.0);
                // Out of range or no threshold: skipped (checked before writing, so the transaction stays usable).
                let Some(t) = rules::meta(k).and_then(|m| m.th) else {
                    continue;
                };
                if !(t.min..=t.max).contains(&x) {
                    continue;
                }
                watcher_set_in(&mut tx, co, k, None, None, Some(x)).await?;
                rules::th_label(&t, x)
            }
            ("weekendsOff", _) => {
                let off = v.as_bool().unwrap_or(true);
                prefs_set_in(&mut tx, co, &json!({ "weekendsOff": off })).await?;
                (if off {
                    "Nothing on weekends"
                } else {
                    "Weekends are fine"
                })
                .to_owned()
            }
            ("urgentBreaksThrough", _) => {
                let on = v.as_bool().unwrap_or(true);
                prefs_set_in(&mut tx, co, &json!({ "urgentBreaksThrough": on })).await?;
                (if on {
                    "Urgent things break through quiet hours"
                } else {
                    "Urgent things wait for the morning too"
                })
                .to_owned()
            }
            ("pauseToday", _) => {
                let Some(until) = pause_until else { continue };
                prefs_set_in(&mut tx, co, &json!({ "pausedUntil": iso(until) })).await?;
                format!("Paused until {}", until.format("%b %-d"))
            }
            _ => continue,
        };
        changed.push(Change { kind, what });
    }
    tx.commit().await?;
    let said = if changed.is_empty() {
        msg(
            "I didn't find a setting for that. Try “tell me less about rankings” or “nothing on weekends”.",
            &[],
        )
    } else {
        msgn(
            changed.len() as i64,
            "Done: {count} change. It shows on What I watch.",
            "Done: {count} changes. They show on What I watch.",
            &[],
        )
    };
    Ok((said, changed))
}

// ---- global controls ---------------------------------------------------------------------------------------------

/// `chief.suggestionPrefsSet`: weekends off, urgent breaks through, paused until, known changes, which AI writes.
pub async fn prefs_set(db: &PgPool, co: &str, b: &Value) -> R<()> {
    let mut tx = db.begin().await?;
    super::runs::owned_in(&mut tx).await?;
    prefs_set_in(&mut tx, co, b).await?;
    tx.commit().await?;
    Ok(())
}

/// `prefs_set` inside the caller's transaction.
async fn prefs_set_in(c: &mut sqlx::PgConnection, co: &str, b: &Value) -> R<()> {
    let bool_of = |k: &str| -> R<Option<bool>> {
        match &b[k] {
            Value::Null => Ok(None),
            Value::Bool(x) => Ok(Some(*x)),
            _ => Err(Error::Bad(format!("{k} is on or off"))),
        }
    };
    let weekends = bool_of("weekendsOff")?;
    let urgent = bool_of("urgentBreaksThrough")?;
    let paused: Option<Option<DateTime<Utc>>> = match &b["pausedUntil"] {
        Value::Null if b.get("pausedUntil").is_some() => Some(None),
        Value::Null => None,
        Value::String(s) => Some(Some(
            DateTime::parse_from_rfc3339(s)
                .map_err(|_| Error::Bad("Pick when the pause ends".into()))?
                .with_timezone(&Utc),
        )),
        _ => return Err(Error::Bad("Pick when the pause ends".into())),
    };
    let known: Option<Value> = match &b["knownChanges"] {
        Value::Null => None,
        Value::Array(xs) => {
            let mut out = vec![];
            for x in xs.iter().take(50) {
                let ok = |k: &str| {
                    x[k].as_str()
                        .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                };
                let (Some(f), Some(t)) = (ok("from"), ok("to").or(ok("from"))) else {
                    return Err(Error::Bad(
                        "Each known change needs a from and to date (YYYY-MM-DD)".into(),
                    ));
                };
                if t < f {
                    return Err(Error::Bad("A known change ends before it starts".into()));
                }
                out.push(json!({ "from": f.to_string(), "to": t.to_string(), "label": crate::toolkit::js::slice(x["label"].as_str().unwrap_or(""), 80) }));
            }
            Some(Value::Array(out))
        }
        _ => return Err(Error::Bad("Known changes are a list".into())),
    };
    let writer: Option<String> = match &b["writer"] {
        Value::Null => None,
        Value::String(s) if matches!(s.as_str(), "auto" | "claude" | "codex") => Some(s.clone()),
        _ => return Err(Error::Bad("Pick auto, Claude or Codex".into())),
    };
    sqlx::query(
        "insert into suggestion_prefs (company_id, updated_at) values ($1::uuid, now()) on conflict (company_id) do nothing",
    )
    .bind(co)
    .execute(&mut *c)
    .await?;
    sqlx::query(
        "update suggestion_prefs set weekends_off = coalesce($2, weekends_off), urgent_breaks = coalesce($3, urgent_breaks),
           paused_until = case when $4 then $5 else paused_until end, known_changes = coalesce($6, known_changes), writer = coalesce($7, writer), updated_at = now()
         where company_id = $1::uuid",
    )
    .bind(co)
    .bind(weekends)
    .bind(urgent)
    .bind(paused.is_some())
    .bind(paused.flatten())
    .bind(known)
    .bind(writer)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// `chief.pauseToday`: nothing until tomorrow's brief. Returns when it ends.
pub async fn pause_today(db: &PgPool, co: &str, now: DateTime<Utc>) -> R<DateTime<Utc>> {
    let until = pause_end(db, co, now).await?;
    prefs_set(db, co, &json!({ "pausedUntil": iso(until) })).await?;
    Ok(until)
}

/// When a pause from now ends: tomorrow's brief.
async fn pause_end(db: &PgPool, co: &str, now: DateTime<Utc>) -> R<DateTime<Utc>> {
    let tz = tz_of(db, co).await?;
    deliver::tomorrow_brief(db, co, &tz, now).await
}

/// The extra fields `chief.suggestionPrefs` shows.
pub fn prefs_more(p: &Prefs) -> Value {
    json!({
        "weekendsOff": p.weekends_off,
        "urgentBreaksThrough": p.urgent_breaks,
        "pausedUntil": p.paused_until.filter(|u| *u > Utc::now()).map(iso),
        "knownChanges": if p.known.is_array() { p.known.clone() } else { json!([]) },
        "writer": p.writer,
    })
}

// ---- the activity list and the measuring log ---------------------------------------------------------------------

/// `chief.activity`: what the agents checked lately, one line each.
pub async fn activity_view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let rows: Vec<(DateTime<Utc>, Value)> = sqlx::query_as(
        "select at, texts from suggest_activity where company_id = $1::uuid order by at desc, id desc limit 100",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|(at, t)| json!({ "at": iso(*at), "line": i18n::render(q.lang, t) }))
        .collect();
    let summary = json!({ "total": out.len() });
    let version = i64::from(hash_of(&json!([summary, out])));
    Ok(same_or(q.since, page(version, summary, out, &now_iso())))
}

/// Per kind over 90 days: shown, acted, dismissed, ignored (shown, nothing done in 3 days), expired, share acted on.
pub async fn stats(db: &PgPool, co: &str, now: DateTime<Utc>) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select kind, count(*) filter (where shown) as shown,
                count(*) filter (where outcome = 'acted') as acted,
                count(*) filter (where outcome = 'dismissed') as dismissed,
                count(*) filter (where outcome = 'expired') as expired,
                count(*) filter (where shown and outcome is null and at < $2 - interval '3 days') as ignored
           from suggest_log where company_id = $1::uuid and at > $2 - interval '90 days' and (why is null)
          group by kind order by kind",
    )
    .bind(co)
    .bind(now)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let shown: i64 = r.get("shown");
            let acted: i64 = r.get("acted");
            json!({
                "kind": r.get::<String, _>("kind"), "shown": shown, "acted": acted,
                "dismissed": r.get::<i64, _>("dismissed"), "ignored": r.get::<i64, _>("ignored"), "expired": r.get::<i64, _>("expired"),
                "actedShare": if shown > 0 { (acted as f64 / shown as f64 * 100.0).round() / 100.0 } else { 0.0 },
            })
        })
        .collect())
}
/// `chief.suggestStats`.
pub async fn stats_view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let kinds = stats(db, co, Utc::now()).await?;
    let summary = json!({ "kinds": kinds });
    let version = i64::from(hash_of(&summary));
    Ok(same_or(q.since, page(version, summary, kinds, &now_iso())))
}

/// Cards whose reason went away: their log rows say expired.
pub async fn log_expired(db: &PgPool, co: &str) -> R<()> {
    sqlx::query(
        "update suggest_log l set outcome = 'expired', outcome_at = now() from suggestions s
          where l.company_id = $1::uuid and s.company_id = l.company_id and s.id = l.suggestion_id and s.status = 'expired' and l.outcome is null and l.why is null",
    )
    .bind(co)
    .execute(db)
    .await?;
    Ok(())
}

// ---- the daily sweep and the Monday roll-up ------------------------------------------------------------------------

/// Once a day after the brief time: cards open over 14 days are parked; up to 5 left untouched for 12 hours go in the
/// next digest (only when the list changed since yesterday's). Also refreshes the 90-day counts on What I watch.
pub async fn sweep(w: &W<'_>, p: &Prefs) -> R<bool> {
    let (db, co, now) = (w.db, w.co, w.now);
    let today = day_of(&w.tz, now);
    if p.swept_on.is_some_and(|d| d >= today) {
        return Ok(false);
    }
    let at = super::coworker::brief_at(db, co).await?;
    let mins = at
        .split_once(':')
        .and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?));
    let lm = {
        let ms = now.timestamp_millis();
        (ms / 60_000 + super::schedules::offset_min(&w.tz, ms)).rem_euclid(1440)
    };
    if mins.is_some_and(|m| lm < m) || (mins.is_none() && lm < 9 * 60) {
        return Ok(false);
    }
    sqlx::query("update suggestion_prefs set swept_on = $2 where company_id = $1::uuid")
        .bind(co)
        .bind(today)
        .execute(db)
        .await?;
    // Parked: open for two weeks.
    sqlx::query(
        "update suggestions set status = 'expired', updated_at = $2 where company_id = $1::uuid and status = 'open' and created_at < $2 - interval '14 days'",
    )
    .bind(co)
    .bind(now)
    .execute(db)
    .await?;
    log_expired(db, co).await?;
    let hours = rules::threshold("chief.staleWork", &p.watchers).unwrap_or(12.0);
    let off = p.watchers["chief.staleWork"]["on"] == false
        || p.watchers["chief.staleWork"]["lane"] == "off"
        || p.muted.iter().any(|m| m == "chief.staleWork");
    let mut said = false;
    if !off {
        let stale: Vec<(String, Value, String)> = sqlx::query_as(
            "select id::text, coalesce(texts->'title', to_jsonb(title)), title from suggestions where company_id = $1::uuid and status = 'open'
               and created_at < $2 - make_interval(hours => $3::int) order by urgent desc, created_at limit 5",
        )
        .bind(co)
        .bind(now)
        .bind(hours as i32)
        .fetch_all(db)
        .await?;
        let ids: Vec<String> = stale.iter().map(|s| s.0.clone()).collect();
        let last: Option<Vec<String>> = sqlx::query_scalar(
            "select ids::text[] from suggest_inbox where company_id = $1::uuid and kind = 'chief.staleWork' order by at desc limit 1",
        )
        .bind(co)
        .fetch_optional(db)
        .await?;
        let mut sorted = ids.clone();
        sorted.sort();
        let same = last.is_some_and(|mut l| {
            l.sort();
            l == sorted
        });
        if !ids.is_empty() && !same {
            let text = msgn(
                ids.len() as i64,
                "{count} thing from earlier is still open.",
                "{count} things from earlier are still open.",
                &[],
            );
            let why = join(stale.iter().map(|s| s.1.clone()).collect(), " · ");
            deliver::notice(
                db,
                co,
                now,
                "chief.staleWork",
                &format!("stale:{today}"),
                Lane::Digest,
                text,
                why,
                None,
                &ids,
                true,
            )
            .await?;
            said = true;
        }
    }
    refresh_previews(db, co, now).await?;
    Ok(said)
}

/// On Mondays, after the brief is made: the slow trends of the week before, added to the brief.
pub async fn weekly(w: &W<'_>, p: &Prefs) -> R<bool> {
    let (db, co, now) = (w.db, w.co, w.now);
    let (_, _, _, wd) = super::schedules::local(&w.tz, now.timestamp_millis());
    let today = day_of(&w.tz, now);
    if wd != 1
        || p.weekly_on.is_some_and(|d| d >= today)
        || p.watchers["chief.weeklyTrends"]["on"] == false
    {
        return Ok(false);
    }
    let has_brief: bool = sqlx::query_scalar(
        "select exists (select 1 from suggestion_briefs where company_id = $1::uuid and day = $2)",
    )
    .bind(co)
    .bind(today)
    .fetch_one(db)
    .await?;
    if !has_brief {
        return Ok(false);
    }
    sqlx::query("update suggestion_prefs set weekly_on = $2 where company_id = $1::uuid")
        .bind(co)
        .bind(today)
        .execute(db)
        .await?;
    let mut lines: Vec<Value> = vec![];
    let end = rules::settled_end(today, 3);
    for (source, metric, label) in [
        ("search_console", "clicks", "Search clicks"),
        ("google_analytics", "key_events", "Sign-ups"),
    ] {
        let daily: Vec<(chrono::NaiveDate, f64)> = sqlx::query_as(
            "select day, value::float8 from wh.metrics_daily where company_id = $1::uuid and source = $2 and metric = $3 and dims_key = '' and day between $4 and $5",
        )
        .bind(co)
        .bind(source)
        .bind(metric)
        .bind(end - Duration::days(34))
        .bind(end)
        .fetch_all(db)
        .await?;
        if daily.len() < 21 {
            continue;
        }
        let wk = rules::weeks(&daily, end, 5);
        let Some(u) = rules::usual(&wk[1..]) else {
            continue;
        };
        lines.push(msg(
            "{what} last week: {now} (usually {usual}).",
            &[
                ("what", msg(label, &[])),
                ("now", rules::num(wk[0]).into()),
                ("usual", rules::num(u.median).into()),
            ],
        ));
    }
    let (won, lost): (i64, i64) = sqlx::query_as(
        "select count(*) filter (where won), count(*) filter (where not won) from wh.deals
          where company_id = $1::uuid and closed_at > $2 - interval '7 days' and closed_at <= $2",
    )
    .bind(co)
    .bind(now)
    .fetch_one(db)
    .await?;
    if won + lost > 0 {
        lines.push(msg(
            "Deals closed last week: {won} won, {lost} lost.",
            &[("won", won.into()), ("lost", lost.into())],
        ));
    }
    if lines.is_empty() {
        return Ok(false);
    }
    let lines = Value::Array(
        std::iter::once(msg("Slow trends from last week:", &[]))
            .chain(lines)
            .collect(),
    );
    sqlx::query(
        "update suggestion_briefs set texts = jsonb_set(texts, '{happened}', coalesce(texts->'happened', '[]'::jsonb) || $3::jsonb)
          where company_id = $1::uuid and day = $2",
    )
    .bind(co)
    .bind(today)
    .bind(lines)
    .execute(db)
    .await?;
    Ok(true)
}
