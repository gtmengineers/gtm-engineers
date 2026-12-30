//! Agents that feel like coworkers. On top of the
//! suggestion cards (`suggest`):
//! - **Fresh data:** free syncs on by default for every company in use (warehouse sources of connected tools, the
//!   free published-pages check). A paid weekly check (rank check, AI answers) is offered as a card with its monthly
//!   price; the yes turns its schedule on with a monthly cap.
//! - **Follow-ups:** acting on a card books a check-back; when it's due the same agent reads the data again and posts
//!   what came of it ("moved #14 → #8", "2 of 3 wrote back"), or "no change yet" with a next step.
//! - **Morning brief:** once a day, the first pass at or after the brief time (outside quiet hours): what happened since
//!   the last one, what needs you, what runs today.
//! - **Chat knows the cards:** each chat agent's prompt gets its open cards (Chief: everyone's, and the brief).
//!
//! Everything here reads only our own tables (the warehouse and the app's). Nothing calls a provider or an AI.
use super::suggest::{
    Card, W, agent_name, day_of, day_start, ev, mdm, money, open, quote, stage_msg, stage_rank,
};
use super::{Error, R, iso};
use crate::toolkit::js;
use chrono::{DateTime, Duration, Utc};
use gtm_core::i18n::{self, msg, msgn};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// Follow-up cards stay this long, then expire.
pub const FOLLOW_UP_DAYS: i64 = 3;
/// The morning brief's time when none is set.
pub const BRIEF_AT: &str = "09:00";

pub(crate) fn follow_kind(agent: &str) -> &'static str {
    match agent {
        "search" => "search.followUp",
        "outbound" => "outbound.followUp",
        "linkedin" => "linkedin.followUp",
        "newsletter" => "newsletter.followUp",
        "ads" => "ads.followUp",
        "chief" | "creatives" | "pr" => "chief.followUp",
        _ => "abm.followUp",
    }
}
pub(crate) fn agent_of(kind: &str) -> &'static str {
    match kind.split('.').next().unwrap_or("") {
        "search" => "search",
        "outbound" => "outbound",
        "linkedin" => "linkedin",
        "newsletter" => "newsletter",
        "ads" => "ads",
        "chief" => "chief",
        _ => "abm",
    }
}

// ---- fresh data ------------------------------------------------------------------------------------------------

/// Free schedules that start on for everyone (reading the company's own published pages costs nothing).
pub const FREE_SCHEDULES: &[&str] = &["search.page_check"];

/// Keep a company's data coming in for free: every connected tool's warehouse sync on (and booked), and the free
/// schedules on unless a person turned them off. Returns how many were switched on.
pub async fn fresh(db: &PgPool, co: &str) -> R<u64> {
    let before: i64 = sqlx::query_scalar(
        "select count(*) from wh.sources where company_id::text = $1 and enabled",
    )
    .bind(co)
    .fetch_one(db)
    .await?;
    crate::wh::link::sync_warehouse(db, co)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let after: i64 = sqlx::query_scalar(
        "select count(*) from wh.sources where company_id::text = $1 and enabled",
    )
    .bind(co)
    .fetch_one(db)
    .await?;
    // A row the schedule tick made (it has its first time); never one a person changed.
    let r = sqlx::query(
        "update schedules set enabled = true, updated_at = now() where company_id = $1 and key = any($2)
            and not enabled and updated_by is null and type is null and next_at is not null",
    )
    .bind(co)
    .bind(FREE_SCHEDULES)
    .execute(db)
    .await?;
    Ok((after - before).max(0) as u64 + r.rows_affected())
}

/// The company's own data key, the server's, or a saved data source: paid checks can run.
pub fn data_ready(co: &str) -> bool {
    std::env::var("TREG_TOKEN").is_ok_and(|v| !v.is_empty())
        || gtm_providers::has_saved_key(co)
        || gtm_providers::sources::source_ready(co, None)
}

/// A paid weekly check's price a month (cents, at least 1) and its cap (whole dollars, cents), from the same per-run
/// price its schedule card shows. None when there's nothing to check or no known price.
pub async fn monthly(db: &PgPool, co: &str, key: &str) -> R<Option<(i64, i64, usize)>> {
    let doc = crate::schedules::cards::search_doc(db, co).await;
    let n = crate::schedules::cards::units_for(&doc, key);
    if n == 0 {
        return Ok(None);
    }
    let run = crate::schedules::cards::run_usd(db, co, key).await;
    if run <= 0. {
        return Ok(None);
    }
    // Every Monday: 52 runs a year.
    let cents = ((run * 52. / 12. * 100.) - 1e-9).ceil().max(1.) as i64;
    // The cap: a quarter more than the usual month, in whole dollars (a fifth Monday or a dearer week still fits).
    let cap = ((cents as f64 * 1.25 / 100.).ceil().max(1.) * 100.) as i64;
    Ok(Some((cents, cap, n)))
}

/// "Check your rankings every Monday · about $0.87/month": for a company whose plan has keywords (questions) and
/// whose weekly check is off and was never turned off by a person.
pub async fn schedule_offers(w: &W<'_>) -> R<Vec<Card>> {
    let mut out = vec![];
    let guess = crate::market::guess_of(w.db, w.co).await;
    for key in ["search.rank_check", "search.ai_check"] {
        let row: Option<(bool, Option<String>)> = sqlx::query_as(
            "select enabled, updated_by from schedules where company_id = $1 and key = $2",
        )
        .bind(w.co)
        .bind(key)
        .fetch_optional(w.db)
        .await?;
        let ranks = key == "search.rank_check";
        // On, with more in the plan than the company said yes to: ask once, with the price of all of them.
        let mut checked = None;
        if row.as_ref().is_some_and(|r| r.0) {
            let doc = crate::schedules::cards::search_doc(w.db, w.co).await;
            let all = crate::schedules::cards::units_for(&doc, key);
            let now = crate::search::weekly::covered(w.db, w.co, ranks, all).await?;
            if now >= all {
                continue;
            }
            checked = Some(now);
        } else if row.as_ref().is_some_and(|r| r.1.is_some()) {
            continue;
        }
        let action = crate::schedules::cards::action_key_of(key).unwrap_or("");
        let ran_before: bool = sqlx::query_scalar(
            "select exists (select 1 from ledger where company_id::text = $1 and action_key = $2 and status = 'settled')",
        )
        .bind(w.co)
        .bind(action)
        .fetch_one(w.db)
        .await?;
        if !ran_before && !data_ready(w.co) {
            continue;
        }
        let Some((cents, cap, n)) = monthly(w.db, w.co, key).await? else {
            continue;
        };
        let price = Value::from(money(cents));
        let capm = Value::from(money(cap));
        let (title, why, label, done) = if ranks {
            (
                msg(
                    "Check your rankings every Monday · about {price}/month",
                    &[("price", price.clone())],
                ),
                msgn(
                    n as i64,
                    "{count} keyword from your plan, checked on Google every Monday. It stops for the month at {cap}; change it any time in Schedules.",
                    "{count} keywords from your plan, checked on Google every Monday. It stops for the month at {cap}; change it any time in Schedules.",
                    &[("cap", capm.clone())],
                ),
                msg("Turn on the weekly rank check", &[]),
                msg(
                    "Rank check is on: every Monday, up to {cap} a month",
                    &[("cap", capm.clone())],
                ),
            )
        } else {
            (
                msg(
                    "Check AI answers every Monday · about {price}/month",
                    &[("price", price.clone())],
                ),
                msgn(
                    n as i64,
                    "{count} question asked to ChatGPT, Gemini and Google's AI Overview every Monday, to see who gets named. It stops for the month at {cap}; change it any time in Schedules.",
                    "{count} questions asked to ChatGPT, Gemini and Google's AI Overview every Monday, to see who gets named. It stops for the month at {cap}; change it any time in Schedules.",
                    &[("cap", capm.clone())],
                ),
                msg("Turn on the weekly AI answers check", &[]),
                msg(
                    "AI answers check is on: every Monday, up to {cap} a month",
                    &[("cap", capm.clone())],
                ),
            )
        };
        let (title, why, label, done) = match checked {
            None => (title, why, label, done),
            Some(now) => {
                let both = [
                    ("now", Value::from(now)),
                    ("all", Value::from(n)),
                    ("price", price.clone()),
                    ("cap", capm.clone()),
                ];
                if ranks {
                    (
                        msg(
                            "Check all {all} keywords every Monday · about {price}/month",
                            &both,
                        ),
                        msg(
                            "{now} of {all} are checked now; the rest wait for your yes. It stops for the month at {cap}; change it any time in Schedules.",
                            &both,
                        ),
                        msg("Check all {all} keywords", &both),
                        msg(
                            "All {all} keywords are checked from the next run, up to {cap} a month",
                            &both,
                        ),
                    )
                } else {
                    (
                        msg(
                            "Ask all {all} questions every Monday · about {price}/month",
                            &both,
                        ),
                        msg(
                            "{now} of {all} are asked now; the rest wait for your yes. It stops for the month at {cap}; change it any time in Schedules.",
                            &both,
                        ),
                        msg("Ask all {all} questions", &both),
                        msg(
                            "All {all} questions are asked from the next run, up to {cap} a month",
                            &both,
                        ),
                    )
                }
            }
        };
        let mut run = json!({ "key": key, "cap": cap });
        if checked.is_some() {
            run["all"] = json!(crate::schedules::cards::weekly_most(n));
        }
        out.push(Card {
            agent: "search",
            kind: if ranks {
                "search.weeklyRanks"
            } else {
                "search.weeklyAi"
            },
            subject: format!("schedule:{key}{}", if checked.is_some() { ":all" } else { "" }),
            name: String::new(),
            title,
            why: why.clone(),
            // A country we only guessed is named before the first paid check uses it.
            source: match &guess {
                Some(c) => msg(
                    "from your plan, on Google in {country} (our guess)",
                    &[("country", Value::from(c.as_str()))],
                ),
                None => msg("from your plan", &[]),
            },
            action: json!({ "label": label, "run": { "schedule": run }, "done": done }),
            paid: Some(json!({ "cents": cents, "label": msg("about {price}/month", &[("price", price)]), "monthly": true, "cap": cap })),
            urgent: false,
            evidence: vec![ev("search", &why, Some(w.now))],
        });
    }
    Ok(out)
}

/// The yes on a schedule card: its schedule on, with the monthly cap (`all`: and up to this many keywords or questions).
pub async fn turn_on(
    db: &PgPool,
    co: &str,
    key: &str,
    cap_cents: i64,
    all: Option<u64>,
    who: &str,
) -> R<()> {
    crate::schedules::cards::update(
        db,
        co,
        key,
        &json!({ "enabled": true, "capUsd": cap_cents as f64 / 100., "checkAll": all }),
        who,
        false,
    )
    .await
    .map_err(|e| match e {
        crate::schedules::cards::Error::Say(s) => Error::Bad(s),
        crate::schedules::cards::Error::Db(d) => Error::Db(d),
    })?;
    Ok(())
}

// ---- follow-ups ------------------------------------------------------------------------------------------------

/// What to look at again for a card acted on: (metric, where it stood, days until the check-back).
async fn plan_check(
    db: &PgPool,
    co: &str,
    kind: &str,
    subject: &str,
    action: &Value,
) -> R<Option<(&'static str, Value, i64)>> {
    let params = &action["open"]["params"];
    let account_by_domain = |d: String| async move {
        sqlx::query_as::<_, (String, String, String)>(
            "select id, name, stage from abm_accounts where company_id::text = $1 and lower(domain) = $2 and excluded is null limit 1",
        )
        .bind(co)
        .bind(d)
        .fetch_optional(db)
        .await
    };
    Ok(match kind {
        "search.rankDrop" | "search.nearPage1" => {
            let kw = params["keyword"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| subject.trim_start_matches("query:").to_owned());
            let r: Option<(Option<i32>, i32, Option<String>)> = sqlx::query_as(
                "select pos, depth, url from rank_checks where company_id::text = $1 and lower(keyword) = lower($2) order by checked_at desc limit 1",
            )
            .bind(co)
            .bind(&kw)
            .fetch_optional(db)
            .await?;
            r.map(|(pos, depth, url)| {
                (
                    "rank",
                    json!({ "keyword": kw, "pos": pos, "depth": depth, "url": url }),
                    7,
                )
            })
        }
        "outbound.replyWaiting" => {
            let (like, org) = match subject.split_once(':') {
                Some(("account", d)) => (format!("%@{d}"), d.to_owned()),
                Some((_, e)) => (e.to_lowercase(), e.to_owned()),
                None => return Ok(None),
            };
            let rows: Vec<(String, Option<String>)> = sqlx::query_as(
                "select distinct on (lower(email)) lower(email), company from outbound_replies
                  where workspace_id::text = $1 and lower(email) like $2 and received_at > now() - interval '30 days'
                  order by lower(email), received_at desc",
            )
            .bind(co)
            .bind(&like)
            .fetch_all(db)
            .await?;
            if rows.is_empty() {
                None
            } else {
                let org = rows
                    .iter()
                    .find_map(|r| r.1.clone().filter(|c| !c.trim().is_empty()))
                    .unwrap_or(org);
                let emails: Vec<String> = rows.into_iter().map(|r| r.0).collect();
                Some(("replies", json!({ "emails": emails, "org": org }), 3))
            }
        }
        "outbound.underPlan" => {
            let id = subject.trim_start_matches("campaign:").to_owned();
            let r: Option<(String, i64)> = sqlx::query_as(
                "select c.name, (select count(*) from outbound_events e where e.workspace_id = c.workspace_id and e.campaign_id = c.external_id
                          and e.kind = 'sent' and e.at > now() - interval '1 day') from outbound_campaigns c
                  where c.workspace_id::text = $1 and c.external_id = $2",
            )
            .bind(co)
            .bind(&id)
            .fetch_optional(db)
            .await?;
            r.map(|(name, sent)| {
                (
                    "sending",
                    json!({ "campaign": id, "name": name, "sent": sent }),
                    3,
                )
            })
        }
        "abm.noTouch" | "abm.pricingVisits" | "abm.stageUp" => {
            let d = subject.trim_start_matches("account:").to_lowercase();
            account_by_domain(d).await?.map(|(id, name, stage)| {
                let metric = if kind == "abm.noTouch" {
                    "touch"
                } else {
                    "stage"
                };
                (
                    metric,
                    json!({ "account": id, "name": name, "stage": stage }),
                    7,
                )
            })
        }
        "abm.findEmails" | "abm.emailSetup" => {
            let d = subject.trim_start_matches("account:").to_lowercase();
            let Some((id, name, _)) = account_by_domain(d).await? else {
                return Ok(None);
            };
            let people: Vec<String> = match action["run"]["input"]["abmPeople"].as_array() {
                Some(a) => a.iter().map(js::string).collect(),
                None => super::suggest::missing_emails(db, co, &id)
                    .await?
                    .into_iter()
                    .map(|p| p.0)
                    .collect(),
            };
            (!people.is_empty()).then(|| {
                (
                    "emails",
                    json!({ "account": id, "name": name, "people": people }),
                    3,
                )
            })
        }
        "linkedin.nothingScheduled" => Some(("posts", json!({}), 7)),
        "search.weeklyRanks" | "search.weeklyAi" => {
            let key = action["run"]["schedule"]["key"].as_str().unwrap_or("");
            (!key.is_empty()).then(|| ("schedule", json!({ "key": key }), 8))
        }
        _ => None,
    })
}

/// A card was acted on (Done, Spend, a run): book its check-back (and one for each agent's card inside a Chief card).
pub async fn check_back(db: &PgPool, co: &str, id: &str) -> R<()> {
    let rows = sqlx::query(
        "select id::text as id, agent, kind, subject_key, action, acted_at from suggestions
          where company_id = $1::uuid and (id = $2::uuid or folded_into = $2::uuid) and status = 'done'",
    )
    .bind(co)
    .bind(id)
    .fetch_all(db)
    .await?;
    for r in rows {
        let kind: String = r.get("kind");
        let subject: String = r.get("subject_key");
        let action: Value = r.get("action");
        let Some((metric, base, days)) = plan_check(db, co, &kind, &subject, &action).await? else {
            continue;
        };
        let acted: DateTime<Utc> = r
            .get::<Option<DateTime<Utc>>, _>("acted_at")
            .unwrap_or_else(Utc::now);
        sqlx::query(
            "insert into suggestion_checks (company_id, suggestion_id, agent, kind, subject_key, metric, baseline, acted_at, due_at)
             values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9)
             on conflict (suggestion_id) do update set status = 'waiting', baseline = excluded.baseline, acted_at = excluded.acted_at,
               due_at = excluded.due_at, tries = 0, outcome_id = null, updated_at = now()",
        )
        .bind(co)
        .bind(r.get::<String, _>("id"))
        .bind(r.get::<String, _>("agent"))
        .bind(&kind)
        .bind(&subject)
        .bind(metric)
        .bind(&base)
        .bind(acted)
        .bind(acted + Duration::days(days))
        .execute(db)
        .await?;
    }
    Ok(())
}

/// Undo: the check-back goes too.
pub async fn drop_check(db: &PgPool, co: &str, id: &str) -> R<()> {
    sqlx::query(
        "update suggestion_checks set status = 'dropped', updated_at = now()
          where company_id = $1::uuid and status = 'waiting'
            and suggestion_id in (select s.id from suggestions s where s.company_id = $1::uuid and (s.id = $2::uuid or s.folded_into = $2::uuid))",
    )
    .bind(co)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

enum Seen {
    /// Post this card.
    Card(Box<Card>),
    /// Nothing new to read yet: look again a week later (twice at most).
    Later,
    /// Nothing worth saying.
    Drop,
}

/// (email, answered, last reply)
type Answered = (String, Option<DateTime<Utc>>, Option<DateTime<Utc>>);
/// (last run, status, note)
type LastRun = (Option<DateTime<Utc>>, Option<String>, Option<String>);

/// Due check-backs: the same agent reads the data again and posts what came of it. Returns how many cards it posted.
pub async fn follow_ups(w: &W<'_>, muted: &[String]) -> R<usize> {
    let rows = sqlx::query(
        "select id::text as id, agent, kind, subject_key, metric, baseline, acted_at, tries from suggestion_checks
          where company_id = $1::uuid and status = 'waiting' and due_at <= $2 order by due_at limit 50",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let day = day_of(&w.tz, w.now);
    let mut posted = 0;
    for r in rows {
        let id: String = r.get("id");
        let metric: String = r.get("metric");
        let base: Value = r.get("baseline");
        let acted: DateTime<Utc> = r.get("acted_at");
        let tries: i16 = r.get("tries");
        let kind: String = r.get("kind");
        let seen = match metric.as_str() {
            "rank" => rank_outcome(w, &base, acted).await?,
            "replies" => replies_outcome(w, &base, acted).await?,
            "sending" => sending_outcome(w, &base).await?,
            "touch" => touch_outcome(w, &base, acted).await?,
            "stage" => stage_outcome(w, &base).await?,
            "emails" => emails_outcome(w, &base).await?,
            "posts" => posts_outcome(w, acted).await?,
            "schedule" => schedule_outcome(w, &base, acted).await?,
            "recheck" => {
                let subject: String = r.get("subject_key");
                recheck_outcome(w, &kind, &subject, acted).await?
            }
            _ => Seen::Drop,
        };
        let seen = match seen {
            Seen::Card(mut c) => {
                c.subject = format!("check:{id}");
                c.kind = follow_kind(agent_of(&kind));
                c.agent = agent_of(&kind);
                for e in &mut c.evidence {
                    e["agent"] = json!(c.agent);
                }
                if muted.iter().any(|m| m == c.kind) {
                    Seen::Drop
                } else {
                    Seen::Card(c)
                }
            }
            x => x,
        };
        match seen {
            Seen::Card(c) => {
                let out = super::suggest::upsert(w.db, w.co, &c, day, w.now, None).await?;
                posted += usize::from(out.is_some());
                sqlx::query("update suggestion_checks set status = 'reported', outcome_id = $2::uuid, updated_at = now() where id = $1::uuid")
                    .bind(&id)
                    .bind(out)
                    .execute(w.db)
                    .await?;
            }
            Seen::Later if tries < 2 => {
                sqlx::query("update suggestion_checks set tries = tries + 1, due_at = $2, updated_at = now() where id = $1::uuid")
                    .bind(&id)
                    .bind(w.now + Duration::days(7))
                    .execute(w.db)
                    .await?;
            }
            _ => {
                sqlx::query("update suggestion_checks set status = 'dropped', updated_at = now() where id = $1::uuid")
                    .bind(&id)
                    .execute(w.db)
                    .await?;
            }
        }
    }
    Ok(posted)
}

/// "Already done", 14 days on: did the same thing come back since?
async fn recheck_outcome(w: &W<'_>, kind: &str, subject: &str, acted: DateTime<Utc>) -> R<Seen> {
    let back: Option<(String, DateTime<Utc>)> = sqlx::query_as(
        "select title, created_at from suggestions where company_id = $1::uuid and kind = $2 and subject_key = $3
          and created_at > $4 + interval '1 day' and created_at <= $5 and status <> 'expired' order by created_at desc limit 1",
    )
    .bind(w.co)
    .bind(kind)
    .bind(subject)
    .bind(acted)
    .bind(w.now)
    .fetch_optional(w.db)
    .await?;
    let what = super::suggest_rules::meta(kind).map_or(kind, |m| m.title);
    Ok(match back {
        Some((title, at)) => outcome(
            msg(
                "Still there after you handled it: {title}",
                &[("title", title.into())],
            ),
            msg(
                "You marked it done on {date}; it came back {back}.",
                &[("date", mdm(&w.tz, acted)), ("back", mdm(&w.tz, at))],
            ),
            open(msg("Look again", &[]), agent_of(kind), "", json!({})),
            w.now,
        ),
        None => outcome(
            msg(
                "Since you handled it on {date}, it hasn't come back.",
                &[("date", mdm(&w.tz, acted))],
            ),
            msg("I kept watching: {what}.", &[("what", what.into())]),
            open(msg("See it", &[]), agent_of(kind), "", json!({})),
            w.now,
        ),
    })
}

fn outcome(title: Value, why: Value, action: Value, at: DateTime<Utc>) -> Seen {
    Seen::Card(Box::new(Card {
        agent: "abm",
        kind: "abm.followUp",
        subject: String::new(),
        name: String::new(),
        title,
        why: why.clone(),
        source: msg("checking back", &[]),
        action,
        paid: None,
        urgent: false,
        evidence: vec![ev("chief", &why, Some(at))],
    }))
}

async fn rank_outcome(w: &W<'_>, base: &Value, acted: DateTime<Utc>) -> R<Seen> {
    let kw = js::string(&base["keyword"]);
    let r: Option<(Option<i32>, i32, DateTime<Utc>)> = sqlx::query_as(
        "select pos, depth, checked_at from rank_checks where company_id::text = $1 and lower(keyword) = lower($2) and checked_at > $3
          order by checked_at desc limit 1",
    )
    .bind(w.co)
    .bind(&kw)
    .bind(acted)
    .fetch_optional(w.db)
    .await?;
    let Some((pos, depth, at)) = r else {
        return Ok(Seen::Later);
    };
    let was = base["pos"].as_i64();
    let place = |p: Option<i64>, d: i64| match p {
        Some(x) => Value::from(format!("#{x}")),
        None => msg("out of the top {depth}", &[("depth", d.into())]),
    };
    let depth = i64::from(depth);
    let now = pos.map(i64::from);
    let better = match (was, now) {
        (Some(a), Some(b)) => b < a,
        (None, Some(_)) => true,
        _ => false,
    };
    let q = Value::from(quote(&kw, 60));
    let vars = [
        ("query", q),
        ("from", place(was, base["depth"].as_i64().unwrap_or(depth))),
        ("to", place(now, depth)),
        ("date", mdm(&w.tz, acted)),
        ("checked", mdm(&w.tz, at)),
    ];
    Ok(if better {
        outcome(
            msg(
                "{query} moved from {from} to {to} since you acted on {date}.",
                &vars,
            ),
            msg("Rank check on {checked}: {to}. Before: {from}.", &vars),
            open(
                msg("See the ranking", &[]),
                "search",
                "rankings",
                json!({ "keyword": kw }),
            ),
            at,
        )
    } else {
        outcome(
            msg(
                "No change yet: {query} is at {to} (was {from}). Want to try another refresh?",
                &vars,
            ),
            msg(
                "Rank check on {checked}: {to}. Before you acted on {date}: {from}. Rankings can take a few weeks; links from your other pages can help.",
                &vars,
            ),
            open(
                msg("Plan a refresh", &[]),
                "search",
                "pages",
                json!({ "keyword": kw, "url": base["url"] }),
            ),
            at,
        )
    })
}

async fn replies_outcome(w: &W<'_>, base: &Value, acted: DateTime<Utc>) -> R<Seen> {
    let emails: Vec<String> = base["emails"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js::string)
        .collect();
    let org = js::string(&base["org"]);
    // Who we answered (since the card), and who of them wrote back after our answer.
    let rows: Vec<Answered> = sqlx::query_as(
        "select lower(email), max(answered_at), max(received_at) from outbound_replies
          where workspace_id::text = $1 and lower(email) = any($2) group by 1",
    )
    .bind(w.co)
    .bind(&emails)
    .fetch_all(w.db)
    .await?;
    let answered: Vec<&Answered> = rows
        .iter()
        .filter(|r| r.1.is_some_and(|a| a >= acted - Duration::hours(1)))
        .collect();
    if answered.is_empty() {
        // Not answered yet: the reply card itself keeps saying so.
        return Ok(Seen::Drop);
    }
    let back = answered
        .iter()
        .filter(|r| r.2.is_some_and(|got| r.1.is_some_and(|a| got > a)))
        .count() as i64;
    let m = answered.len() as i64;
    let first = answered.iter().filter_map(|r| r.1).min().unwrap_or(acted);
    let vars = [
        ("org", Value::from(org)),
        ("back", back.into()),
        ("date", mdm(&w.tz, first)),
    ];
    let go = |label: Value| open(label, "outbound", "replies", json!({}));
    Ok(if back > 0 {
        outcome(
            msgn(
                m,
                "{back} of {count} person at {org} wrote back since you answered.",
                "{back} of {count} people at {org} wrote back since you answered.",
                &vars,
            ),
            msg(
                "You answered on {date}. Their new replies are in your inbox.",
                &vars,
            ),
            go(msg("Read the replies", &[])),
            w.now,
        )
    } else {
        outcome(
            msg(
                "No reply yet from {org} since you answered on {date}. A short follow-up often helps.",
                &vars,
            ),
            msgn(
                m,
                "You answered {count} person on {date}; nothing back so far.",
                "You answered {count} people on {date}; nothing back so far.",
                &vars,
            ),
            go(msg("Write a follow-up", &[])),
            w.now,
        )
    })
}

async fn sending_outcome(w: &W<'_>, base: &Value) -> R<Seen> {
    let id = js::string(&base["campaign"]);
    let sent: i64 = sqlx::query_scalar(
        "select count(*) from outbound_events where workspace_id::text = $1 and campaign_id = $2 and kind = 'sent' and at > $3 - interval '1 day' and at <= $3",
    )
    .bind(w.co)
    .bind(&id)
    .bind(w.now)
    .fetch_one(w.db)
    .await?;
    let before = base["sent"].as_i64().unwrap_or(0);
    let vars = [
        (
            "campaign",
            Value::from(quote(&js::string(&base["name"]), 50)),
        ),
        ("sent", sent.into()),
        ("before", before.into()),
    ];
    let go = |label: Value| open(label, "outbound", "campaigns", json!({ "campaign": id }));
    Ok(if sent > before {
        outcome(
            msg(
                "{campaign} is sending more: {sent} in the last day, up from {before}.",
                &vars,
            ),
            msg(
                "Sent in the last 24 hours: {sent}. When you looked: {before} a day.",
                &vars,
            ),
            go(msg("See the campaign", &[])),
            w.now,
        )
    } else {
        outcome(
            msg(
                "{campaign} still sent only {sent} in the last day (was {before}). Want to add people or check its mailboxes?",
                &vars,
            ),
            msg(
                "Sent in the last 24 hours: {sent}. When you looked: {before} a day. It may be short of people to email, or a mailbox is paused.",
                &vars,
            ),
            go(msg("See the campaign", &[])),
            w.now,
        )
    })
}

async fn touch_outcome(w: &W<'_>, base: &Value, acted: DateTime<Utc>) -> R<Seen> {
    let id = js::string(&base["account"]);
    let r: Option<(String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "select a.stage,
                greatest((select max(coalesce(x.sent_at, x.done_at)) from abm_actions x where x.company_id = a.company_id and x.account_id = a.id and x.status in ('sent', 'done')),
                         (select max(t.due_at) from abm_program_touches t join abm_people p on p.company_id = t.company_id and p.id = t.person_id
                           where t.company_id = a.company_id and p.account_id = a.id and t.status in ('sent', 'done')))
           from abm_accounts a where a.company_id::text = $1 and a.id = $2",
    )
    .bind(w.co)
    .bind(&id)
    .fetch_optional(w.db)
    .await?;
    let Some((stage, touch)) = r else {
        return Ok(Seen::Drop);
    };
    let name = js::string(&base["name"]);
    let go = |label: Value| open(label, "abm", "account", json!({ "id": id }));
    Ok(match touch.filter(|t| *t >= acted - Duration::hours(1)) {
        Some(t) => {
            let vars = [
                ("name", Value::from(name)),
                ("date", mdm(&w.tz, t)),
                ("stage", stage_msg(&stage)),
            ];
            outcome(
                msg("You reached {name} on {date}. It's {stage} now.", &vars),
                msg("Last touch: {date}. Stage today: {stage}.", &vars),
                go(msg("Open the account", &[])),
                t,
            )
        }
        None => {
            let vars = [
                ("name", Value::from(name)),
                ("date", mdm(&w.tz, acted)),
                ("stage", stage_msg(&stage)),
            ];
            outcome(
                msg(
                    "Nobody has reached {name} since {date}. Want to plan a touch?",
                    &vars,
                ),
                msg(
                    "No email, task or touch since {date}. Stage today: {stage}.",
                    &vars,
                ),
                go(msg("Plan a touch", &[])),
                w.now,
            )
        }
    })
}

async fn stage_outcome(w: &W<'_>, base: &Value) -> R<Seen> {
    let id = js::string(&base["account"]);
    let stage: Option<String> = sqlx::query_scalar(
        "select stage from abm_accounts where company_id::text = $1 and id = $2",
    )
    .bind(w.co)
    .bind(&id)
    .fetch_optional(w.db)
    .await?;
    let was = js::string(&base["stage"]);
    // Only good news here: an account that stayed where it was gets its own cards from the watchers.
    Ok(match stage.filter(|s| stage_rank(s) > stage_rank(&was)) {
        Some(s) => {
            let vars = [
                ("name", Value::from(js::string(&base["name"]))),
                ("from", stage_msg(&was)),
                ("to", stage_msg(&s)),
            ];
            outcome(
                msg("{name} moved from {from} to {to} since you looked.", &vars),
                msg("Stage then: {from}. Stage today: {to}.", &vars),
                open(
                    msg("Open the account", &[]),
                    "abm",
                    "account",
                    json!({ "id": id }),
                ),
                w.now,
            )
        }
        None => Seen::Drop,
    })
}

async fn emails_outcome(w: &W<'_>, base: &Value) -> R<Seen> {
    let id = js::string(&base["account"]);
    let want: Vec<String> = base["people"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js::string)
        .collect();
    let still = super::suggest::missing_emails(w.db, w.co, &id)
        .await?
        .into_iter()
        .filter(|p| want.contains(&p.0))
        .count() as i64;
    let n = want.len() as i64;
    let found = n - still;
    let vars = [
        ("name", Value::from(js::string(&base["name"]))),
        ("found", found.into()),
    ];
    let go = |label: Value| open(label, "abm", "account", json!({ "id": id }));
    Ok(if found > 0 {
        outcome(
            msgn(
                n,
                "Found {found} of {count} email at {name}. They're ready to reach.",
                "Found {found} of {count} emails at {name}. They're ready to reach.",
                &vars,
            ),
            msgn(
                still,
                "{count} person still has no email.",
                "{count} people still have no email.",
                &vars,
            ),
            go(msg("Open the account", &[])),
            w.now,
        )
    } else {
        outcome(
            msgn(
                n,
                "Still no email for {count} person at {name}.",
                "Still no email for {count} people at {name}.",
                &vars,
            ),
            msg(
                "Nothing new came back for them. Their names and titles can still go into a LinkedIn touch.",
                &vars,
            ),
            go(msg("Open the account", &[])),
            w.now,
        )
    })
}

async fn posts_outcome(w: &W<'_>, acted: DateTime<Utc>) -> R<Seen> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id::text = $1 and key = 'gtm'",
    )
    .bind(w.co)
    .fetch_optional(w.db)
    .await?;
    let at_of = |v: &Value| {
        js::parse_date(&js::string(v)).and_then(|t| DateTime::from_timestamp_millis(t as i64))
    };
    let cal: Vec<Value> = doc
        .as_ref()
        .and_then(|d| d["social"]["posts"].as_array().cloned())
        .unwrap_or_default();
    let mut n = cal
        .iter()
        .filter(|p| match p["state"].as_str() {
            Some("scheduled") => at_of(&p["slot"]).is_some_and(|t| t > w.now),
            Some("posted") => at_of(&p["postedAt"])
                .or_else(|| at_of(&p["slot"]))
                .is_some_and(|t| t >= acted),
            _ => false,
        })
        .count() as i64;
    n += super::records::of_kind(w.db, w.co, "linkedin.WEEK")
        .await?
        .iter()
        .filter(|r| r.doc["value"]["status"].as_str() == Some("Scheduled"))
        .count() as i64;
    let go = |label: Value| open(label, "linkedin", "plan", json!({}));
    Ok(if n > 0 {
        outcome(
            msgn(
                n,
                "{count} LinkedIn post is out or lined up since you planned on {date}.",
                "{count} LinkedIn posts are out or lined up since you planned on {date}.",
                &[("date", mdm(&w.tz, acted))],
            ),
            msg("From your post calendar.", &[]),
            go(msg("See the calendar", &[])),
            w.now,
        )
    } else {
        outcome(
            msg(
                "Still nothing on the LinkedIn calendar. Want to plan next week?",
                &[],
            ),
            msg(
                "No post went out or got scheduled since {date}.",
                &[("date", mdm(&w.tz, acted))],
            ),
            go(msg("Plan next week", &[])),
            w.now,
        )
    })
}

async fn schedule_outcome(w: &W<'_>, base: &Value, acted: DateTime<Utc>) -> R<Seen> {
    let key = js::string(&base["key"]);
    let r: Option<LastRun> = sqlx::query_as(
        "select last_at, last_status, last_note from schedules where company_id = $1 and key = $2",
    )
    .bind(w.co)
    .bind(&key)
    .fetch_optional(w.db)
    .await?;
    let Some((Some(at), Some(st), note)) = r else {
        return Ok(Seen::Later);
    };
    if at < acted {
        return Ok(Seen::Later);
    }
    let ranks = key == "search.rank_check";
    let note = note.unwrap_or_default();
    let title = match (st.as_str(), ranks) {
        ("done", true) => msg(
            "Your first weekly rank check ran on {date}.",
            &[("date", mdm(&w.tz, at))],
        ),
        ("done", false) => msg(
            "Your first weekly AI answers check ran on {date}.",
            &[("date", mdm(&w.tz, at))],
        ),
        _ => msg(
            "The weekly check on {date} didn't finish. It tries again next Monday.",
            &[("date", mdm(&w.tz, at))],
        ),
    };
    let why: Value = if note.is_empty() {
        msg("From Schedules.", &[])
    } else {
        Value::from(note)
    };
    Ok(outcome(
        title,
        why,
        if ranks {
            open(
                msg("See the rankings", &[]),
                "search",
                "rankings",
                json!({}),
            )
        } else {
            open(msg("See AI answers", &[]), "search", "ai", json!({}))
        },
        at,
    ))
}

// ---- the morning brief -----------------------------------------------------------------------------------------

/// The brief time ('HH:MM', 'off'), as set (null → the default).
pub async fn brief_at(db: &PgPool, co: &str) -> R<String> {
    let at: Option<String> =
        sqlx::query_scalar("select brief_at from suggestion_prefs where company_id = $1::uuid")
            .bind(co)
            .fetch_optional(db)
            .await?
            .flatten();
    Ok(at.unwrap_or_else(|| BRIEF_AT.into()))
}
fn minutes(at: &str) -> Option<i64> {
    let (h, m) = at.split_once(':')?;
    Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
}
/// Local minutes since midnight at `t`.
fn local_min(tz: &str, t: DateTime<Utc>) -> i64 {
    let ms = t.timestamp_millis();
    (ms / 60_000 + super::schedules::offset_min(tz, ms)).rem_euclid(1440)
}
/// Inside quiet hours at `t`.
pub fn is_quiet(tz: &str, t: DateTime<Utc>, from: Option<i16>, to: Option<i16>) -> bool {
    let h = (local_min(tz, t) / 60) as i16;
    match (from, to) {
        (Some(f), Some(t)) if f <= t => h >= f && h < t,
        (Some(f), Some(t)) => h >= f || h < t,
        _ => false,
    }
}
/// "14:30" local.
fn hhmm(tz: &str, t: DateTime<Utc>) -> String {
    let m = local_min(tz, t);
    let (h, half) = (m / 60, if m < 720 { "AM" } else { "PM" });
    format!("{}:{:02} {half}", (h + 11) % 12 + 1, m % 60)
}

/// A schedule's name in the brief.
fn schedule_name(key: &str, title: Option<String>) -> Value {
    match key {
        "search.rank_check" => msg("Rank check", &[]),
        "search.ai_check" => msg("AI answers check", &[]),
        "search.page_check" => msg("Published pages check", &[]),
        "search.competitor_refresh" => msg("Competitor data refresh", &[]),
        "search.new_fill" => msg("Read competitors you added", &[]),
        "workspace.site_reread" => msg("Website re-read", &[]),
        "competitors.watch_daily" => msg("Competitor change checks", &[]),
        "competitors.people_posts" => msg("Competitor people's LinkedIn posts", &[]),
        "social.trending" => msg("Trending posts", &[]),
        k if k.starts_with("competitors.ads_") => {
            let p = match &k["competitors.ads_".len()..] {
                "linkedin" => "LinkedIn",
                "google" => "Google",
                "meta" => "Meta",
                "tiktok" => "TikTok",
                x => x,
            };
            msg("{platform} ads check", &[("platform", p.into())])
        }
        k => Value::from(title.unwrap_or_else(|| k.to_owned())),
    }
}

/// Make today's brief if it's time: the first pass at or after the brief time, outside quiet hours, once a day.
/// Returns whether one was made.
pub async fn brief(w: &W<'_>, quiet: (Option<i16>, Option<i16>), muted: &[String]) -> R<bool> {
    let at = brief_at(w.db, w.co).await?;
    let Some(when) = minutes(&at) else {
        return Ok(false);
    };
    if local_min(&w.tz, w.now) < when || is_quiet(&w.tz, w.now, quiet.0, quiet.1) {
        return Ok(false);
    }
    let day = day_of(&w.tz, w.now);
    let last: Option<(chrono::NaiveDate, DateTime<Utc>)> = sqlx::query_as(
        "select day, made_at from suggestion_briefs where company_id = $1::uuid order by day desc limit 1",
    )
    .bind(w.co)
    .fetch_optional(w.db)
    .await?;
    if last.as_ref().is_some_and(|l| l.0 >= day) {
        return Ok(false);
    }
    let first = last.is_none();
    let since = last
        .map(|l| l.1)
        .filter(|t| w.now - *t < Duration::days(7))
        .unwrap_or(w.now - Duration::days(1));
    let mut texts = brief_texts(w, since, muted).await?;
    // The very first brief has no "last brief" to compare with.
    if first
        && let Some(h) = texts["happened"].as_array_mut()
        && h.len() == 1
        && h[0]["t"] == QUIET
    {
        h[0] = msg(
            "Your first brief. Each morning I'll put here what changed, what needs you and what runs today.",
            &[],
        );
        // Nothing in it yet: small screens leave it out.
        texts["quiet"] = json!(true);
    }
    let r = sqlx::query(
        "insert into suggestion_briefs (company_id, day, made_at, since, texts) values ($1::uuid, $2, $3, $4, $5) on conflict do nothing",
    )
    .bind(w.co)
    .bind(day)
    .bind(w.now)
    .bind(since)
    .bind(&texts)
    .execute(w.db)
    .await?;
    Ok(r.rows_affected() > 0)
}

async fn brief_texts(w: &W<'_>, since: DateTime<Utc>, muted: &[String]) -> R<Value> {
    let (db, co, now) = (w.db, w.co, w.now);
    let mut happened: Vec<Value> = vec![];
    // Replies.
    let intents: Vec<Option<String>> = sqlx::query_scalar(
        "select intent from outbound_replies where workspace_id::text = $1 and received_at > $2 and received_at <= $3",
    )
    .bind(co)
    .bind(since)
    .bind(now)
    .fetch_all(db)
    .await?;
    if !intents.is_empty() {
        let n = intents.len() as i64;
        let hot = intents
            .iter()
            .filter(|i| i.as_deref().is_some_and(crate::outbound::replies::is_hot))
            .count() as i64;
        happened.push(if hot > 0 {
            msgn(
                n,
                "{count} new reply came in, {hot} interested.",
                "{count} new replies came in, {hot} interested.",
                &[("hot", hot.into())],
            )
        } else {
            msgn(
                n,
                "{count} new reply came in.",
                "{count} new replies came in.",
                &[],
            )
        });
    }
    // Rank moves.
    let r = sqlx::query(
        "with cur as (select keyword, market, pos from rank_checks where company_id::text = $1 and checked_at > $2 and checked_at <= $3),
              prev as (select distinct on (r.keyword, r.market) r.keyword, r.market, r.pos from rank_checks r
                        where r.company_id::text = $1 and r.checked_at <= $2 order by r.keyword, r.market, r.checked_at desc)
         select count(*) as n,
                count(*) filter (where c.pos is not null and (p.pos is null or c.pos < p.pos)) as up,
                count(*) filter (where p.pos is not null and (c.pos is null or c.pos > p.pos)) as down
           from cur c left join prev p on p.keyword = c.keyword and p.market = c.market",
    )
    .bind(co)
    .bind(since)
    .bind(now)
    .fetch_one(db)
    .await?;
    let n: i64 = r.get("n");
    if n > 0 {
        happened.push(msgn(
            n,
            "Rank check: {count} keyword, {up} up, {down} down.",
            "Rank check: {count} keywords, {up} up, {down} down.",
            &[
                ("up", r.get::<i64, _>("up").into()),
                ("down", r.get::<i64, _>("down").into()),
            ],
        ));
    }
    // Jobs.
    // Only agent work (what the job log shows): never chat answers, briefs or trigger matching.
    let (done, failed): (i64, i64) = sqlx::query_as(&format!(
        "select count(*) filter (where state = 'done'), count(*) filter (where state = 'failed') from jobs
          where company_id::text = $1 and done_at > $2 and done_at <= $3 and {}",
        super::jobs::is_work("kind")
    ))
    .bind(co)
    .bind(since)
    .bind(now)
    .fetch_one(db)
    .await?;
    if done > 0 {
        happened.push(msgn(
            done,
            "{count} task finished.",
            "{count} tasks finished.",
            &[],
        ));
    }
    if failed > 0 {
        happened.push(msgn(
            failed,
            "{count} task didn't finish; it's on Work.",
            "{count} tasks didn't finish; they're on Work.",
            &[],
        ));
    }
    // Spend.
    let usd: f64 = sqlx::query_scalar(
        "select coalesce(sum(usd_cost), 0)::float8 from ledger where company_id::text = $1 and status = 'settled' and at > $2 and at <= $3",
    )
    .bind(co)
    .bind(since)
    .bind(now)
    .fetch_one(db)
    .await?;
    let cents = (usd * 100.).round() as i64;
    if cents > 0 {
        happened.push(msg(
            "Spent {amount} on data and checks.",
            &[("amount", money(cents).into())],
        ));
    }
    // Follow-ups that came back.
    let back: i64 = sqlx::query_scalar(
        "select count(*) from suggestions where company_id = $1::uuid and kind like '%.followUp' and created_at > $2 and created_at <= $3",
    )
    .bind(co)
    .bind(since)
    .bind(now)
    .fetch_one(db)
    .await?;
    if back > 0 {
        happened.push(msgn(
            back,
            "{count} follow-up is back.",
            "{count} follow-ups are back.",
            &[],
        ));
    }
    if happened.is_empty() {
        happened.push(msg("Quiet since the last brief: nothing new came in.", &[]));
    }

    // What needs you: the open cards, top three.
    let open_rows = sqlx::query(
        "select title, texts from suggestions where company_id = $1::uuid and status = 'open' and not (kind = any($2))
          order by urgent desc, created_at desc",
    )
    .bind(co)
    .bind(muted)
    .fetch_all(db)
    .await?;
    let needs: Vec<Value> = open_rows
        .iter()
        .take(3)
        .map(|r| {
            r.get::<Option<Value>, _>("texts")
                .map(|t| t["title"].clone())
                .filter(|t| !t.is_null())
                .unwrap_or_else(|| Value::from(r.get::<String, _>("title")))
        })
        .collect();

    // What runs today.
    let end = day_start(&w.tz, now + Duration::days(1));
    let mut today: Vec<(DateTime<Utc>, Value)> = vec![];
    let rows = sqlx::query(
        "select key, title, next_at from schedules where company_id = $1 and enabled and next_at > $2 and next_at <= $3 order by next_at",
    )
    .bind(co)
    .bind(now)
    .bind(end)
    .fetch_all(db)
    .await?;
    for r in rows {
        let t: DateTime<Utc> = r.get("next_at");
        today.push((t, schedule_name(&r.get::<String, _>("key"), r.get("title"))));
    }
    let rows = sqlx::query(
        "select name, next_at from agent_schedules where company_id = $1::uuid and enabled and next_at > $2 and next_at <= $3
            and id not in ('chief.brief.daily', 'chief.teamReview')",
    )
    .bind(co)
    .bind(now)
    .bind(end)
    .fetch_all(db)
    .await?;
    for r in rows {
        today.push((r.get("next_at"), Value::from(r.get::<String, _>("name"))));
    }
    today.sort_by_key(|x| x.0);
    let mut today: Vec<Value> = today
        .into_iter()
        .take(5)
        .map(|(t, what)| {
            msg(
                "{what} at {time}",
                &[("what", what), ("time", hhmm(&w.tz, t).into())],
            )
        })
        .collect();
    let checks: i64 = sqlx::query_scalar(
        "select count(*) from suggestion_checks where company_id = $1::uuid and status = 'waiting' and due_at <= $2",
    )
    .bind(co)
    .bind(end)
    .fetch_one(db)
    .await?;
    if checks > 0 {
        today.push(msgn(
            checks,
            "Check back on {count} thing you acted on.",
            "Check back on {count} things you acted on.",
            &[],
        ));
    }
    Ok(json!({
        "title": msg("Your morning brief", &[]),
        "happened": happened,
        "needs": needs,
        "open": open_rows.len(),
        "today": today,
    }))
}

const QUIET: &str = "Quiet since the last brief: nothing new came in.";

/// Today's brief for the screen (in `lang`), or null.
pub async fn brief_view(db: &PgPool, co: &str, tz: &str, lang: &str) -> R<Value> {
    let day = day_of(tz, Utc::now());
    let r: Option<(chrono::NaiveDate, DateTime<Utc>, Value)> = sqlx::query_as(
        "select day, made_at, texts from suggestion_briefs where company_id = $1::uuid and day = $2",
    )
    .bind(co)
    .bind(day)
    .fetch_optional(db)
    .await?;
    let Some((day, made, t)) = r else {
        return Ok(Value::Null);
    };
    let list = |k: &str| -> Vec<String> {
        t[k].as_array()
            .into_iter()
            .flatten()
            .map(|m| i18n::render(lang, m))
            .collect()
    };
    Ok(json!({
        "id": format!("brief:{day}"),
        "day": day.to_string(),
        "made_at": iso(made),
        "title": i18n::render(lang, &t["title"]),
        "happened": list("happened"),
        "needs": list("needs"),
        "open": t["open"],
        "today": list("today"),
        "quiet": t["quiet"] == json!(true) || t["happened"].as_array().is_none_or(|h| h.iter().all(|x| x["t"] == QUIET)),
    }))
}

// ---- the nudge -------------------------------------------------------------------------------------------------

/// "Keep suggesting this": the nudge doesn't ask again until it's hidden 3 more times.
pub async fn keep(db: &PgPool, co: &str, kind: &str) -> R<()> {
    sqlx::query(
        "insert into suggestion_prefs (company_id, kept, updated_at) values ($1::uuid, jsonb_build_object($2::text, now()), now())
         on conflict (company_id) do update set kept = suggestion_prefs.kept || jsonb_build_object($2::text, now()), updated_at = now()",
    )
    .bind(co)
    .bind(kind)
    .execute(db)
    .await?;
    Ok(())
}

/// Kinds hidden 3 times in 14 days (counting only after a "keep suggesting"): their next card asks.
pub async fn tired(db: &PgPool, co: &str) -> R<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select s.kind from suggestions s left join suggestion_prefs p on p.company_id = s.company_id
          where s.company_id = $1::uuid and s.status = 'hidden' and s.acted_at > now() - interval '14 days'
            and (p.kept ->> s.kind is null or s.acted_at > (p.kept ->> s.kind)::timestamptz)
          group by s.kind having count(*) >= 3",
    )
    .bind(co)
    .fetch_all(db)
    .await?)
}

// ---- chat knows the cards --------------------------------------------------------------------------------------

/// For a chat agent's prompt: its open cards (Chief: everyone's, and today's brief), short. Empty when there are none.
/// `reader`: who reads the answer, for the Approve cards (see `chat_approvals`).
pub async fn chat_cards(db: &PgPool, co: &str, agent: &str, reader: &str) -> String {
    let chief = agent == "chief" || agent.is_empty();
    let rows = sqlx::query(
        "select id::text as id, agent, title, why, urgent from suggestions s
          where company_id = $1::uuid and status = 'open' and ($2 or agent = $3)
            and not (kind = any(coalesce((select muted from suggestion_prefs p where p.company_id = s.company_id), '{}')))
          order by urgent desc, created_at desc limit 8",
    )
    .bind(co)
    .bind(chief)
    .bind(agent)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut lines: Vec<String> = rows
        .iter()
        .map(|r| {
            let who: String = r.get("agent");
            let why: String = r.get("why");
            let why: String = why.split_whitespace().collect::<Vec<_>>().join(" ");
            let why = if why.chars().count() > 140 {
                format!("{}…", why.chars().take(140).collect::<String>())
            } else {
                why
            };
            format!(
                "- [{}]{}{} {} Why: {}",
                r.get::<String, _>("id"),
                if r.get::<bool, _>("urgent") {
                    " (urgent)"
                } else {
                    ""
                },
                if chief {
                    format!(" {}:", agent_name(&who))
                } else {
                    String::new()
                },
                r.get::<String, _>("title"),
                why
            )
        })
        .collect();
    if chief {
        let tz = super::suggest::tz_of(db, co).await.unwrap_or_default();
        if let Ok(b) = brief_view(db, co, &tz, "en").await
            && !b.is_null()
        {
            let all: Vec<String> = b["happened"]
                .as_array()
                .into_iter()
                .flatten()
                .map(js::string)
                .collect();
            lines.push(format!("Today's morning brief: {}", all.join(" ")));
        }
    }
    let approvals = chat_approvals(db, co, reader).await;
    if lines.is_empty() && approvals.is_empty() {
        return String::new();
    }
    let waiting = if approvals.is_empty() {
        String::new()
    } else {
        let mut l: Vec<String> = approvals
            .iter()
            .map(|a| {
                format!(
                    "- \"{}\" ({}), asked in a chat {}, expires {}",
                    js::string(&a["title"]),
                    js::string(&a["state"]),
                    js::string(&a["asked"]),
                    js::string(&a["expires"])
                )
            })
            .collect();
        l.insert(
            0,
            "Approve cards waiting for a yes (nothing has run for these; only the person can approve):".into(),
        );
        l.join("\n")
    };
    if lines.is_empty() {
        return waiting;
    }
    let cards = format!(
        "Open suggestions on the team's For today list (from their own data; the person sees them as cards):\n{}\nIf one bears on what they ask, or something urgent waits, mention it first in one short line (e.g. \"Before that: 2 hot replies are waiting.\"). Never list them all, never invent others.",
        lines.join("\n")
    );
    if waiting.is_empty() {
        cards
    } else {
        format!("{waiting}\n\n{cards}")
    }
}

/// Approve cards from chats still waiting for a yes (pending, not expired), from the approval records themselves:
/// title, the chat and job they belong to, the card's state on screen, when asked and when they expire. Newest first.
///
/// `reader`: the person who reads the answer; empty when the whole team does (a team chat, a Slack channel, a card on
/// Work). Everyone gets the cards of team chats and of work outside any chat; a private chat's cards only its owner
/// gets (the rule of `chat_store::may_see_job`). An answer's extra cards (`cardOf`) follow that answer's chat.
pub async fn chat_approvals(db: &PgPool, co: &str, reader: &str) -> Vec<Value> {
    sqlx::query(
        "select a.id, a.title, coalesce(j.input->>'cardOf', a.job_id::text) as job, coalesce(j.chat_id, p.chat_id) as chat, coalesce(j.progress->'approve'->>'state', 'asked') as state,
                to_char(a.created_at, 'Mon DD HH24:MI') as asked, to_char(a.expires_at, 'Mon DD HH24:MI') as expires
           from approvals a left join jobs j on j.id = a.job_id left join jobs p on p.company_id = a.company_id and p.id::text = j.input->>'cardOf'
                left join chat c on c.company_id = a.company_id and c.id = coalesce(p.chat_id, j.chat_id)
          where a.company_id = $1::uuid and a.state = 'pending' and a.expires_at > now() and a.attended
            and (coalesce(p.chat_id, j.chat_id, '') = ''
                 or (c.id is not null and (c.user_id is null or c.user_id::text = $2))
                 or (c.id is null and coalesce(coalesce(p.created_by, j.created_by)::text, $2) = $2)
                 or exists (select 1 from team_chats t where t.company_id = a.company_id and t.id = coalesce(p.chat_id, j.chat_id)))
          order by a.created_at desc limit 15",
    )
    .bind(co)
    .bind(super::chat_store::who(reader))
    .fetch_all(db)
    .await
    .unwrap_or_default()
    .iter()
    .map(|r| {
        json!({
            "id": r.get::<String, _>("id"),
            "title": r.get::<String, _>("title"),
            "job": r.get::<Option<String>, _>("job"),
            "chat": r.get::<Option<String>, _>("chat"),
            "state": r.get::<String, _>("state"),
            "asked": r.get::<Option<String>, _>("asked"),
            "expires": r.get::<Option<String>, _>("expires"),
        })
    })
    .collect()
}
