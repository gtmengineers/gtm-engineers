//! Proactive suggestions: while the app is open each agent looks at the data already stored and posts
//! a card when it sees something worth doing. Only database reads: no provider call, no AI call, nothing that costs
//! money. A card whose action costs money says its price and runs only after a yes (`spend`).
//!
//! Each card is posted by the agent that saw it. Chief of staff posts only when two or more agents saw the same thing
//! (same `subject_key`, e.g. `account:brightline.com`): their cards are folded into Chief's, never shown twice.
//! One card per (kind, thing, day); a hidden card stays hidden for a week, a done one for a week; a card whose reason
//! went away (the reply got answered) expires. The screen shows at most 6 open cards, urgent first, then newest.
//!
//! The words are kept as messages (`gtm_core::i18n::msg`): stored once, shown in the language of whoever looks
//! (`texts` holds title/why/source; action labels, done lines and evidence are messages too). The text columns keep
//! the English for reading the table.
use super::{Error, R, hash_of, iso, now_iso, same_or};
use crate::toolkit::js;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use gtm_core::i18n::{self, date, join, msg, msgn};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The most open cards the screen shows at once.
pub const SHOWN: usize = 6;
/// Done cards stay away this long ("Not now" hides until tomorrow).
const AWAY_DAYS: i64 = 7;
/// One person's work email, in cents: the most ABM's email waterfall can spend on a person (its order, verifier and
/// cap: the price a table's Work email column shows, `columns::work_email_usd`), rounded up. The job never spends more.
pub async fn email_cents(db: &PgPool, co: &str) -> R<i64> {
    let (most, _) = crate::outbound::columns::work_email_usd(db, co, "abm")
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    Ok(((most * 100.0) - 1e-9).ceil().max(1.0) as i64)
}

/// Every kind a watcher makes (for mute and expiry).
pub const KINDS: &[&str] = &[
    "search.rankDrop",
    "search.nearPage1",
    "outbound.replyWaiting",
    "outbound.underPlan",
    "outbound.mailboxCap",
    "abm.pricingVisits",
    "abm.stageUp",
    "abm.noTouch",
    "abm.findEmails",
    "abm.emailSetup",
    "linkedin.hotPost",
    "linkedin.nothingScheduled",
    "pr.competitorChanges",
    "ads.competitorAds",
    "chief.together",
    "search.weeklyRanks",
    "search.weeklyAi",
    "search.followUp",
    "outbound.followUp",
    "abm.followUp",
    "linkedin.followUp",
    "newsletter.followUp",
    "ads.followUp",
    "chief.followUp",
    "ads.wastedSearches",
    "chief.startLoop",
    "abm.dealQuiet",
    "outbound.buyerQuiet",
    "abm.renewalRisk",
    "abm.bigDealLost",
    "abm.newWin",
    "search.indexProblem",
    "search.pageDropped",
    "search.pageClicks",
    "search.brokenPage",
    "search.signupsFalling",
    "newsletter.openDrop",
    "newsletter.unsubSpike",
    "newsletter.accountEngaged",
    "chief.staleWork",
    "chief.weeklyTrends",
    "chief.lesson",
    "chief.lessonCheck",
];

/// One card a watcher wants on the screen.
#[derive(Debug, Clone)]
pub struct Card {
    pub agent: &'static str,
    pub kind: &'static str,
    pub subject: String,
    /// What the subject is called on screen (an account's name, a competitor's domain), for Chief's title.
    pub name: String,
    /// Messages (`i18n::msg`), rendered in the reader's language.
    pub title: Value,
    pub why: Value,
    pub source: Value,
    pub action: Value,
    pub paid: Option<Value>,
    pub urgent: bool,
    pub evidence: Vec<Value>,
}

/// What a watcher reads with.
pub struct W<'a> {
    pub db: &'a PgPool,
    pub co: &'a str,
    pub now: DateTime<Utc>,
    pub tz: String,
    /// Per-watcher settings (`suggestion_prefs.watchers`: on, lane, threshold).
    pub watchers: Value,
    /// Known-change windows the person set: metric watchers stay silent over them.
    pub known: Value,
}

// ---- small helpers ---------------------------------------------------------------------------------------------

pub(crate) fn open(label: Value, agent: &str, panel: &str, params: Value) -> Value {
    json!({ "label": label, "open": { "agent": agent, "panel": panel, "params": params },
            "done": msg("Opened in {agent}", &[("agent", agent_name(agent).into())]) })
}
/// A card's English (what the text columns keep, and what tests read).
pub fn en(m: &Value) -> String {
    i18n::render("en", m)
}
/// A short date in the company's time zone, as a message ("Dec 21", "21. Dez.").
pub(crate) fn mdm(tz: &str, t: DateTime<Utc>) -> Value {
    let (_, m, d, _) = super::schedules::local(tz, t.timestamp_millis());
    date((m + 1) as u32, d as u32)
}
/// "Dec 21" in the company's time zone.
fn md(tz: &str, t: DateTime<Utc>) -> String {
    let (_, m, d, _) = super::schedules::local(tz, t.timestamp_millis());
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{} {d}", M[(m as usize) % 12])
}
/// The company's calendar day at `t`.
pub fn day_of(tz: &str, t: DateTime<Utc>) -> NaiveDate {
    let (y, m, d, _) = super::schedules::local(tz, t.timestamp_millis());
    NaiveDate::from_ymd_opt(y as i32, (m + 1) as u32, d as u32).unwrap_or_else(|| t.date_naive())
}
/// When the company's day that holds `t` began.
pub(crate) fn day_start(tz: &str, t: DateTime<Utc>) -> DateTime<Utc> {
    let ms = t.timestamp_millis();
    let off = super::schedules::offset_min(tz, ms) * 60_000;
    let local = ms + off;
    let midnight = local - local.rem_euclid(86_400_000);
    DateTime::from_timestamp_millis(midnight - off).unwrap_or(t)
}
/// "$0.36", "$1,204.50".
pub fn money(cents: i64) -> String {
    let d = cents / 100;
    let c = cents % 100;
    format!("${}.{c:02}", js::locale(d as f64))
}
pub fn norm_domain(d: &str) -> String {
    let d = d.trim().to_lowercase();
    let d = d
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let d = d.split('/').next().unwrap_or("");
    d.trim_start_matches("www.").to_owned()
}
/// "/blog/clause-library" from a full address.
fn path_of(url: &str) -> Value {
    let u = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    match u.find('/') {
        Some(i) if i + 1 < u.len() => u[i..].into(),
        _ => msg("your home page", &[]),
    }
}
pub(crate) fn quote(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n {
        format!("“{}…”", s.chars().take(n).collect::<String>().trim_end())
    } else {
        format!("“{s}”")
    }
}
pub(crate) fn ev(agent: &str, text: &Value, at: Option<DateTime<Utc>>) -> Value {
    json!({ "agent": agent, "text": text, "at": at.map(iso) })
}
const FREE_MAIL: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "yahoo.com",
    "hotmail.com",
    "outlook.com",
    "live.com",
    "icloud.com",
    "me.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
];
pub(crate) fn agent_name(a: &str) -> &str {
    match a {
        "chief" => "Chief of staff",
        "search" => "Search",
        "abm" => "ABM",
        "outbound" => "Outbound",
        "linkedin" => "LinkedIn",
        "pr" => "PR",
        "ads" => "Ads",
        "newsletter" => "Newsletter",
        "creatives" => "Creatives",
        x => x,
    }
}

// ---- search: rank checks ---------------------------------------------------------------------------------------

/// A tracked query that fell 3+ places since the check before; a page at #11–15 (close to page 1).
pub async fn search_watch(w: &W<'_>) -> R<Vec<Card>> {
    let rows = sqlx::query(
        "with latest as (select max(week) w from rank_checks where company_id = $1),
         cur as (select r.keyword, r.market, r.pos, r.url, r.depth, r.checked_at from rank_checks r, latest where r.company_id = $1 and r.week = latest.w),
         prev as (select distinct on (r.keyword, r.market) r.keyword, r.market, r.pos, r.checked_at from rank_checks r, latest
                   where r.company_id = $1 and r.week < latest.w order by r.keyword, r.market, r.week desc)
         select c.keyword, c.pos, c.url, c.depth, c.checked_at, p.pos as prev_pos, p.checked_at as prev_at
           from cur c left join prev p on p.keyword = c.keyword and p.market = c.market
          where c.checked_at > $2 - interval '14 days'",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let mut drops: Vec<(i32, Card)> = vec![];
    let mut near: Vec<(i32, Card)> = vec![];
    for r in rows {
        let kw: String = r.get("keyword");
        let pos: Option<i32> = r.get("pos");
        let url: Option<String> = r.get("url");
        let depth: i32 = r.get("depth");
        let at: DateTime<Utc> = r.get("checked_at");
        let prev: Option<i32> = r.get("prev_pos");
        let prev_at: Option<DateTime<Utc>> = r.get("prev_at");
        let page = url.as_deref().map(path_of);
        let subject = format!("query:{}", kw.to_lowercase());
        if let (Some(p), Some(pat)) = (prev, prev_at) {
            let fell = match pos {
                Some(now) => now - p,
                None => depth + 1 - p,
            };
            if fell >= 3 {
                let to = pos.map_or_else(
                    || msg("out of the top {depth}", &[("depth", depth.into())]),
                    |x| format!("#{x}").into(),
                );
                let title = msg(
                    "{query} fell from #{from} to {to}.",
                    &[
                        ("query", quote(&kw, 60).into()),
                        ("from", p.into()),
                        ("to", to.clone()),
                    ],
                );
                let vars = [
                    ("date", mdm(&w.tz, at)),
                    ("to", to),
                    ("before", mdm(&w.tz, pat)),
                    ("from", p.into()),
                    ("page", page.clone().unwrap_or_default()),
                ];
                let why = if page.is_some() {
                    msg(
                        "Rank check on {date}: {to} for {page}. The one on {before}: #{from}.",
                        &vars,
                    )
                } else {
                    msg(
                        "Rank check on {date}: {to}. The one on {before}: #{from}.",
                        &vars,
                    )
                };
                drops.push((
                    fell,
                    Card {
                        agent: "search",
                        kind: "search.rankDrop",
                        subject: subject.clone(),
                        name: kw.clone(),
                        title,
                        why: why.clone(),
                        source: msg("from rank checks", &[]),
                        action: open(
                            msg("See the ranking", &[]),
                            "search",
                            "rankings",
                            json!({ "keyword": kw }),
                        ),
                        paid: None,
                        urgent: p <= 10 && pos.is_none_or(|x| x > 10),
                        evidence: vec![ev("search", &why, Some(at))],
                    },
                ));
                continue;
            }
        }
        if let Some(x) = pos.filter(|x| (11..=15).contains(x)) {
            let title = msg(
                "{query} is at #{pos}, close to page 1.",
                &[("query", quote(&kw, 60).into()), ("pos", x.into())],
            );
            let vars = [
                ("date", mdm(&w.tz, at)),
                ("pos", x.into()),
                ("page", page.clone().unwrap_or_default()),
            ];
            let why = if page.is_some() {
                msg(
                    "Rank check on {date}: #{pos} for {page}. A refresh of that page could move it onto page 1.",
                    &vars,
                )
            } else {
                msg(
                    "Rank check on {date}: #{pos}. A refresh of that page could move it onto page 1.",
                    &vars,
                )
            };
            near.push((
                x,
                Card {
                    agent: "search",
                    kind: "search.nearPage1",
                    subject,
                    name: kw.clone(),
                    title,
                    why: why.clone(),
                    source: msg("from rank checks", &[]),
                    action: open(
                        msg("Plan a refresh", &[]),
                        "search",
                        "pages",
                        json!({ "keyword": kw, "url": url }),
                    ),
                    paid: None,
                    urgent: false,
                    evidence: vec![ev("search", &why, Some(at))],
                },
            ));
        }
    }
    // The biggest falls, the closest to page 1: three of each at most.
    drops.sort_by_key(|x| std::cmp::Reverse(x.0));
    near.sort_by_key(|x| x.0);
    Ok(drops
        .into_iter()
        .take(3)
        .chain(near.into_iter().take(3))
        .map(|x| x.1)
        .collect())
}

// ---- outbound: replies, campaigns, mailboxes ---------------------------------------------------------------------

/// Replies waiting over 12 hours (one card per company that wrote), a campaign sending far under its plan, a
/// mailbox near today's cap.
pub async fn outbound_watch(w: &W<'_>) -> R<Vec<Card>> {
    let mut out = vec![];
    let rows = sqlx::query(
        "select id::text as id, email, name, company, subject, body, intent, received_at from outbound_replies
          where workspace_id::text = $1 and status = 'open' and answered_at is null
            and received_at < $2 - interval '12 hours' and received_at > $2 - interval '30 days'
          order by received_at limit 200",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let mut by: BTreeMap<String, Vec<sqlx::postgres::PgRow>> = BTreeMap::new();
    for r in rows {
        let intent: Option<String> = r.get("intent");
        if intent
            .as_deref()
            .is_some_and(|i| !crate::outbound::replies::is_hot(i))
        {
            continue;
        }
        let email: String = r.get("email");
        let dom = norm_domain(email.rsplit('@').next().unwrap_or(""));
        let key = if dom.is_empty() || FREE_MAIL.contains(&dom.as_str()) {
            format!("person:{}", email.to_lowercase())
        } else {
            format!("account:{dom}")
        };
        by.entry(key).or_default().push(r);
    }
    for (subject, rs) in by {
        let first = &rs[0];
        let name: Option<String> = first.get("name");
        let email: String = first.get("email");
        let company: Option<String> = first.get("company");
        let at: DateTime<Utc> = first.get("received_at");
        let who = name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(email.clone());
        let org = company
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| subject.split(':').nth(1).unwrap_or("").to_owned());
        let hours = (w.now - at).num_hours();
        let waited = if hours >= 48 {
            msgn(hours / 24, "{count} day ago", "{count} days ago", &[])
        } else {
            msgn(hours, "{count} hour ago", "{count} hours ago", &[])
        };
        let title = if rs.len() == 1 {
            msg(
                "{who} at {org} replied {waited} and is waiting.",
                &[
                    ("who", who.clone().into()),
                    ("org", org.clone().into()),
                    ("waited", waited),
                ],
            )
        } else {
            msgn(
                rs.len() as i64,
                "{count} person at {org} replied and is waiting.",
                "{count} people at {org} replied and are waiting.",
                &[("org", org.clone().into())],
            )
        };
        let mut lines = vec![];
        for r in rs.iter().take(3) {
            let nm: Option<String> = r.get("name");
            let em: String = r.get("email");
            let body: Option<String> = r.get("body");
            let subj: Option<String> = r.get("subject");
            let intent: Option<String> = r.get("intent");
            let t: DateTime<Utc> = r.get("received_at");
            let text = body.or(subj).unwrap_or_default();
            let who = nm.filter(|n| !n.trim().is_empty()).unwrap_or(em);
            let when = mdm(&w.tz, t);
            let line = if text.trim().is_empty() {
                msg(
                    "{who} replied {date}",
                    &[("who", who.into()), ("date", when)],
                )
            } else {
                msg(
                    "{who} replied {date}: {text}",
                    &[
                        ("who", who.into()),
                        ("date", when),
                        ("text", quote(&text, 90).into()),
                    ],
                )
            };
            let line = match intent.as_deref().and_then(intent_msg) {
                Some(l) => join(vec![line, msg("({intent})", &[("intent", l)])], " "),
                None => line,
            };
            lines.push(line);
        }
        let why = msg("{lines}. No answer yet.", &[("lines", join(lines, ". "))]);
        let id: String = first.get("id");
        out.push(Card {
            agent: "outbound",
            kind: "outbound.replyWaiting",
            name: org.clone(),
            subject,
            title,
            why: why.clone(),
            source: msg("from your inbox", &[]),
            action: open(
                msg("Answer the reply", &[]),
                "outbound",
                "replies",
                json!({ "id": id }),
            ),
            paid: None,
            urgent: true,
            evidence: vec![ev("outbound", &why, Some(at))],
        });
    }

    // Planned caps: each mailbox's warm-up ramp today.
    let today = day_of(&w.tz, w.now);
    let ramps: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(r) || jsonb_build_object('start_date', to_char(r.start_date, 'YYYY-MM-DD')) from outbound_ramp r
          where workspace_id::text = $1 and not paused and (skip_until is null or skip_until < $2::date)",
    )
    .bind(w.co)
    .bind(today)
    .fetch_all(w.db)
    .await?;
    let mut cap: HashMap<String, (f64, String)> = HashMap::new();
    for r in &ramps {
        let c = crate::outbound::ramp::planned_cap(r, today);
        for b in r["mailboxes"].as_array().into_iter().flatten() {
            cap.insert(js::string(b).to_lowercase(), (c, js::string(&r["name"])));
        }
    }
    if cap.is_empty() {
        return Ok(out);
    }
    let start = day_start(&w.tz, w.now);
    let sent_today: Vec<(String, i64)> = sqlx::query_as(
        "select lower(mailbox), count(*) from outbound_events where workspace_id::text = $1 and kind = 'sent' and mailbox is not null
           and at >= $2 and at <= $3 group by 1",
    )
    .bind(w.co)
    .bind(start)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    for (mb, n) in sent_today {
        let Some((c, ramp)) = cap.get(&mb) else {
            continue;
        };
        let c = c.floor() as i64;
        if c <= 0 || (n as f64) < (c as f64 * 0.9).max((c - 1) as f64) {
            continue;
        }
        let title = msg(
            "{mailbox} has sent {sent} of today's {cap}.",
            &[
                ("mailbox", mb.clone().into()),
                ("sent", n.into()),
                ("cap", c.into()),
            ],
        );
        let why = msg(
            "Its warm-up limit today is {cap} (ramp “{ramp}”). Anything more waits for tomorrow; add a mailbox to send more.",
            &[("cap", c.into()), ("ramp", ramp.clone().into())],
        );
        out.push(Card {
            agent: "outbound",
            kind: "outbound.mailboxCap",
            subject: format!("mailbox:{mb}"),
            name: mb.clone(),
            title,
            why: why.clone(),
            source: msg("from sending", &[]),
            action: open(
                msg("See mailboxes", &[]),
                "outbound",
                "mailboxes",
                json!({ "mailbox": mb }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("outbound", &why, Some(w.now))],
        });
    }
    let camps = sqlx::query(
        "select c.external_id, c.name, c.settings->'mailboxes' as boxes,
                (select count(*) from outbound_events e where e.workspace_id = c.workspace_id and e.campaign_id = c.external_id and e.kind = 'sent'
                   and e.at >= $2 and e.at < $3) as sent_yday,
                (select count(*) from outbound_events e where e.workspace_id = c.workspace_id and e.campaign_id = c.external_id and e.kind = 'sent'
                   and e.at >= $3 - interval '7 days') as sent_week
           from outbound_campaigns c
          where c.workspace_id::text = $1
            and not exists (select 1 from outbound_events e where e.workspace_id = c.workspace_id and e.campaign_id = c.external_id and e.kind = 'campaign_done')",
    )
    .bind(w.co)
    .bind(start - Duration::days(1))
    .bind(start)
    .fetch_all(w.db)
    .await?;
    for r in camps {
        let boxes: Option<Value> = r.get("boxes");
        let plan: f64 = boxes
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|b| cap.get(&js::string(b).to_lowercase()).map(|x| x.0.floor()))
            .sum();
        let sent: i64 = r.get("sent_yday");
        let week: i64 = r.get("sent_week");
        if plan < 10.0 || week == 0 || (sent as f64) >= plan * 0.5 {
            continue;
        }
        let name: String = r.get("name");
        let id: String = r.get("external_id");
        let plan = plan as i64;
        let title = msg(
            "{campaign} sent {sent} of {plan} planned emails yesterday.",
            &[
                ("campaign", quote(&name, 50).into()),
                ("sent", sent.into()),
                ("plan", plan.into()),
            ],
        );
        let why = msg(
            "On {date} its mailboxes could send {plan} together; it sent {sent}. It may be short of people to email, or a mailbox is paused.",
            &[
                ("date", mdm(&w.tz, start - Duration::hours(12))),
                ("plan", plan.into()),
                ("sent", sent.into()),
            ],
        );
        out.push(Card {
            agent: "outbound",
            kind: "outbound.underPlan",
            subject: format!("campaign:{id}"),
            name: name.clone(),
            title,
            why: why.clone(),
            source: msg("from sending", &[]),
            action: open(
                msg("See the campaign", &[]),
                "outbound",
                "campaigns",
                json!({ "campaign": id }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("outbound", &why, Some(start))],
        });
    }
    Ok(out)
}

// ---- abm: visits, stage moves, quiet engaged accounts, missing emails --------------------------------------------

/// (name, stage, when, from, account id)
type Moved = (String, Value, DateTime<Utc>, Value, Option<String>);
/// (platform, how many, newest, headlines)
type AdRow = (String, i64, DateTime<Utc>, Vec<Option<String>>);
const STAGES: [&str; 4] = ["unknown", "aware", "engaged", "opportunity"];
pub(crate) fn stage_rank(s: &str) -> i64 {
    STAGES.iter().position(|x| *x == s).map_or(-1, |i| i as i64)
}
/// A reply's intent label as a message (the inbox's labels, `replies::INTENT`).
fn intent_msg(i: &str) -> Option<Value> {
    Some(match i {
        "interested" => msg("Interested", &[]),
        "meeting" => msg("Wants a meeting", &[]),
        "more_info" => msg("Wants more info", &[]),
        "price" => msg("Asks the price", &[]),
        "wrong_person" => msg("Wrong person", &[]),
        "not_now" => msg("Not now", &[]),
        "no" => msg("No", &[]),
        "opt_out" => msg("Opted out", &[]),
        "ooo" => msg("Out of office", &[]),
        "left" => msg("Left the company", &[]),
        "other" => msg("Needs a look", &[]),
        _ => return crate::outbound::replies::intent_label(i).map(Value::from),
    })
}
/// A buying stage as a message (ABM's tables and its flow document).
pub(crate) fn stage_msg(s: &str) -> Value {
    match s.to_lowercase().as_str() {
        "unknown" => msg("Unknown", &[]),
        "target" => msg("Target", &[]),
        "aware" => msg("Aware", &[]),
        "interested" => msg("Interested", &[]),
        "engaged" => msg("Engaged", &[]),
        "sales" | "sales working" => msg("Sales working", &[]),
        "opportunity" => msg("Opportunity", &[]),
        "won" => msg("Won", &[]),
        x => crate::abm_flow::graph::stage_label(x).into(),
    }
}

/// A target account on pricing or another high-intent page (or the page made for it) 2+ times in 7 days; an account
/// that moved up a stage this week; an engaged account nobody has reached out to in 10+ days. For the accounts it
/// talks about, people with no email: a paid card with the email-finding price (nothing is called).
pub async fn abm_watch(w: &W<'_>) -> R<Vec<Card>> {
    let week_ago = w.now - Duration::days(7);
    // Visits: (account id, domain, name) → (high-intent visits, page views, first, last, pages)
    struct Hot {
        id: Option<String>,
        domain: String,
        name: String,
        visits: i64,
        views: i64,
        pricing: bool,
        first: DateTime<Utc>,
        last: DateTime<Utc>,
    }
    let mut hot: BTreeMap<String, Hot> = BTreeMap::new();
    let rows = sqlx::query(
        "select a.id, a.domain, a.name, count(*) as n, min(s.at) as first_at, max(s.at) as last_at,
                bool_or(coalesce(s.detail->>'path', s.detail->>'url', '') ilike '%pric%') as pricing
           from abm_signals s join abm_accounts a on a.company_id = s.company_id and a.id = s.account_id
          where s.company_id = $1 and s.kind = 'visit_high' and s.at > $2 and s.at <= $3 and a.excluded is null
          group by a.id, a.domain, a.name",
    )
    .bind(w.co)
    .bind(week_ago)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    for r in rows {
        let d = norm_domain(&r.get::<String, _>("domain"));
        let name: String = r.get("name");
        hot.insert(
            d.clone(),
            Hot {
                id: Some(r.get::<String, _>("id")),
                name: if name.trim().is_empty() {
                    d.clone()
                } else {
                    name
                },
                domain: d,
                visits: r.get("n"),
                views: 0,
                pricing: r.get::<Option<bool>, _>("pricing").unwrap_or(false),
                first: r.get("first_at"),
                last: r.get("last_at"),
            },
        );
    }
    let rows = sqlx::query(
        "select a.id, a.domain, a.name, count(*) as n, min(v.at) as first_at, max(v.at) as last_at
           from abm_lp_views v join abm_accounts a on a.company_id = v.company_id and a.id = v.account_id
          where v.company_id = $1 and v.kind = 'view' and not v.holdout and v.at > $2 and v.at <= $3 and a.excluded is null
          group by a.id, a.domain, a.name",
    )
    .bind(w.co)
    .bind(week_ago)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    for r in rows {
        let d = norm_domain(&r.get::<String, _>("domain"));
        let n: i64 = r.get("n");
        let (f, l): (DateTime<Utc>, DateTime<Utc>) = (r.get("first_at"), r.get("last_at"));
        let name: String = r.get("name");
        let h = hot.entry(d.clone()).or_insert(Hot {
            id: Some(r.get::<String, _>("id")),
            name: if name.trim().is_empty() {
                d.clone()
            } else {
                name
            },
            domain: d,
            visits: 0,
            views: 0,
            pricing: false,
            first: f,
            last: l,
        });
        h.views += n;
        h.first = h.first.min(f);
        h.last = h.last.max(l);
    }
    // A company's own ABM keeps its accounts in one document: pricing visits and stage moves from there too.
    let flow: Option<Value> =
        sqlx::query_scalar("select doc from abm_flow where company_id::text = $1")
            .bind(w.co)
            .fetch_optional(w.db)
            .await?;
    let flow_accounts: Vec<Value> = flow
        .as_ref()
        .and_then(|d| d["accounts"].as_array().cloned())
        .unwrap_or_default();
    let now_ms = w.now.timestamp_millis() as f64;
    let wk = 7.0 * 864e5;
    let at_of = |v: &Value| {
        let t = crate::abm_flow::js::time(v);
        (t.is_finite())
            .then(|| DateTime::from_timestamp_millis(t as i64))
            .flatten()
    };
    for a in &flow_accounts {
        if js::truthy(&a["paused"]) || js::truthy(&a["excluded"]) {
            continue;
        }
        let d = norm_domain(&js::string(&a["domain"]));
        if d.is_empty() {
            continue;
        }
        let ts: Vec<DateTime<Utc>> = a["signals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["kind"] == "pricing" && !js::truthy(&s["ignored"]))
            .filter_map(|s| at_of(&s["at"]))
            .filter(|t| {
                let x = t.timestamp_millis() as f64;
                now_ms - x < wk && x <= now_ms
            })
            .collect();
        if ts.is_empty() {
            continue;
        }
        let (f, l) = (
            *ts.iter().min().unwrap_or(&w.now),
            *ts.iter().max().unwrap_or(&w.now),
        );
        let name = js::string(&a["name"]);
        let h = hot.entry(d.clone()).or_insert(Hot {
            id: None,
            name: if name.trim().is_empty() {
                d.clone()
            } else {
                name
            },
            domain: d,
            visits: 0,
            views: 0,
            pricing: true,
            first: f,
            last: l,
        });
        // The same visit can be in both stores: keep the larger count.
        h.visits = h.visits.max(ts.len() as i64);
        h.pricing = true;
        h.first = h.first.min(f);
        h.last = h.last.max(l);
    }
    let mut out = vec![];
    let mut talked: Vec<(String, String, String)> = vec![]; // (account id, domain, name) from the tables
    for h in hot.values() {
        let n = h.visits + h.views;
        if n < 2 {
            continue;
        }
        let nm = [("name", Value::from(h.name.clone()))];
        let title = if h.views == 0 && h.pricing {
            msgn(
                n,
                "{name} looked at your pricing page once this week.",
                "{name} looked at your pricing page {count} times this week.",
                &nm,
            )
        } else if h.views > 0 && h.visits == 0 {
            msgn(
                n,
                "{name} opened the page you made for them once this week.",
                "{name} opened the page you made for them {count} times this week.",
                &nm,
            )
        } else {
            msgn(
                n,
                "{name} visited your high-intent pages once this week.",
                "{name} visited your high-intent pages {count} times this week.",
                &nm,
            )
        };
        let mut parts = vec![];
        if h.visits > 0 {
            parts.push(if h.pricing {
                msgn(
                    h.visits,
                    "{count} visit on pricing",
                    "{count} visits on pricing",
                    &[],
                )
            } else {
                msgn(
                    h.visits,
                    "{count} visit on high-intent pages",
                    "{count} visits on high-intent pages",
                    &[],
                )
            });
        }
        if h.views > 0 {
            parts.push(msgn(
                h.views,
                "{count} view of their own page",
                "{count} views of their own page",
                &[],
            ));
        }
        let span = if md(&w.tz, h.first) == md(&w.tz, h.last) {
            mdm(&w.tz, h.last)
        } else {
            msg(
                "{from} to {to}",
                &[("from", mdm(&w.tz, h.first)), ("to", mdm(&w.tz, h.last))],
            )
        };
        let parts = if parts.len() == 2 {
            msg(
                "{a} and {b}",
                &[("a", parts[0].clone()), ("b", parts[1].clone())],
            )
        } else {
            join(parts, "")
        };
        let why = msg(
            "{what} from {domain}, {when}.",
            &[
                ("what", parts),
                ("domain", h.domain.clone().into()),
                ("when", span),
            ],
        );
        out.push(Card {
            agent: "abm",
            kind: "abm.pricingVisits",
            subject: format!("account:{}", h.domain),
            name: h.name.clone(),
            title,
            why: why.clone(),
            source: msg("from site visits", &[]),
            action: open(
                msg("Open the account", &[]),
                "abm",
                "account",
                json!({ "domain": h.domain, "id": h.id }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("abm", &why, Some(h.last))],
        });
        if let Some(id) = &h.id {
            talked.push((id.clone(), h.domain.clone(), h.name.clone()));
        }
    }

    // Stage moves up this week (tables, then the document).
    let mut moved: BTreeMap<String, Moved> = BTreeMap::new();
    let rows = sqlx::query(
        "select h.account_id, a.domain, a.name, h.stage, h.prev, h.at from (
            select account_id, stage, at, lag(stage) over (partition by account_id order by at) as prev
              from abm_stage_history where company_id = $1) h
           join abm_accounts a on a.company_id = $1 and a.id = h.account_id
          where h.at > $2 and h.at <= $3 and a.excluded is null
          order by h.at",
    )
    .bind(w.co)
    .bind(week_ago)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    for r in rows {
        let stage: String = r.get("stage");
        let prev: Option<String> = r.get("prev");
        let prev = prev.unwrap_or_else(|| "unknown".into());
        let d = norm_domain(&r.get::<String, _>("domain"));
        if stage_rank(&stage) > stage_rank(&prev) {
            let name: String = r.get("name");
            moved.insert(
                d.clone(),
                (
                    if name.trim().is_empty() {
                        d.clone()
                    } else {
                        name
                    },
                    stage_msg(&stage),
                    r.get("at"),
                    stage_msg(&prev),
                    Some(r.get("account_id")),
                ),
            );
        } else {
            moved.remove(&d);
        }
    }
    for a in &flow_accounts {
        let d = norm_domain(&js::string(&a["domain"]));
        let hist = a["history"].as_array().cloned().unwrap_or_default();
        let mut prev = "target".to_owned();
        let mut last: Option<(String, DateTime<Utc>, String)> = None;
        for h in &hist {
            let to = js::string(&h["to"]);
            if let Some(t) = at_of(&h["at"])
                && t > week_ago
                && t <= w.now
            {
                last = (crate::abm_flow::graph::stage_ix(&to)
                    > crate::abm_flow::graph::stage_ix(&prev))
                .then(|| (to.clone(), t, prev.clone()));
            }
            prev = to;
        }
        if let Some((to, t, from)) = last
            && !d.is_empty()
        {
            let name = js::string(&a["name"]);
            moved.entry(d.clone()).or_insert((
                if name.trim().is_empty() {
                    d.clone()
                } else {
                    name
                },
                stage_msg(&to),
                t,
                stage_msg(&from),
                None,
            ));
        }
    }
    for (d, (name, stage, at, from, id)) in moved {
        let title = msg(
            "{name} moved up to {stage}.",
            &[("name", name.clone().into()), ("stage", stage.clone())],
        );
        let why = msg(
            "It went from {from} to {stage} on {date}.",
            &[("from", from), ("stage", stage), ("date", mdm(&w.tz, at))],
        );
        out.push(Card {
            agent: "abm",
            kind: "abm.stageUp",
            subject: format!("account:{d}"),
            name: name.clone(),
            title,
            why: why.clone(),
            source: msg("from account scores", &[]),
            action: open(
                msg("Open the account", &[]),
                "abm",
                "account",
                json!({ "domain": d, "id": id }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("abm", &why, Some(at))],
        });
        if let Some(id) = id
            && !talked.iter().any(|x| x.0 == id)
        {
            talked.push((id, d, name));
        }
    }

    // Engaged accounts nobody reached out to in 10+ days.
    let rows = sqlx::query(
        "select a.id, a.domain, a.name, a.stage, a.stage_since,
                greatest((select max(coalesce(x.sent_at, x.done_at)) from abm_actions x where x.company_id = a.company_id and x.account_id = a.id and x.status in ('sent', 'done')),
                         (select max(t.due_at) from abm_program_touches t join abm_people p on p.company_id = t.company_id and p.id = t.person_id
                           where t.company_id = a.company_id and p.account_id = a.id and t.status in ('sent', 'done'))) as last_touch
           from abm_accounts a
          where a.company_id = $1 and a.excluded is null and a.stage in ('engaged', 'opportunity')",
    )
    .bind(w.co)
    .fetch_all(w.db)
    .await?;
    for r in rows {
        let since: DateTime<Utc> = r.get("stage_since");
        let touch: Option<DateTime<Utc>> = r.get("last_touch");
        let from = touch.unwrap_or(since);
        let days = (w.now - from).num_days();
        if days < 10 {
            continue;
        }
        let d = norm_domain(&r.get::<String, _>("domain"));
        let name: String = r.get("name");
        let name = if name.trim().is_empty() {
            d.clone()
        } else {
            name
        };
        let stage: String = r.get("stage");
        let id: String = r.get("id");
        let title = msgn(
            days,
            "{name} is {stage} but nobody has reached out in {count} day.",
            "{name} is {stage} but nobody has reached out in {count} days.",
            &[("name", name.clone().into()), ("stage", stage_msg(&stage))],
        );
        let why = match touch {
            Some(t) => msg(
                "Last touch: {date}. {stage} since {since}.",
                &[
                    ("date", mdm(&w.tz, t)),
                    ("stage", stage_msg(&stage)),
                    ("since", mdm(&w.tz, since)),
                ],
            ),
            None => msg(
                "No email, task or touch since it became {stage} on {date}.",
                &[("stage", stage_msg(&stage)), ("date", mdm(&w.tz, since))],
            ),
        };
        out.push(Card {
            agent: "abm",
            kind: "abm.noTouch",
            subject: format!("account:{d}"),
            name: name.clone(),
            title,
            why: why.clone(),
            source: msg("from account activity", &[]),
            action: open(
                msg("Plan a touch", &[]),
                "abm",
                "account",
                json!({ "domain": d, "id": id }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("abm", &why, touch.or(Some(since)))],
        });
        if !talked.iter().any(|x| x.0 == id) {
            talked.push((id, d, name));
        }
    }

    // The accounts above: people in the buying group with no email. Finding them costs money: a paid card, priced
    // as the email waterfall prices a person. No email finding set up: a free card to set it up instead (nothing to pay).
    let ready = if talked.is_empty() {
        false
    } else {
        crate::outbound::wf::email_finding_ready(w.db, w.co)
            .await
            .map_err(|e| Error::Other(e.to_string()))?
    };
    let each = if ready {
        email_cents(w.db, w.co).await?
    } else {
        0
    };
    for (id, d, name) in talked {
        let people = missing_emails(w.db, w.co, &id).await?;
        if people.is_empty() {
            continue;
        }
        let n = people.len() as i64;
        if !ready {
            let why = msgn(
                n,
                "{count} person at {name} has no email. Email finding isn't set up yet.",
                "{count} people at {name} have no email. Email finding isn't set up yet.",
                &[("name", name.clone().into())],
            );
            out.push(Card {
                agent: "abm",
                kind: "abm.emailSetup",
                subject: format!("account:{d}"),
                name: name.clone(),
                title: msgn(
                    n,
                    "Set up email finding to reach {count} person at {name}.",
                    "Set up email finding to reach {count} people at {name}.",
                    &[("name", name.clone().into())],
                ),
                why: why.clone(),
                source: msg("from your buying groups", &[]),
                // Email finding runs on the company's data key: Settings › Data providers.
                action: json!({ "label": msg("Set up email finding", &[]),
                    "open": { "agent": "chief", "params": { "settings": "providers" } },
                    "done": msg("Opened Settings", &[]) }),
                paid: None,
                urgent: false,
                evidence: vec![ev("abm", &why, Some(w.now))],
            });
            continue;
        }
        let cents = n * each;
        let what = msgn(n, "Find {count} email", "Find {count} emails", &[]);
        let named: Vec<String> = people
            .iter()
            .take(3)
            .map(|(_, nm, t)| {
                if t.trim().is_empty() {
                    nm.clone()
                } else {
                    format!("{nm} ({t})")
                }
            })
            .collect();
        let named = Value::from(named.join(", "));
        let who = if n > 3 {
            msg(
                "{names} and {more} more",
                &[("names", named), ("more", (n - 3).into())],
            )
        } else {
            named
        };
        let why = msgn(
            n,
            "{count} person at {name} has no email: {who}. Up to {each} each, {all} in all at most.",
            "{count} people at {name} have no email: {who}. Up to {each} each, {all} in all at most.",
            &[
                ("name", name.clone().into()),
                ("who", who),
                ("each", money(each).into()),
                ("all", money(cents).into()),
            ],
        );
        let ids: Vec<&str> = people.iter().map(|p| p.0.as_str()).collect();
        out.push(Card {
            agent: "abm",
            kind: "abm.findEmails",
            subject: format!("account:{d}"),
            name: name.clone(),
            title: msgn(
                n,
                "Find {count} email at {name} so you can reach the people looking.",
                "Find {count} emails at {name} so you can reach the people looking.",
                &[("name", name.clone().into())],
            ),
            why: why.clone(),
            source: msg("from your buying groups", &[]),
            action: json!({ "label": what, "run": { "job": "outbound.enrich", "input": { "abmPeople": ids, "account": id } },
                            "done": msgn(n, "Finding {count} email · it's on Work", "Finding {count} emails · it's on Work", &[]) }),
            paid: Some(json!({ "cents": cents, "label": what })),
            urgent: false,
            evidence: vec![ev("abm", &why, Some(w.now))],
        });
    }
    Ok(out)
}

/// People at an account (ABM's tables) with no email: (id, name, title).
pub async fn missing_emails(
    db: &PgPool,
    co: &str,
    account: &str,
) -> R<Vec<(String, String, String)>> {
    Ok(sqlx::query_as(
        "select id, name, title from abm_people where company_id = $1 and account_id = $2 and coalesce(email, '') = '' and replied_at is null order by added_at, name limit 50",
    )
    .bind(co)
    .bind(account)
    .fetch_all(db)
    .await?)
}

// ---- linkedin: own posts ----------------------------------------------------------------------------------------

/// An own post with 2× the usual comments (last 14 days); nothing scheduled in the next 7 days.
pub async fn linkedin_watch(w: &W<'_>) -> R<Vec<Card>> {
    let mut out = vec![];
    let snap: Option<(Value, DateTime<Utc>)> = sqlx::query_as(
        "select posts, at from linkedin_snapshots where company_id = $1 and mine order by period desc, at desc limit 1",
    )
    .bind(w.co)
    .fetch_optional(w.db)
    .await?;
    let posts: Vec<Value> = snap
        .as_ref()
        .and_then(|s| s.0.as_array().cloned())
        .unwrap_or_default();
    let comments = |p: &Value| js::to_number(&p["comments"]).max(0.0);
    let mut cs: Vec<f64> = posts.iter().map(comments).collect();
    cs.sort_by(f64::total_cmp);
    let median = if cs.is_empty() {
        0.0
    } else if cs.len() % 2 == 1 {
        cs[cs.len() / 2]
    } else {
        (cs[cs.len() / 2 - 1] + cs[cs.len() / 2]) / 2.0
    };
    let at_of = |v: &Value| {
        js::parse_date(&js::string(v)).and_then(|t| DateTime::from_timestamp_millis(t as i64))
    };
    let mut last_post: Option<DateTime<Utc>> = posts.iter().filter_map(|p| at_of(&p["at"])).max();
    if posts.len() >= 4 {
        let mut best: Option<(&Value, f64, DateTime<Utc>)> = None;
        for p in &posts {
            let c = comments(p);
            let Some(t) = at_of(&p["at"]) else { continue };
            if w.now - t > Duration::days(14) || c < 3.0 || c < 2.0 * median {
                continue;
            }
            if best.as_ref().is_none_or(|b| c > b.1) {
                best = Some((p, c, t));
            }
        }
        if let Some((p, c, t)) = best {
            let url = js::string(&p["url"]);
            let x = if median > 0.0 {
                msg(
                    "{times}× your usual",
                    &[("times", ((c / median).floor() as i64).into())],
                )
            } else {
                msg("far more than usual", &[])
            };
            let title = msgn(
                c as i64,
                "Your post {post} got {count} comment, {more}.",
                "Your post {post} got {count} comments, {more}.",
                &[
                    ("post", quote(&js::string(&p["text"]), 50).into()),
                    ("more", x),
                ],
            );
            let why = msg(
                "Posted {date}. Your posts usually get {usual} comments (middle of your last {posts}).",
                &[
                    ("date", mdm(&w.tz, t)),
                    ("usual", js::locale(median).into()),
                    ("posts", posts.len().into()),
                ],
            );
            out.push(Card {
                agent: "linkedin",
                kind: "linkedin.hotPost",
                subject: format!(
                    "post:{}",
                    if url.is_empty() {
                        js::string(&p["text"]).chars().take(60).collect()
                    } else {
                        url.clone()
                    }
                ),
                name: "your post".into(),
                title,
                why: why.clone(),
                source: msg("from your LinkedIn posts", &[]),
                action: open(
                    msg("Write a follow-up post", &[]),
                    "linkedin",
                    "write",
                    json!({ "from": url }),
                ),
                paid: None,
                urgent: false,
                evidence: vec![ev("linkedin", &why, Some(t))],
            });
        }
    }
    // Scheduled posts: the post calendar (the 'gtm' document) and the planned week.
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id::text = $1 and key = 'gtm'",
    )
    .bind(w.co)
    .fetch_optional(w.db)
    .await?;
    let cal: Vec<Value> = doc
        .as_ref()
        .and_then(|d| d["social"]["posts"].as_array().cloned())
        .unwrap_or_default();
    let in_week = w.now + Duration::days(7);
    let scheduled = cal.iter().any(|p| {
        p["state"] == "scheduled" && at_of(&p["slot"]).is_some_and(|t| t > w.now && t <= in_week)
    });
    for p in cal.iter().filter(|p| p["state"] == "posted") {
        if let Some(t) = at_of(&p["postedAt"]).or_else(|| at_of(&p["slot"])) {
            last_post = Some(last_post.map_or(t, |l| l.max(t)));
        }
    }
    let week = super::records::of_kind(w.db, w.co, "linkedin.WEEK").await?;
    let planned = week
        .iter()
        .any(|r| r.doc["value"]["status"].as_str() == Some("Scheduled"));
    let uses = !posts.is_empty() || !cal.is_empty() || !week.is_empty();
    // Posts already written and waiting for the person's review: Work lists them, and "Plan next week" would only add
    // more drafts on top (again in the card showed with 8 LinkedIn drafts waiting).
    let waiting = cal.iter().any(|p| p["state"] == "review");
    if uses && !scheduled && !planned && !waiting {
        let why = match last_post {
            Some(t) => msg(
                "Nothing is on the calendar through {date}. Your last post went out {last}.",
                &[("date", mdm(&w.tz, in_week)), ("last", mdm(&w.tz, t))],
            ),
            None => msg(
                "Nothing is on the calendar through {date}.",
                &[("date", mdm(&w.tz, in_week))],
            ),
        };
        out.push(Card {
            agent: "linkedin",
            kind: "linkedin.nothingScheduled",
            subject: "linkedin:calendar".into(),
            name: "LinkedIn".into(),
            title: msg("Nothing is scheduled on LinkedIn for the next 7 days.", &[]),
            why: why.clone(),
            source: msg("from your post calendar", &[]),
            action: open(msg("Plan next week", &[]), "linkedin", "plan", json!({})),
            paid: None,
            urgent: false,
            evidence: vec![ev("linkedin", &why, Some(w.now))],
        });
    }
    Ok(out)
}

// ---- pr / ads: competitors -------------------------------------------------------------------------------------

/// A competitor that changed its site (pricing, pages, home) or posted this week (PR); new competitor ads this week
/// (Ads). Spend over plan: no plan is stored, so no card.
pub async fn competitor_watch(w: &W<'_>) -> R<Vec<Card>> {
    let mut out = vec![];
    let rows = sqlx::query(
        "select domain, kind, text, at from competitor_changes
          where company_id = $1 and kind not in ('ads', 'ads_stopped') and at > $2 and at <= $3
          order by at desc limit 200",
    )
    .bind(w.co)
    .bind(w.now - Duration::days(7))
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let mut by: BTreeMap<String, Vec<(String, String, DateTime<Utc>)>> = BTreeMap::new();
    for r in rows {
        by.entry(norm_domain(&r.get::<String, _>("domain")))
            .or_default()
            .push((r.get("kind"), r.get("text"), r.get("at")));
    }
    for (d, ch) in by {
        let pricing = ch.iter().any(|c| c.0 == "pricing");
        let title = if pricing {
            msg(
                "{domain} changed its pricing this week.",
                &[("domain", d.clone().into())],
            )
        } else {
            msgn(
                ch.len() as i64,
                "{domain} made {count} change this week.",
                "{domain} made {count} changes this week.",
                &[("domain", d.clone().into())],
            )
        };
        let mut lines: Vec<Value> = ch
            .iter()
            .take(3)
            .map(|(_, t, at)| join(vec![mdm(&w.tz, *at), quote(t, 80).into()], ": "))
            .collect();
        if ch.len() > 3 {
            lines.push(msg("And {more} more", &[("more", (ch.len() - 3).into())]));
        }
        let why = msg("{lines}.", &[("lines", join(lines, ". "))]);
        out.push(Card {
            agent: "pr",
            kind: "pr.competitorChanges",
            subject: format!("competitor:{d}"),
            name: d.clone(),
            title,
            why: why.clone(),
            source: msg("from competitor watch", &[]),
            action: open(
                msg("See what changed", &[]),
                "pr",
                "competitors",
                json!({ "domain": d }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("pr", &why, ch.first().map(|c| c.2))],
        });
    }
    let rows = sqlx::query(
        "select domain, platform, count(*) as n, max(first_seen) as last_at,
                (array_agg(coalesce(nullif(headline, ''), left(body, 80)) order by first_seen desc))[1:3] as heads
           from competitor_ads where company_id = $1 and first_seen > $2 and first_seen <= $3
          group by domain, platform order by n desc",
    )
    .bind(w.co)
    .bind(w.now - Duration::days(7))
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let mut ads: BTreeMap<String, Vec<AdRow>> = BTreeMap::new();
    for r in rows {
        ads.entry(norm_domain(&r.get::<String, _>("domain")))
            .or_default()
            .push((
                r.get("platform"),
                r.get("n"),
                r.get("last_at"),
                r.get("heads"),
            ));
    }
    let plat = |p: &str| {
        match p {
            "linkedin" => "LinkedIn",
            "google" => "Google",
            "meta" => "Meta",
            x => x,
        }
        .to_owned()
    };
    for (d, ps) in ads {
        let n: i64 = ps.iter().map(|p| p.1).sum();
        let title = if ps.len() == 1 {
            msgn(
                n,
                "{domain} started {count} new {platform} ad this week.",
                "{domain} started {count} new {platform} ads this week.",
                &[
                    ("domain", d.clone().into()),
                    ("platform", plat(&ps[0].0).into()),
                ],
            )
        } else {
            msgn(
                n,
                "{domain} started {count} new ad this week.",
                "{domain} started {count} new ads this week.",
                &[("domain", d.clone().into())],
            )
        };
        let heads: Vec<String> = ps
            .iter()
            .flat_map(|p| p.3.iter().flatten().cloned())
            .filter(|h| !h.trim().is_empty())
            .take(2)
            .map(|h| quote(&h, 70))
            .collect();
        let split: Vec<Value> = ps
            .iter()
            .map(|p| {
                msg(
                    "{count} on {platform}",
                    &[("count", p.1.into()), ("platform", plat(&p.0).into())],
                )
            })
            .collect();
        let last = ps.iter().map(|p| p.2).max().unwrap_or(w.now);
        let vars = [
            ("split", join(split, ", ")),
            ("date", mdm(&w.tz, last)),
            ("a", heads.first().cloned().unwrap_or_default().into()),
            ("b", heads.get(1).cloned().unwrap_or_default().into()),
        ];
        let why = match heads.len() {
            0 => msg("First seen this week: {split}. Newest on {date}.", &vars),
            1 => msg(
                "First seen this week: {split}, e.g. {a}. Newest on {date}.",
                &vars,
            ),
            _ => msg(
                "First seen this week: {split}, e.g. {a} and {b}. Newest on {date}.",
                &vars,
            ),
        };
        out.push(Card {
            agent: "ads",
            kind: "ads.competitorAds",
            subject: format!("competitor:{d}"),
            name: d.clone(),
            title,
            why: why.clone(),
            source: msg("from competitor ads", &[]),
            action: open(
                msg("See their ads", &[]),
                "ads",
                "competitor-ads",
                json!({ "domain": d }),
            ),
            paid: None,
            urgent: false,
            evidence: vec![ev("ads", &why, Some(last))],
        });
    }
    Ok(out)
}

// ---- chief: fold ------------------------------------------------------------------------------------------------

/// Chief's card for a thing 2+ agents saw: the agents' cards are shown inside it. Returns the Chief cards and, for
/// each, the subject it folds.
pub fn fold(cards: &[Card]) -> Vec<Card> {
    let mut by: BTreeMap<&str, Vec<&Card>> = BTreeMap::new();
    for c in cards {
        if c.subject.starts_with("account:") || c.subject.starts_with("competitor:") {
            by.entry(c.subject.as_str()).or_default().push(c);
        }
    }
    let mut out = vec![];
    for (subject, cs) in by {
        let agents: Vec<&str> = {
            let mut seen: Vec<&str> = vec![];
            for c in &cs {
                if !seen.contains(&c.agent) {
                    seen.push(c.agent);
                }
            }
            seen
        };
        // Sources that tell one story about an account (CRM, site visits, email, newsletter).
        let sources: Vec<&str> = {
            let mut seen: Vec<&str> = vec![];
            for c in &cs {
                if let Some(s) = super::suggest_rules::meta(c.kind).and_then(|m| m.story)
                    && !seen.contains(&s)
                {
                    seen.push(s);
                }
            }
            seen
        };
        if agents.len() < 2 && (sources.len() < 2 || !subject.starts_with("account:")) {
            continue;
        }
        let name = cs
            .iter()
            .find(|c| c.agent == "abm")
            .unwrap_or(&cs[0])
            .name
            .clone();
        let n = agents.len();
        let n = n as i64;
        let listed = Value::from(sources.join(", "));
        let title = if agents.len() < 2 {
            msgn(
                sources.len() as i64,
                "{name} showed up in {count} source this week: {sources}.",
                "{name} showed up in {count} sources this week: {sources}.",
                &[("name", name.clone().into()), ("sources", listed.clone())],
            )
        } else if subject.starts_with("account:") {
            msgn(
                n,
                "{name} is your hottest account this week. {count} agent saw it.",
                "{name} is your hottest account this week. {count} agents saw it.",
                &[("name", name.clone().into())],
            )
        } else {
            msgn(
                n,
                "{name} is busy this week. {count} agent saw it.",
                "{name} is busy this week. {count} agents saw it.",
                &[("name", name.clone().into())],
            )
        };
        // Each agent's why on its own line, after the agent's name (names are never translated).
        let why = join(
            cs.iter()
                .map(|c| join(vec![agent_name(c.agent).into(), c.why.clone()], ": "))
                .collect(),
            "\n",
        );
        let evidence: Vec<Value> = cs.iter().flat_map(|c| c.evidence.clone()).collect();
        // The action: a paid follow-up when an agent proposed one (price shown, runs after a yes), else ABM's, else
        // the most urgent agent's.
        let lead = cs
            .iter()
            .find(|c| c.paid.is_some())
            .or_else(|| cs.iter().find(|c| c.urgent))
            .or_else(|| cs.iter().find(|c| c.agent == "abm"))
            .unwrap_or(&cs[0]);
        out.push(Card {
            agent: "chief",
            kind: "chief.together",
            subject: subject.to_owned(),
            name,
            title,
            why,
            source: if agents.len() < 2 {
                msg("from {sources}", &[("sources", listed)])
            } else {
                msgn(n, "from {count} agent", "from {count} agents", &[])
            },
            action: lead.action.clone(),
            paid: lead.paid.clone(),
            urgent: cs.iter().any(|c| c.urgent),
            evidence,
        });
    }
    out
}

// ---- the pass ---------------------------------------------------------------------------------------------------

/// What one pass did.
#[derive(Debug, Default)]
pub struct Pass {
    /// Cards made or refreshed (Chief's included).
    pub posted: usize,
    /// Cards folded into Chief's.
    pub folded: usize,
    /// Cards whose reason went away.
    pub expired: u64,
    /// Watchers that failed this time, with why (their old cards are left as they were).
    pub failed: Vec<(String, String)>,
    /// Today's morning brief was made in this pass.
    pub brief: bool,
    /// What was said, held or rolled up.
    pub delivered: super::suggest_deliver::Delivered,
}

pub async fn prefs(
    db: &PgPool,
    co: &str,
) -> R<(Vec<String>, Option<i16>, Option<i16>, Option<DateTime<Utc>>)> {
    let r = sqlx::query(
        "select muted, quiet_from, quiet_to, checked_at from suggestion_prefs where company_id = $1::uuid",
    )
    .bind(co)
    .fetch_optional(db)
    .await?;
    Ok(match r {
        Some(r) => (
            r.get("muted"),
            r.get("quiet_from"),
            r.get("quiet_to"),
            r.get("checked_at"),
        ),
        None => (vec![], None, None, None),
    })
}
pub async fn tz_of(db: &PgPool, co: &str) -> R<String> {
    let tz: Option<String> = sqlx::query_scalar("select tz from workspaces where id::text = $1")
        .bind(co)
        .fetch_optional(db)
        .await?
        .flatten();
    Ok(tz
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "America/New_York".into()))
}

/// One pass for one company: read stored data, post the cards, fold, expire, then say what's worth saying
/// (`suggest_deliver`). Only reads the data; writes only the suggestion tables.
pub async fn run(db: &PgPool, co: &str, now: DateTime<Utc>) -> R<Pass> {
    run_with(db, co, now, super::suggest_deliver::Ai::Live).await
}

/// A pass with a given AI for the words (tests use a stand-in; `Ai::Off` keeps the templates).
pub async fn run_with(
    db: &PgPool,
    co: &str,
    now: DateTime<Utc>,
    ai: super::suggest_deliver::Ai,
) -> R<Pass> {
    use super::suggest_deliver as deliver;
    use super::suggest_learn as learn;
    use super::suggest_more as more;
    let p = deliver::prefs(db, co).await?;
    let w = W {
        db,
        co,
        now,
        tz: tz_of(db, co).await?,
        watchers: p.watchers.clone(),
        known: p.known.clone(),
    };
    let muted = p.off_kinds();
    let (qf, qt) = (p.quiet_from, p.quiet_to);
    let mut pass = Pass::default();
    let mut cards: Vec<Card> = vec![];
    let mut sizes: deliver::Sizes = HashMap::new();
    let mut ran: HashSet<&str> = HashSet::new();
    let mut looked = 0usize;
    macro_rules! watch {
        ($name:literal, $f:expr, $kinds:expr) => {
            if learn::may_run(db, co, $name, now).await? {
                match $f.await {
                    Ok(c) => {
                        cards.extend(c);
                        ran.extend($kinds.iter().copied());
                        looked += 1;
                        learn::ran(db, co, $name, None, now).await?;
                    }
                    Err(e) => {
                        let e = e.to_string();
                        learn::ran(db, co, $name, Some((&e, false)), now).await?;
                        pass.failed.push(($name.to_owned(), e));
                    }
                }
            }
        };
    }
    // The newer watchers also say which way a change went, and pause at once when their source's sign-in expired.
    macro_rules! watch_more {
        ($name:literal, $sources:expr, $f:expr) => {
            if learn::may_run(db, co, $name, now).await? {
                let kinds: Vec<&'static str> = super::suggest_rules::META
                    .iter()
                    .filter(|m| m.watcher == $name)
                    .map(|m| m.kind)
                    .collect();
                let expired = learn::signin_expired(db, co, $sources).await?;
                match expired {
                    Some(e) => {
                        learn::ran(db, co, $name, Some((&e, true)), now).await?;
                        pass.failed.push(($name.to_owned(), e));
                    }
                    None => match $f.await {
                        Ok(seen) => {
                            for s in seen {
                                sizes.insert(
                                    (s.card.kind.to_owned(), s.card.subject.clone()),
                                    (s.dir, s.size),
                                );
                                cards.push(s.card);
                            }
                            ran.extend(kinds);
                            looked += 1;
                            learn::ran(db, co, $name, None, now).await?;
                        }
                        Err(e) => {
                            let e = e.to_string();
                            learn::ran(db, co, $name, Some((&e, false)), now).await?;
                            pass.failed.push(($name.to_owned(), e));
                        }
                    },
                }
            }
        };
    }
    watch!(
        "search",
        search_watch(&w),
        ["search.rankDrop", "search.nearPage1"]
    );
    watch!(
        "outbound",
        outbound_watch(&w),
        [
            "outbound.replyWaiting",
            "outbound.underPlan",
            "outbound.mailboxCap"
        ]
    );
    watch!(
        "abm",
        abm_watch(&w),
        [
            "abm.pricingVisits",
            "abm.stageUp",
            "abm.noTouch",
            "abm.findEmails",
            "abm.emailSetup"
        ]
    );
    watch!(
        "linkedin",
        linkedin_watch(&w),
        ["linkedin.hotPost", "linkedin.nothingScheduled"]
    );
    watch!(
        "competitors",
        competitor_watch(&w),
        ["pr.competitorChanges", "ads.competitorAds"]
    );
    watch!(
        "schedules",
        super::coworker::schedule_offers(&w),
        ["search.weeklyRanks", "search.weeklyAi"]
    );
    watch!(
        "googleAds",
        super::suggest_loops::wasted_searches(&w),
        ["ads.wastedSearches"]
    );
    watch!(
        "loops",
        super::suggest_loops::start_loop(&w),
        ["chief.startLoop"]
    );
    watch_more!(
        "crm",
        &["hubspot", "zoho_crm", "salesforce", "pipedrive"],
        more::crm_watch(&w)
    );
    watch_more!(
        "searchConsole",
        &["search_console"],
        more::search_console_watch(&w)
    );
    watch_more!(
        "analytics",
        &["google_analytics"],
        more::analytics_watch(&w)
    );
    watch_more!("site", &[], more::site_watch(&w));
    watch_more!("newsletter", &["newsletter"], more::newsletter_watch(&w));
    watch_more!("posts", &[], super::posts::watch(&w));
    if pass.failed.is_empty() {
        ran.insert("chief.together");
    }
    cards.retain(|c| !muted.iter().any(|m| m == c.kind));
    let chief: Vec<Card> = if muted.iter().any(|m| m == "chief.together") {
        vec![]
    } else {
        fold(&cards)
    };
    let day = day_of(&w.tz, now);
    let mut live: Vec<(String, String)> = vec![];
    let mut chief_id: HashMap<String, String> = HashMap::new();
    for c in &chief {
        if let Some(id) = upsert(db, co, c, day, now, None).await? {
            chief_id.insert(c.subject.clone(), id);
            pass.posted += 1;
        }
        live.push((c.kind.to_owned(), c.subject.clone()));
    }
    for c in &cards {
        let into = chief_id.get(&c.subject).map(String::as_str);
        if upsert(db, co, c, day, now, into).await?.is_some() {
            if into.is_some() {
                pass.folded += 1;
            } else {
                pass.posted += 1;
            }
        }
        live.push((c.kind.to_owned(), c.subject.clone()));
    }
    // Cards whose reason went away (only for watchers that ran).
    let ran: Vec<String> = ran.into_iter().map(str::to_owned).collect();
    let keep: Vec<String> = live.iter().map(|(k, s)| format!("{k}\u{1}{s}")).collect();
    let r = sqlx::query(
        "update suggestions set status = 'expired', updated_at = $4 where company_id = $1::uuid and status in ('open', 'folded')
           and kind = any($2) and not ((kind || chr(1) || subject_key) = any($3))",
    )
    .bind(co)
    .bind(&ran)
    .bind(&keep)
    .bind(now)
    .execute(db)
    .await?;
    pass.expired = r.rows_affected();
    // Follow-ups: check-backs that are due, then old outcome cards go.
    match super::coworker::follow_ups(&w, &muted).await {
        Ok(n) => pass.posted += n,
        Err(e) => pass.failed.push(("follow-ups".into(), e.to_string())),
    }
    match super::changes::due(&w, &muted).await {
        Ok(n) => pass.posted += n,
        Err(e) => pass.failed.push(("changes".into(), e.to_string())),
    }
    let r = sqlx::query(
        "update suggestions set status = 'expired', updated_at = $2 where company_id = $1::uuid and status = 'open'
           and kind like '%.followUp' and created_at < $2 - make_interval(days => $3::int)",
    )
    .bind(co)
    .bind(now)
    .bind(super::coworker::FOLLOW_UP_DAYS as i32)
    .execute(db)
    .await?;
    pass.expired += r.rows_affected();
    learn::log_expired(db, co).await?;
    // The morning brief (once a day, at or after its time, outside quiet hours), Monday's slow trends in it, and the
    // daily sweep of work left open.
    match super::coworker::brief(&w, (qf, qt), &muted).await {
        Ok(made) => pass.brief = made,
        Err(e) => pass.failed.push(("brief".into(), e.to_string())),
    }
    if let Err(e) = learn::weekly(&w, &p).await {
        pass.failed.push(("weekly".into(), e.to_string()));
    }
    if let Err(e) = learn::sweep(&w, &p).await {
        pass.failed.push(("sweep".into(), e.to_string()));
    }
    // What to say, and how.
    let writer = match ai {
        deliver::Ai::Live => deliver::live_writer(db, co, &p.writer).await,
        deliver::Ai::Off => None,
        deliver::Ai::Use(x) => Some(x),
    };
    pass.delivered = deliver::deliver(
        &w,
        &p,
        p.checked_at,
        &sizes,
        looked,
        pass.brief,
        writer.as_ref(),
    )
    .await?;
    sqlx::query(
        "insert into suggestion_prefs (company_id, checked_at) values ($1::uuid, $2)
         on conflict (company_id) do update set checked_at = excluded.checked_at",
    )
    .bind(co)
    .bind(now)
    .execute(db)
    .await?;
    Ok(pass)
}

/// Post or refresh one card. None when it stays away (hidden or done in the last week).
pub(crate) async fn upsert(
    db: &PgPool,
    co: &str,
    c: &Card,
    day: NaiveDate,
    now: DateTime<Utc>,
    folded_into: Option<&str>,
) -> R<Option<String>> {
    let last = sqlx::query(
        "select id::text as id, status, hidden_until, acted_at from suggestions
          where company_id = $1::uuid and kind = $2 and subject_key = $3 order by created_at desc limit 1",
    )
    .bind(co)
    .bind(c.kind)
    .bind(&c.subject)
    .fetch_optional(db)
    .await?;
    let status = if folded_into.is_some() {
        "folded"
    } else {
        "open"
    };
    let evidence = Value::Array(c.evidence.clone());
    let texts = json!({ "title": c.title, "why": c.why, "source": c.source });
    let (title, why, source) = (en(&c.title), en(&c.why), en(&c.source));
    if let Some(r) = &last {
        let st: String = r.get("status");
        let until: Option<DateTime<Utc>> = r.get("hidden_until");
        let acted: Option<DateTime<Utc>> = r.get("acted_at");
        match st.as_str() {
            "hidden" if until.is_none_or(|u| u > now) => return Ok(None),
            "done" if acted.is_some_and(|a| now - a < Duration::days(AWAY_DAYS)) => {
                return Ok(None);
            }
            "open" | "folded" => {
                let id: String = r.get("id");
                sqlx::query(
                    "update suggestions set agent = $3, title = $4, why = $5, source = $6, action = $7, paid = $8, urgent = $9, evidence = $10,
                       status = $11, folded_into = $12::uuid, updated_at = $13, texts = $14 where company_id = $1::uuid and id::text = $2",
                )
                .bind(co)
                .bind(&id)
                .bind(c.agent)
                .bind(&title)
                .bind(&why)
                .bind(&source)
                .bind(&c.action)
                .bind(&c.paid)
                .bind(c.urgent)
                .bind(&evidence)
                .bind(status)
                .bind(folded_into)
                .bind(now)
                .bind(&texts)
                .execute(db)
                .await?;
                return Ok(Some(id));
            }
            _ => {}
        }
    }
    let id: Option<String> = sqlx::query_scalar(
        "insert into suggestions (company_id, agent, kind, subject_key, title, why, source, action, paid, urgent, evidence, status, folded_into, day, created_at, updated_at, texts)
         values ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13::uuid, $14, $15, $15, $16)
         on conflict (company_id, kind, subject_key, day) do update set title = excluded.title, why = excluded.why, source = excluded.source, texts = excluded.texts,
           action = excluded.action, paid = excluded.paid, urgent = excluded.urgent, evidence = excluded.evidence, status = excluded.status,
           folded_into = excluded.folded_into, updated_at = excluded.updated_at, hidden_until = null, acted_at = null, acted_by = null
           where suggestions.status in ('open', 'folded', 'expired', 'hidden', 'done')
         returning id::text",
    )
    .bind(co)
    .bind(c.agent)
    .bind(c.kind)
    .bind(&c.subject)
    .bind(&title)
    .bind(&why)
    .bind(&source)
    .bind(&c.action)
    .bind(&c.paid)
    .bind(c.urgent)
    .bind(&evidence)
    .bind(status)
    .bind(folded_into)
    .bind(day)
    .bind(now)
    .bind(&texts)
    .fetch_optional(db)
    .await?;
    Ok(id)
}

/// Every company someone has had the app open for in the last day: the pass runs for these.
pub async fn active_companies(db: &PgPool) -> R<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select distinct s.company_id::text from sessions s join workspaces w on w.id = s.company_id
          where s.company_id is not null and s.last_seen > now() - interval '1 day' and s.expires_at > now() and not w.paused",
    )
    .fetch_all(db)
    .await?)
}

/// After a data sync: a pass for that company in about 10 minutes, so other sources syncing now land with it (one
/// waiting at a time; each new sync moves it back).
pub async fn queue_pass(db: &PgPool, co: &str) -> R<()> {
    gtm_jobs::add(
        db,
        gtm_jobs::NewJob::new("suggest_run", json!({ "company": co }))
            .key(format!("suggest:{co}"))
            .run_at(Utc::now() + Duration::minutes(super::suggest_deliver::SETTLE_MIN))
            .max_attempts(1),
    )
    .await?;
    Ok(())
}

// ---- the view ---------------------------------------------------------------------------------------------------

/// A card's title, why and when in `lang`: from its messages (`texts`), else the English it was stored with.
fn words(lang: &str, r: &sqlx::postgres::PgRow) -> (String, String, String) {
    let t: Option<Value> = r.get("texts");
    let pick = |k: &str| match t.as_ref().map(|t| &t[k]) {
        Some(m) if !m.is_null() => i18n::render(lang, m),
        _ => r.get::<String, _>(k),
    };
    (pick("title"), pick("why"), pick("source"))
}
/// Evidence lines in `lang` (their text is a message).
fn evidence_in(lang: &str, v: Value) -> Value {
    match v {
        Value::Array(xs) => Value::Array(
            xs.into_iter()
                .map(|mut e| {
                    if !e["text"].is_string() && !e["text"].is_null() {
                        e["text"] = json!(i18n::render(lang, &e["text"]));
                    }
                    e
                })
                .collect(),
        ),
        x => x,
    }
}

fn item(lang: &str, r: &sqlx::postgres::PgRow, folded: &HashMap<String, Vec<Value>>) -> Value {
    let id: String = r.get("id");
    let action: Value = r.get("action");
    let mut a = json!({ "label": i18n::render(lang, &action["label"]) });
    if let Some(o) = action.get("open") {
        a["open"] = o.clone();
    }
    if let Some(x) = action.get("run") {
        // The screen needs to know it runs, not what with: a paid run's input stays on the server.
        a["run"] = match x.get("action") {
            Some(n) => json!({ "action": n, "args": x.get("args").cloned().unwrap_or(json!({})) }),
            None if x.get("schedule").is_some() => json!({ "schedule": x["schedule"]["key"] }),
            None => json!({ "job": x["job"] }),
        };
    }
    let (title, why, when) = words(lang, r);
    let mut v = json!({
        "id": id, "agent": r.get::<String, _>("agent"), "kind": r.get::<String, _>("kind"),
        "title": title, "why": why, "when": when,
        "action": a, "urgent": r.get::<bool, _>("urgent"), "status": r.get::<String, _>("status"),
        "evidence": evidence_in(lang, r.get::<Value, _>("evidence")),
        "created_at": iso(r.get("created_at")),
    });
    if let Some(p) = r.get::<Option<Value>, _>("paid") {
        v["paid"] = json!({ "cents": p["cents"], "label": i18n::render(lang, &p["label"]) });
        if p["monthly"] == true {
            v["paid"]["monthly"] = json!(true);
            v["paid"]["cap"] = p["cap"].clone();
        }
    }
    if let Some(d) = action.get("done").filter(|d| !d.is_null()) {
        v["done"] = json!(i18n::render(lang, d));
    }
    if let Some(f) = folded.get(&id) {
        v["folded"] = Value::Array(f.clone());
    }
    if let Some(t) = r.get::<Option<DateTime<Utc>>, _>("acted_at") {
        v["acted_at"] = json!(iso(t));
    }
    v
}

/// `chief.suggestions`: the open cards (urgent first, then newest; at most 6), then those acted on in the last day
/// (for Undo); how many are open; when the agents last looked. In the language the screen asked in (`q.lang`).
pub async fn view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let lang = q.lang;
    let (muted, qf, qt, checked) = prefs(db, co).await?;
    let rows = sqlx::query(
        "select id::text as id, agent, kind, title, why, source, texts, action, paid, urgent, status, evidence, created_at, acted_at, folded_into::text as folded_into
           from suggestions where company_id = $1::uuid
            and (status in ('open', 'folded') or (status in ('done', 'hidden') and acted_at > now() - interval '1 day'))
            and not (kind = any($2))
          order by urgent desc, created_at desc, id",
    )
    .bind(co)
    .bind(&muted)
    .fetch_all(db)
    .await?;
    let mut folded: HashMap<String, Vec<Value>> = HashMap::new();
    for r in &rows {
        if r.get::<String, _>("status") == "folded"
            && let Some(p) = r.get::<Option<String>, _>("folded_into")
        {
            let (title, why, when) = words(lang, r);
            folded.entry(p).or_default().push(json!({
                "id": r.get::<String, _>("id"), "agent": r.get::<String, _>("agent"), "kind": r.get::<String, _>("kind"),
                "title": title, "why": why, "when": when,
            }));
        }
    }
    let open: Vec<&sqlx::postgres::PgRow> = rows
        .iter()
        .filter(|r| r.get::<String, _>("status") == "open")
        .collect();
    let acted = rows
        .iter()
        .filter(|r| matches!(r.get::<String, _>("status").as_str(), "done" | "hidden"));
    // A kind hidden 3 times in 14 days: its next card asks whether to stop suggesting it.
    let tired = super::coworker::tired(db, co).await?;
    let items: Vec<Value> = open
        .iter()
        .take(SHOWN)
        .map(|r| {
            let mut v = item(lang, r, &folded);
            if tired.iter().any(|k| v["kind"] == k.as_str()) {
                v["ask_mute"] = json!(true);
            }
            v
        })
        .chain(acted.map(|r| item(lang, r, &folded)))
        .collect();
    let tz = tz_of(db, co).await?;
    let ms = Utc::now().timestamp_millis();
    let hour_now =
        ((ms / 60_000 + super::schedules::offset_min(&tz, ms)).rem_euclid(1440) / 60) as i16;
    let quiet = match (qf, qt) {
        (Some(f), Some(t)) if f <= t => hour_now >= f && hour_now < t,
        (Some(f), Some(t)) => hour_now >= f || hour_now < t,
        _ => false,
    };
    let brief = super::coworker::brief_view(db, co, &tz, lang).await?;
    let brief_at = super::coworker::brief_at(db, co).await?;
    let summary = json!({
        "items": items,
        "brief": brief,
        "brief_at": brief_at,
        "open_count": open.len(),
        "checked_at": checked.map(iso),
        "muted": muted,
        "quiet": quiet,
        "quiet_hours": match (qf, qt) { (Some(f), Some(t)) => json!({ "from": f, "to": t }), _ => Value::Null },
    });
    let version = i64::from(hash_of(&summary));
    Ok(same_or(
        q.since,
        super::page(version, summary, items, &now_iso()),
    ))
}

// ---- what the buttons do ---------------------------------------------------------------------------------------

fn uuid_ok(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}
pub struct Got {
    pub status: String,
    pub kind: String,
    pub action: Value,
    pub paid: Option<Value>,
}
pub async fn get(db: &PgPool, co: &str, id: &str) -> R<Got> {
    if !uuid_ok(id) {
        return Err(Error::Bad("That suggestion is gone".into()));
    }
    let r = sqlx::query(
        "select status, kind, action, paid from suggestions where company_id = $1::uuid and id = $2::uuid",
    )
    .bind(co)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| Error::Bad("That suggestion is gone".into()))?;
    Ok(Got {
        status: r.get("status"),
        kind: r.get("kind"),
        action: r.get("action"),
        paid: r.get("paid"),
    })
}
async fn set_status(
    db: &PgPool,
    co: &str,
    id: &str,
    st: &str,
    who: &str,
    until: Option<DateTime<Utc>>,
) -> R<()> {
    sqlx::query(
        "update suggestions set status = $3, acted_at = now(), acted_by = $4, updated_at = now(),
           hidden_until = $5
          where company_id = $1::uuid and id = $2::uuid",
    )
    .bind(co)
    .bind(id)
    .bind(st)
    .bind(who)
    .bind(until)
    .execute(db)
    .await?;
    // Chief's card speaks for the agents' cards inside it: they go with it (never back on their own).
    sqlx::query(
        "update suggestions m set status = c.status, acted_at = c.acted_at, acted_by = c.acted_by, hidden_until = c.hidden_until, updated_at = now()
           from suggestions c where c.company_id = $1::uuid and c.id = $2::uuid and m.company_id = c.company_id and m.folded_into = c.id and m.status = 'folded'",
    )
    .bind(co)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// What Done does for a card: where to open (free), what to run (free), or refuse (it costs money: Spend).
pub enum Next {
    /// Where to open, and what the card says once done (a message: `i18n::render` it in the person's language).
    Open(Value, Value),
    Run {
        action: String,
        args: Value,
        said: Value,
    },
}
/// Done: an open-type card is marked done and says where to open; a free run-type card says what to run (the caller
/// runs it as the person, then calls `mark_done`). A paid card needs Spend.
pub async fn done(db: &PgPool, co: &str, id: &str, who: &str) -> R<Next> {
    let g = get(db, co, id).await?;
    if g.status != "open" {
        return Err(Error::Bad("That suggestion was already handled".into()));
    }
    if g.paid.is_some() {
        return Err(Error::Bad(
            "This one costs money: say yes to the price first".into(),
        ));
    }
    if let Some(o) = g.action.get("open") {
        set_status(db, co, id, "done", who, None).await?;
        super::coworker::check_back(db, co, id).await?;
        super::suggest_learn::acted(db, co, id).await?;
        return Ok(Next::Open(o.clone(), said_of(&g.action, "Done")));
    }
    match g.action["run"].get("action").and_then(Value::as_str) {
        Some(a) => Ok(Next::Run {
            action: a.to_owned(),
            args: g.action["run"].get("args").cloned().unwrap_or(json!({})),
            said: said_of(&g.action, "Done"),
        }),
        None => Err(Error::Bad("That suggestion can't be done from here".into())),
    }
}
/// What a card says once its action ran (a message), or `fallback`.
fn said_of(action: &Value, fallback: &str) -> Value {
    match action.get("done") {
        Some(d) if !d.is_null() => d.clone(),
        _ => match fallback {
            "Done" => msg("Done", &[]),
            _ => msg("Started · it's on Work", &[]),
        },
    }
}
pub async fn mark_done(db: &PgPool, co: &str, id: &str, who: &str) -> R<()> {
    set_status(db, co, id, "done", who, None).await?;
    super::coworker::check_back(db, co, id).await?;
    super::suggest_learn::acted(db, co, id).await
}
/// Not now: hidden until tomorrow (the company's day).
pub async fn hide(db: &PgPool, co: &str, id: &str, who: &str, now: DateTime<Utc>) -> R<()> {
    let g = get(db, co, id).await?;
    if g.status != "open" {
        return Err(Error::Bad("That suggestion was already handled".into()));
    }
    let tz = tz_of(db, co).await?;
    let tomorrow = day_start(&tz, now + Duration::days(1));
    set_status(db, co, id, "hidden", who, Some(tomorrow)).await?;
    super::suggest_learn::snoozed(db, co, id).await
}
/// Undo a Done or Not now: the card is back. (A paid card that already started its job can't be undone: the job
/// is on Work.)
pub async fn undo(db: &PgPool, co: &str, id: &str) -> R<()> {
    let g = get(db, co, id).await?;
    match g.status.as_str() {
        "hidden" => {}
        "done" if g.paid.is_none() => {}
        "done" => {
            return Err(Error::Bad(
                "That one already started; you'll find it on Work".into(),
            ));
        }
        _ => return Err(Error::Bad("Nothing to undo".into())),
    }
    super::coworker::drop_check(db, co, id).await?;
    sqlx::query("update suggest_log set outcome = null, reason = null, outcome_at = null where company_id = $1::uuid and suggestion_id = $2::uuid")
        .bind(co)
        .bind(id)
        .execute(db)
        .await?;
    sqlx::query(
        "update suggestions set status = 'open', acted_at = null, acted_by = null, hidden_until = null, updated_at = now()
          where company_id = $1::uuid and id = $2::uuid",
    )
    .bind(co)
    .bind(id)
    .execute(db)
    .await?;
    sqlx::query(
        "update suggestions set status = 'folded', acted_at = null, acted_by = null, hidden_until = null, updated_at = now()
          where company_id = $1::uuid and folded_into = $2::uuid and status in ('done', 'hidden')",
    )
    .bind(co)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}
/// Turn a kind of suggestion off (or back on).
pub async fn mute<'e>(
    db: impl sqlx::PgExecutor<'e>,
    co: &str,
    kind: &str,
    on: bool,
) -> R<Vec<String>> {
    if !KINDS.contains(&kind) {
        return Err(Error::Bad("No suggestions of that kind".into()));
    }
    let m: Vec<String> = sqlx::query_scalar(
        "insert into suggestion_prefs (company_id, muted, updated_at) values ($1::uuid, case when $3 then array[$2] else '{}' end, now())
         on conflict (company_id) do update set updated_at = now(),
           muted = case when $3 then (select array_agg(distinct x) from unnest(suggestion_prefs.muted || array[$2]) x)
                        else array_remove(suggestion_prefs.muted, $2) end
         returning muted",
    )
    .bind(co)
    .bind(kind)
    .bind(on)
    .fetch_one(db)
    .await?;
    Ok(m)
}
/// Quiet hours (local hours, from–to), or none.
pub async fn quiet(db: &PgPool, co: &str, from: Option<i16>, to: Option<i16>) -> R<()> {
    if from.is_some() != to.is_some() || [from, to].iter().flatten().any(|h| !(0..=23).contains(h))
    {
        return Err(Error::Bad("Pick a start and an end hour".into()));
    }
    sqlx::query(
        "insert into suggestion_prefs (company_id, quiet_from, quiet_to, quiet_default, updated_at) values ($1::uuid, $2, $3, false, now())
         on conflict (company_id) do update set quiet_from = excluded.quiet_from, quiet_to = excluded.quiet_to, quiet_default = false, updated_at = now()",
    )
    .bind(co)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

/// The price of a paid card now, in cents (from the data as it is now; nothing is called).
pub async fn price_now(db: &PgPool, co: &str, kind: &str, action: &Value) -> R<i64> {
    match kind {
        "abm.findEmails" | "chief.together" if action["run"]["job"] == "outbound.enrich" => {
            let input = &action["run"]["input"];
            let account = js::string(&input["account"]);
            let want: Vec<String> = input["abmPeople"]
                .as_array()
                .into_iter()
                .flatten()
                .map(js::string)
                .collect();
            let still = missing_emails(db, co, &account)
                .await?
                .into_iter()
                .filter(|p| want.contains(&p.0))
                .count() as i64;
            if still > 0
                && !crate::outbound::wf::email_finding_ready(db, co)
                    .await
                    .map_err(|e| Error::Other(e.to_string()))?
            {
                return Err(Error::Bad(
                    "Set up email finding in Settings › Data providers first".into(),
                ));
            }
            Ok(still * email_cents(db, co).await?)
        }
        "search.weeklyRanks" | "search.weeklyAi" => {
            let key = action["run"]["schedule"]["key"].as_str().unwrap_or("");
            Ok(super::coworker::monthly(db, co, key)
                .await?
                .map_or(0, |m| m.0))
        }
        _ => Err(Error::Bad("That suggestion has no price".into())),
    }
}

/// Spend: the person said yes to the price. The price is checked again (the data may have changed), the wallet
/// must hold it, then the paid job starts through the normal job queue (its charges go through the budget and
/// wallet as any run's do). Returns the job id.
pub async fn spend(
    db: &PgPool,
    co: &str,
    user: Option<&str>,
    who: &str,
    id: &str,
    cents: i64,
) -> R<(Option<String>, Value)> {
    let g = get(db, co, id).await?;
    if g.status != "open" {
        return Err(Error::Bad("That suggestion was already handled".into()));
    }
    let Some(paid) = &g.paid else {
        return Err(Error::Bad("That suggestion is free: nothing to pay".into()));
    };
    let shown = paid["cents"].as_i64().unwrap_or(-1);
    let now = price_now(db, co, &g.kind, &g.action).await?;
    let schedule = g.action["run"].get("schedule").cloned();
    if now == 0 {
        set_status(db, co, id, "done", who, None).await?;
        return Err(Error::Bad(if schedule.is_some() {
            "Nothing to check yet: add keywords to your plan first".into()
        } else {
            "Nothing left to find: those are done already".into()
        }));
    }
    if now != shown || cents != shown {
        // The new price on the card, for the next look.
        sqlx::query("update suggestions set paid = paid || jsonb_build_object('cents', $3::bigint), updated_at = now() where company_id = $1::uuid and id = $2::uuid")
            .bind(co)
            .bind(id)
            .bind(now)
            .execute(db)
            .await?;
        return Err(Error::Bad(format!(
            "The price is now {}. Look again, then say yes",
            money(now)
        )));
    }
    // A weekly check: the yes turns its schedule on with the monthly cap (each run is charged as it runs).
    if let Some(s) = schedule {
        let key = s["key"].as_str().unwrap_or("");
        let cap = s["cap"].as_i64().unwrap_or(now);
        super::coworker::turn_on(db, co, key, cap.max(now), s["all"].as_u64(), who).await?;
        set_status(db, co, id, "done", who, None).await?;
        super::coworker::check_back(db, co, id).await?;
        super::suggest_learn::acted(db, co, id).await?;
        return Ok((None, said_of(&g.action, "Done")));
    }
    let bal = super::budgets::balance(db, co).await?;
    // Credits are cents (CREDIT_USD = $0.01).
    if bal.available + 1e-9 < now as f64 {
        return Err(Error::Bad(format!(
            "Your wallet has {} left and this needs {}. Add money in Spend, then say yes again",
            money(bal.available.floor() as i64),
            money(now)
        )));
    }
    let run = &g.action["run"];
    let Some(job) = run["job"].as_str() else {
        return Err(Error::Bad(
            "That suggestion can't be started from here".into(),
        ));
    };
    let mut input = run["input"].clone();
    input["userId"] = user.map_or(Value::Null, |u| json!(u));
    input["fromSuggestion"] = json!(id);
    let (job_id, _) = super::jobs::enqueue(
        db,
        co,
        job,
        &input,
        super::jobs::Opts {
            why: Some("asked"),
            user_id: user,
            many: true,
            ..Default::default()
        },
    )
    .await?;
    set_status(db, co, id, "done", who, None).await?;
    super::coworker::check_back(db, co, id).await?;
    super::suggest_learn::acted(db, co, id).await?;
    Ok((Some(job_id), said_of(&g.action, "Started")))
}
