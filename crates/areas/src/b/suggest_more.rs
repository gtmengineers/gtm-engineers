//! More watchers: the CRM (a deal or buyer gone quiet, a renewal nobody touched, a big deal lost, a
//! new win), Search Console (a page losing clicks, a page out of Google), the site (a broken page, a new indexing
//! problem, sign-ups falling) and the newsletter (opens or clicks down, unsubscribes up, one account clicking a lot).
//! Each reads only what the syncs already stored (`wh.deals`, `wh.events`, `wh.raw`, `wh.metrics_daily`,
//! `page_seo_checks`) and goes through the shared noise rules (`suggest_rules`). Nothing calls a provider or an AI.
//!
//! Each card also says which way the change went and how big it is, so the cool-down can tell "the same again" from
//! "it got worse".
use super::R;
use super::suggest::{Card, W, day_of, ev, mdm, norm_domain, open};
use super::suggest_rules::{self as rules, Gate};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use gtm_core::i18n::{msg, msgn};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::BTreeMap;

/// A card with the direction and size of its change.
#[derive(Debug, Clone)]
pub struct Seen {
    pub card: Card,
    pub dir: &'static str,
    pub size: f64,
}
fn seen(card: Card, dir: &'static str, size: f64) -> Seen {
    Seen { card, dir, size }
}
fn th(w: &W<'_>, kind: &str) -> f64 {
    rules::threshold(kind, &w.watchers).unwrap_or(0.0)
}
fn n(v: f64) -> Value {
    Value::from(rules::num(v))
}
fn pct(v: f64) -> Value {
    Value::from(rules::num((v * 100.0).abs().round()))
}
fn subject_of(domain: Option<&str>, fallback: String) -> String {
    match domain.map(norm_domain).filter(|d| !d.is_empty()) {
        Some(d) => format!("account:{d}"),
        None => fallback,
    }
}
/// "/blog/clause-library" (or the home page) from a full address.
fn path(url: &str) -> String {
    let u = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    match u.find('/') {
        Some(i) if i + 1 < u.len() => u[i..].to_owned(),
        _ => "/".to_owned(),
    }
}

// ---- CRM --------------------------------------------------------------------------------------------------------

/// The CRMs whose deals land in `wh.deals`.
const CRMS: &[&str] = &["hubspot", "zoho_crm", "salesforce", "pipedrive"];
/// What counts as a touch on a deal (not a site visit).
const TOUCHES: &str = "('email_sent', 'email', 'reply', 'call', 'meeting', 'note')";
/// Late-stage deal names in most CRMs: these go quiet sooner.
const LATE: &str = "proposal|negotiat|contract|commit|closing|decision|verbal";

pub async fn crm_watch(w: &W<'_>) -> R<Vec<Seen>> {
    if rules::resyncing(w.db, w.co, CRMS, w.now).await? {
        return Ok(vec![]);
    }
    let mut out = vec![];
    let quiet_days = th(w, "abm.dealQuiet");
    let reply_days = th(w, "outbound.buyerQuiet");
    let rows = sqlx::query(&format!(
        "select d.id::text as id, coalesce(nullif(d.name, ''), 'A deal') as name, coalesce(d.stage, '') as stage, d.created_at,
                e.key as domain, coalesce(e.attrs->>'name', e.key) as acct,
                (select max(v.at) from wh.events v where v.company_id = d.company_id and v.at <= $2 and v.kind in {TOUCHES}
                    and (v.deal_id = d.id or (d.account_id is not null and v.account_id = d.account_id))) as touched,
                (select max(v.at) from wh.events v where v.company_id = d.company_id and v.at <= $2 and v.kind = 'reply'
                    and coalesce(v.props->>'auto', '') <> 'true' and coalesce(v.props->>'intent', '') not in ('ooo', 'auto_reply', 'out_of_office')
                    and (v.deal_id = d.id or (d.account_id is not null and v.account_id = d.account_id))) as replied,
                (select max(v.at) from wh.events v where v.company_id = d.company_id and v.at <= $2 and v.kind in ('email_sent', 'email')
                    and (v.deal_id = d.id or (d.account_id is not null and v.account_id = d.account_id))) as emailed
           from wh.deals d left join entities e on e.id = d.account_id
          where d.company_id = $1::uuid and d.won is null and d.closed_at is null and d.created_at <= $2
          order by d.amount desc nulls last limit 300"
    ))
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let late = regex::Regex::new(&format!("(?i){LATE}")).expect("re");
    for r in &rows {
        let id: String = r.get("id");
        let name: String = r.get("name");
        let stage: String = r.get("stage");
        let domain: Option<String> = r.get("domain");
        let acct: Option<String> = r.get("acct");
        let created: Option<DateTime<Utc>> = r.get("created_at");
        let touched: Option<DateTime<Utc>> = r.get("touched");
        let replied: Option<DateTime<Utc>> = r.get("replied");
        let emailed: Option<DateTime<Utc>> = r.get("emailed");
        let is_late = late.is_match(&stage);
        // Renewals have their own watcher.
        let renewal =
            name.to_lowercase().contains("renew") || stage.to_lowercase().contains("renew");
        let subject = subject_of(domain.as_deref(), format!("deal:{id}"));
        let shown = acct.clone().unwrap_or_else(|| name.clone());
        // Deal gone quiet: no email or call for 7 days late in the cycle, 14 early.
        let limit = if is_late {
            quiet_days
        } else {
            quiet_days * 2.0
        };
        let since = touched.or(created);
        let days = since.map_or(0, |t| (w.now - t).num_days());
        if !renewal && since.is_some() && days as f64 >= limit && days <= 90 {
            let last = touched.map_or_else(
                || msg("no touch logged since it was created", &[]),
                |t| msg("last touch {date}", &[("date", mdm(&w.tz, t))]),
            );
            let why = msg(
                "{deal}{stage}: {last}. Quiet deals {limit} days in are the ones that slip.",
                &[
                    ("deal", name.clone().into()),
                    (
                        "stage",
                        if stage.is_empty() {
                            "".into()
                        } else {
                            format!(" ({stage})").into()
                        },
                    ),
                    ("last", last),
                    ("limit", n(limit)),
                ],
            );
            out.push(seen(
                Card {
                    agent: "abm",
                    kind: "abm.dealQuiet",
                    subject: subject.clone(),
                    name: shown.clone(),
                    title: msg(
                        "{who}'s deal has had no email or call for {days} days.",
                        &[("who", shown.clone().into()), ("days", n(days as f64))],
                    ),
                    why: why.clone(),
                    source: msg("from your CRM", &[]),
                    action: open(
                        msg("Draft a follow-up", &[]),
                        "abm",
                        "account",
                        json!({ "domain": domain, "deal": id }),
                    ),
                    paid: None,
                    urgent: false,
                    evidence: vec![ev("abm", &why, touched)],
                },
                "quiet",
                days as f64,
            ));
            continue;
        }
        // Buyer gone quiet: they used to reply, we wrote since, and nothing came back for 4 days (7 early on).
        let limit = if is_late {
            reply_days
        } else {
            (reply_days * 1.75).round()
        };
        if let (Some(rep), Some(sent)) = (replied, emailed) {
            let days = (w.now - rep).num_days();
            if sent > rep && days as f64 >= limit && days <= 60 && (w.now - sent).num_days() >= 1 {
                let why = msg(
                    "Last reply {replied}. You wrote again {sent} and nothing came back.",
                    &[("replied", mdm(&w.tz, rep)), ("sent", mdm(&w.tz, sent))],
                );
                out.push(seen(
                    Card {
                        agent: "outbound",
                        kind: "outbound.buyerQuiet",
                        subject: subject.clone(),
                        name: shown.clone(),
                        title: msg(
                            "{who} hasn't replied in {days} days.",
                            &[("who", shown.clone().into()), ("days", n(days as f64))],
                        ),
                        why: why.clone(),
                        source: msg("from your CRM", &[]),
                        action: open(
                            msg("Draft a different follow-up", &[]),
                            "outbound",
                            "replies",
                            json!({ "account": domain, "deal": id }),
                        ),
                        paid: None,
                        urgent: false,
                        evidence: vec![ev("outbound", &why, Some(sent))],
                    },
                    "quiet",
                    days as f64,
                ));
            }
        }
    }
    out.extend(renewals(w).await?);
    out.extend(closed(w).await?);
    Ok(out)
}

/// A renewal within 30 days with no touch in 14. The renewal date is the deal's close date (for an open deal the
/// CRM's own field in the raw copy: HubSpot `closedate`, Zoho `Closing_Date`).
async fn renewals(w: &W<'_>) -> R<Vec<Seen>> {
    let within = th(w, "abm.renewalRisk");
    let rows = sqlx::query(&format!(
        "select * from (
           select d.id::text as id, coalesce(nullif(d.name, ''), 'A renewal') as name, e.key as domain, coalesce(e.attrs->>'name', e.key) as acct,
                  coalesce(d.closed_at,
                    case when r.data->'properties'->>'closedate' ~ '^\\d{{4}}-\\d{{2}}-\\d{{2}}' then (r.data->'properties'->>'closedate')::timestamptz end,
                    case when r.data->>'Closing_Date' ~ '^\\d{{4}}-\\d{{2}}-\\d{{2}}' then (r.data->>'Closing_Date')::timestamptz end) as renews,
                  (select max(v.at) from wh.events v where v.company_id = d.company_id and v.at <= $2 and v.kind in {TOUCHES}
                     and (v.deal_id = d.id or (d.account_id is not null and v.account_id = d.account_id))) as touched
             from wh.deals d left join entities e on e.id = d.account_id
             left join wh.raw r on r.company_id = d.company_id and r.source = d.source and lower(r.object) = 'deals' and r.external_id = d.external_id
            where d.company_id = $1::uuid and d.won is null and (d.name ~* 'renew' or d.stage ~* 'renew')
         ) x where renews > $2 and renews <= $2 + make_interval(days => $3::int) and (touched is null or touched < $2 - interval '14 days')
         order by renews limit 20"
    ))
    .bind(w.co)
    .bind(w.now)
    .bind(within as i32)
    .fetch_all(w.db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let id: String = r.get("id");
            let domain: Option<String> = r.get("domain");
            let name: String = r.get("name");
            let shown: String = r.get::<Option<String>, _>("acct").unwrap_or(name);
            let renews: DateTime<Utc> = r.get("renews");
            let touched: Option<DateTime<Utc>> = r.get("touched");
            let days = (renews - w.now).num_days().max(0);
            let quiet = touched.map(|t| (w.now - t).num_days());
            let why = match quiet {
                Some(q) => msg(
                    "Renews {date}. Last touch {days} days ago.",
                    &[("date", mdm(&w.tz, renews)), ("days", n(q as f64))],
                ),
                None => msg(
                    "Renews {date}. No touch logged on it.",
                    &[("date", mdm(&w.tz, renews))],
                ),
            };
            seen(
                Card {
                    agent: "abm",
                    kind: "abm.renewalRisk",
                    subject: subject_of(domain.as_deref(), format!("deal:{id}")),
                    name: shown.clone(),
                    title: msg(
                        "{who} renews in {days} days and nobody has been in touch.",
                        &[("who", shown.into()), ("days", n(days as f64))],
                    ),
                    why: why.clone(),
                    source: msg("from your CRM", &[]),
                    action: open(
                        msg("Plan a renewal touch", &[]),
                        "abm",
                        "account",
                        json!({ "domain": domain, "deal": id }),
                    ),
                    paid: None,
                    urgent: days <= 14,
                    evidence: vec![ev("abm", &why, touched)],
                },
                "quiet",
                quiet.unwrap_or(30) as f64,
            )
        })
        .collect())
}

/// Deals closed in the last week: a big one lost (top 20% by value), and new wins (an offer to find lookalikes).
async fn closed(w: &W<'_>) -> R<Vec<Seen>> {
    let top = th(w, "abm.bigDealLost");
    // Big among deals in the same currency: amounts in different ones don't rank against each other.
    let cur = crate::wh::facts::CUR;
    let rows = sqlx::query(&format!(
        "with amt as (select amount, {cur} as cur from wh.deals where company_id = $1::uuid and amount > 0 and coalesce(created_at, $2) <= $2),
              cut as (select cur, case when count(*) >= 5 then percentile_cont(1 - $3::float8 / 100) within group (order by amount) end as c from amt group by cur)
         select d.id::text as id, coalesce(nullif(d.name, ''), 'A deal') as name, d.amount::float8 as amount, d.won, d.closed_at,
                e.key as domain, coalesce(e.attrs->>'name', e.key) as acct, {cur} as cur, (select c from cut where cut.cur = {cur}) as cut
           from wh.deals d left join entities e on e.id = d.account_id
          where d.company_id = $1::uuid and d.won is not null and d.closed_at > $2 - interval '7 days' and d.closed_at <= $2
          order by d.closed_at desc limit 50"
    ))
    .bind(w.co)
    .bind(w.now)
    .bind(top)
    .fetch_all(w.db)
    .await?;
    let mut out = vec![];
    for r in &rows {
        let id: String = r.get("id");
        let name: String = r.get("name");
        let amount: Option<f64> = r.get("amount");
        let won: bool = r.get("won");
        let at: DateTime<Utc> = r.get("closed_at");
        let domain: Option<String> = r.get("domain");
        let shown = r.get::<Option<String>, _>("acct").unwrap_or(name.clone());
        let cut: Option<f64> = r.get("cut");
        let cur: String = r.get("cur");
        let money = amount.map(|a| match cur.as_str() {
            "USD" => super::suggest::money((a * 100.0).round() as i64),
            c => crate::wh::facts::money(a, Some(c)),
        });
        if !won {
            let (Some(a), Some(c)) = (amount, cut) else {
                continue;
            };
            if a < c {
                continue;
            }
            let why = msg(
                "{deal} for {amount} was marked lost {date}. It was in your top {top}% by value.",
                &[
                    ("deal", name.clone().into()),
                    ("amount", money.clone().unwrap_or_default().into()),
                    ("date", mdm(&w.tz, at)),
                    ("top", n(top)),
                ],
            );
            out.push(seen(
                Card {
                    agent: "abm",
                    kind: "abm.bigDealLost",
                    subject: subject_of(domain.as_deref(), format!("deal:{id}")),
                    name: shown.clone(),
                    title: msg(
                        "{who}'s {amount} deal was lost.",
                        &[
                            ("who", shown.into()),
                            ("amount", money.unwrap_or_default().into()),
                        ],
                    ),
                    why: why.clone(),
                    source: msg("from your CRM", &[]),
                    action: open(
                        msg("See what happened", &[]),
                        "abm",
                        "account",
                        json!({ "domain": domain, "deal": id }),
                    ),
                    paid: None,
                    urgent: true,
                    evidence: vec![ev("abm", &why, Some(at))],
                },
                "lost",
                a,
            ));
        } else if let Some(d) = domain.as_deref().map(norm_domain).filter(|d| !d.is_empty()) {
            let why = match &money {
                Some(m) => msg(
                    "{deal} closed won {date} for {amount}.",
                    &[
                        ("deal", name.clone().into()),
                        ("date", mdm(&w.tz, at)),
                        ("amount", m.clone().into()),
                    ],
                ),
                None => msg(
                    "{deal} closed won {date}.",
                    &[("deal", name.clone().into()), ("date", mdm(&w.tz, at))],
                ),
            };
            out.push(seen(
                Card {
                    agent: "abm",
                    kind: "abm.newWin",
                    subject: format!("win:{d}"),
                    name: shown.clone(),
                    title: msg(
                        "You won {who}. I can look for companies like them.",
                        &[("who", shown.into())],
                    ),
                    why: why.clone(),
                    source: msg("from your CRM", &[]),
                    action: open(
                        msg("Find companies like them", &[]),
                        "abm",
                        "accounts",
                        json!({ "like": d }),
                    ),
                    paid: None,
                    urgent: false,
                    evidence: vec![ev("abm", &why, Some(at))],
                },
                "won",
                amount.unwrap_or(0.0),
            ));
        }
    }
    Ok(out)
}

// ---- Search Console ------------------------------------------------------------------------------------------------

/// Daily values of one metric per page from a source, between two days.
async fn per_page(
    w: &W<'_>,
    source: &str,
    metric: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> R<BTreeMap<String, Vec<(NaiveDate, f64)>>> {
    let rows: Vec<(String, NaiveDate, f64)> = sqlx::query_as(
        "select dims->>'page', day, value::float8 from wh.metrics_daily
          where company_id = $1::uuid and source = $2 and metric = $3 and dims ? 'page' and not dims ? 'query' and day between $4 and $5",
    )
    .bind(w.co)
    .bind(source)
    .bind(metric)
    .bind(from)
    .bind(to)
    .fetch_all(w.db)
    .await?;
    let mut by: BTreeMap<String, Vec<(NaiveDate, f64)>> = BTreeMap::new();
    for (p, d, v) in rows {
        by.entry(p).or_default().push((d, v));
    }
    Ok(by)
}
/// A site-wide daily series (no dimensions).
async fn total(
    w: &W<'_>,
    source: &str,
    metric: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> R<Vec<(NaiveDate, f64)>> {
    Ok(sqlx::query_as(
        "select day, value::float8 from wh.metrics_daily
          where company_id = $1::uuid and source = $2 and metric = $3 and dims_key = '' and day between $4 and $5",
    )
    .bind(w.co)
    .bind(source)
    .bind(metric)
    .bind(from)
    .bind(to)
    .fetch_all(w.db)
    .await?)
}

/// Weeks the watchers compare: the latest settled week and 9 before it.
const WEEKS: usize = 10;

/// Pages losing clicks (two settled weeks down, far outside their usual swing) and pages that dropped out of Google.
pub async fn search_console_watch(w: &W<'_>) -> R<Vec<Seen>> {
    if rules::resyncing(w.db, w.co, &["search_console"], w.now).await? {
        return Ok(vec![]);
    }
    let end = rules::settled_end(day_of(&w.tz, w.now), 3);
    let from = end - Duration::days(WEEKS as i64 * 7 - 1);
    if rules::known_change(&w.known, end - Duration::days(13), end).is_some() {
        return Ok(vec![]);
    }
    let site = total(w, "search_console", "clicks", end - Duration::days(6), end).await?;
    if site.len() < 5 {
        // The latest settled week isn't in yet.
        return Ok(vec![]);
    }
    let clicks = per_page(w, "search_console", "clicks", from, end).await?;
    let shown_in_week = per_page(
        w,
        "search_console",
        "impressions",
        end - Duration::days(6),
        end,
    )
    .await?;
    let rel = th(w, "search.pageClicks") / 100.0;
    let dropped_at = th(w, "search.pageDropped");
    let mut out = vec![];
    let since = mdm(
        &w.tz,
        DateTime::from_naive_utc_and_offset(end.and_hms_opt(12, 0, 0).unwrap_or_default(), Utc),
    );
    for (page, daily) in &clicks {
        let wk = rules::weeks(daily, end, WEEKS);
        let earlier: Vec<f64> = wk[1..5].to_vec();
        let usual = earlier.iter().sum::<f64>() / earlier.len() as f64;
        let in_google = shown_in_week
            .get(page)
            .is_some_and(|d| d.iter().any(|(_, v)| *v > 0.0));
        if usual >= dropped_at && wk[0] == 0.0 && !in_google {
            let why = msg(
                "Search Console: no clicks or impressions for {page} in the 7 days to {date}. It averaged {usual} clicks a week before.",
                &[
                    ("page", path(page).into()),
                    ("date", since.clone()),
                    ("usual", n(usual.round())),
                ],
            );
            out.push(seen(
                Card {
                    agent: "search",
                    kind: "search.pageDropped",
                    subject: format!("page:{page}"),
                    name: path(page),
                    title: msg(
                        "{page} dropped out of Google. It had about {usual} clicks a week.",
                        &[("page", path(page).into()), ("usual", n(usual.round()))],
                    ),
                    why: why.clone(),
                    source: msg("from Search Console", &[]),
                    action: open(
                        msg("Check the page", &[]),
                        "search",
                        "pages",
                        json!({ "url": page }),
                    ),
                    paid: None,
                    urgent: true,
                    evidence: vec![ev("search", &why, None)],
                },
                "down",
                usual,
            ));
            continue;
        }
        let Some(c) = rules::held(&wk, Gate::new(rel, 20.0, 2.0)) else {
            continue;
        };
        if !c.down() {
            continue;
        }
        let why = msg(
            "Search Console, the 7 settled days to {date} against the weeks before: {now} clicks, usually {usual}. The week before was down too.",
            &[
                ("date", since.clone()),
                ("now", n(c.now)),
                ("usual", n(c.usual)),
            ],
        );
        out.push(seen(
            Card {
                agent: "search",
                kind: "search.pageClicks",
                subject: format!("page:{page}"),
                name: path(page),
                title: msg(
                    "Clicks to {page} fell {pct}% this week ({usual} → {now}), the second week down.",
                    &[
                        ("page", path(page).into()),
                        ("pct", pct(c.rel)),
                        ("usual", n(c.usual)),
                        ("now", n(c.now)),
                    ],
                ),
                why: why.clone(),
                source: msg("from Search Console", &[]),
                action: open(msg("Plan a refresh", &[]), "search", "pages", json!({ "url": page })),
                paid: None,
                urgent: false,
                evidence: vec![ev("search", &why, None)],
            },
            "down",
            c.rel.abs(),
        ));
    }
    Ok(out)
}

// ---- the site -------------------------------------------------------------------------------------------------------

/// Clicks per page in the 28 days before `end` (Search Console), if the company has any.
async fn page_clicks(w: &W<'_>, end: NaiveDate) -> R<Option<BTreeMap<String, f64>>> {
    let rows: Vec<(String, f64)> = sqlx::query_as(
        "select rtrim(dims->>'page', '/'), sum(value)::float8 from wh.metrics_daily
          where company_id = $1::uuid and source = 'search_console' and metric = 'clicks' and dims ? 'page' and not dims ? 'query'
            and day between $2 and $3 group by 1",
    )
    .bind(w.co)
    .bind(end - Duration::days(27))
    .bind(end)
    .fetch_all(w.db)
    .await?;
    let any: bool = sqlx::query_scalar(
        "select exists (select 1 from wh.metrics_daily where company_id = $1::uuid and source = 'search_console')",
    )
    .bind(w.co)
    .fetch_one(w.db)
    .await?;
    Ok(any.then(|| rows.into_iter().collect()))
}

/// The published-pages check (a free fetch of each page, weekly): a page with traffic returning an error, and a new
/// kind of indexing problem (noindex, a canonical pointing away, a redirect) on pages with traffic.
pub async fn site_watch(w: &W<'_>) -> R<Vec<Seen>> {
    let rows = sqlx::query(
        "select url, coalesce((last->>'status')::int, 0) as status, issues, checked_at from page_seo_checks
          where company_id = $1 and checked_at > $2 - interval '14 days' and checked_at <= $2",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let clicks = page_clicks(w, day_of(&w.tz, w.now)).await?;
    let traffic = |url: &str| -> Option<f64> {
        match &clicks {
            None => Some(0.0),
            Some(m) => m
                .get(url.trim_end_matches('/'))
                .copied()
                .filter(|c| *c >= 1.0),
        }
    };
    let mut out = vec![];
    let mut problems: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    for r in &rows {
        let url: String = r.get("url");
        let status: i32 = r.get("status");
        let at: Option<DateTime<Utc>> = r.get("checked_at");
        let Some(c) = traffic(&url) else {
            continue;
        };
        if status >= 400 {
            let why = if c > 0.0 {
                msg(
                    "The weekly check on {date} got {status} for {page}. It had {clicks} search clicks in the last 4 weeks.",
                    &[
                        ("date", at.map_or(Value::from(""), |t| mdm(&w.tz, t))),
                        ("status", n(status as f64)),
                        ("page", path(&url).into()),
                        ("clicks", n(c)),
                    ],
                )
            } else {
                msg(
                    "The weekly check on {date} got {status} for {page}.",
                    &[
                        ("date", at.map_or(Value::from(""), |t| mdm(&w.tz, t))),
                        ("status", n(status as f64)),
                        ("page", path(&url).into()),
                    ],
                )
            };
            out.push(seen(
                Card {
                    agent: "search",
                    kind: "search.brokenPage",
                    subject: format!("page:{url}"),
                    name: path(&url),
                    title: msg(
                        "{page} returns an error ({status}). Google will drop it if it stays.",
                        &[("page", path(&url).into()), ("status", n(status as f64))],
                    ),
                    why: why.clone(),
                    source: msg("from the published pages check", &[]),
                    action: open(
                        msg("Check the page", &[]),
                        "search",
                        "pages",
                        json!({ "url": url }),
                    ),
                    paid: None,
                    urgent: true,
                    evidence: vec![ev("search", &why, at)],
                },
                "broken",
                c,
            ));
            continue;
        }
        let issues: Value = r.get("issues");
        for i in issues.as_array().into_iter().flatten() {
            let part = i["part"].as_str().unwrap_or("");
            if matches!(part, "Noindex" | "Canonical" | "Address") {
                problems
                    .entry(part.to_owned())
                    .or_default()
                    .push((url.clone(), c));
            }
        }
    }
    for (part, pages) in problems {
        let reason = match part.as_str() {
            "Noindex" => msg("Set to noindex", &[]),
            "Canonical" => msg("Canonical points to another page", &[]),
            _ => msg("Redirects to another address", &[]),
        };
        let clicks: f64 = pages.iter().map(|p| p.1).sum();
        let first = path(&pages[0].0);
        let title = msgn(
            pages.len() as i64,
            "A new problem: “{reason}” on {count} page, {page}.",
            "A new problem: “{reason}” on {count} pages, including {page}.",
            &[("reason", reason.clone()), ("page", first.clone().into())],
        );
        let why = if clicks > 0.0 {
            msg(
                "Found by the weekly published pages check. Those pages had {clicks} search clicks in the last 4 weeks.",
                &[("clicks", n(clicks))],
            )
        } else {
            msg("Found by the weekly published pages check.", &[])
        };
        out.push(seen(
            Card {
                agent: "search",
                kind: "search.indexProblem",
                subject: format!("index:{}", part.to_lowercase()),
                name: first,
                title,
                why: why.clone(),
                source: msg("from the published pages check", &[]),
                action: open(
                    msgn(
                        pages.len() as i64,
                        "Show the page",
                        "Show the {count} pages",
                        &[],
                    ),
                    "search",
                    "pages",
                    json!({ "issue": part }),
                ),
                paid: None,
                urgent: true,
                evidence: vec![ev("search", &why, None)],
            },
            "new",
            pages.len() as f64,
        ));
    }
    Ok(out)
}

/// Sign-ups (Analytics key events) down 20% for two settled weeks, from at least 3 a week; none at all reads as a
/// form that may be broken.
pub async fn analytics_watch(w: &W<'_>) -> R<Vec<Seen>> {
    if rules::resyncing(w.db, w.co, &["google_analytics"], w.now).await? {
        return Ok(vec![]);
    }
    let end = rules::settled_end(day_of(&w.tz, w.now), 3);
    if rules::known_change(&w.known, end - Duration::days(13), end).is_some() {
        return Ok(vec![]);
    }
    let daily = total(
        w,
        "google_analytics",
        "key_events",
        end - Duration::days(WEEKS as i64 * 7 - 1),
        end,
    )
    .await?;
    if !daily.iter().any(|(d, _)| *d > end - Duration::days(7)) {
        return Ok(vec![]);
    }
    let wk = rules::weeks(&daily, end, WEEKS);
    let rel = th(w, "search.signupsFalling") / 100.0;
    let Some(c) = rules::held(&wk, Gate::new(rel, 3.0, 1.0)) else {
        return Ok(vec![]);
    };
    if !c.down() {
        return Ok(vec![]);
    }
    let title = if c.now == 0.0 {
        msg(
            "No sign-ups came in this week. Your usual is {usual} a week: the form may be broken.",
            &[("usual", n(c.usual))],
        )
    } else {
        msg(
            "Sign-ups fell {pct}% this week ({usual} → {now}), the second week down.",
            &[
                ("pct", pct(c.rel)),
                ("usual", n(c.usual)),
                ("now", n(c.now)),
            ],
        )
    };
    let why = msg(
        "Analytics key events, the last 7 settled days against the weeks before: {now}, usually {usual}.",
        &[("now", n(c.now)), ("usual", n(c.usual))],
    );
    Ok(vec![seen(
        Card {
            agent: "search",
            kind: "search.signupsFalling",
            subject: "site:signups".into(),
            name: String::new(),
            title,
            why: why.clone(),
            source: msg("from Analytics", &[]),
            action: open(msg("See the numbers", &[]), "search", "results", json!({})),
            paid: None,
            urgent: c.now == 0.0,
            evidence: vec![ev("search", &why, None)],
        },
        "down",
        c.rel.abs(),
    )])
}

// ---- newsletter -------------------------------------------------------------------------------------------------

/// One send: when, how many, and what came of it.
struct Send {
    issue: String,
    title: String,
    day: NaiveDate,
    sends: f64,
    opens: f64,
    clicks: f64,
    unsubs: f64,
}

/// Newsletter sends (`wh.metrics_daily` source `newsletter`, metrics sends / opens / clicks / unsubscribes per
/// `issue`, the shape a newsletter sync writes) and clicks by people at target accounts (`wh.events` kind
/// `newsletter_click`).
pub async fn newsletter_watch(w: &W<'_>) -> R<Vec<Seen>> {
    let mut out = vec![];
    if !rules::resyncing(w.db, w.co, &["newsletter"], w.now).await? {
        let today = day_of(&w.tz, w.now);
        let rows = sqlx::query(
            "select x.*, (select c.title from wh.content c where c.company_id = $1::uuid and c.kind = 'issue' and (c.id::text = x.issue or c.ref = x.issue) limit 1) as title
               from (select m.dims->>'issue' as issue, min(m.day) as day,
                            coalesce(sum(m.value) filter (where m.metric = 'sends'), 0)::float8 as sends,
                            coalesce(sum(m.value) filter (where m.metric = 'opens'), 0)::float8 as opens,
                            coalesce(sum(m.value) filter (where m.metric = 'clicks'), 0)::float8 as clicks,
                            coalesce(sum(m.value) filter (where m.metric = 'unsubscribes'), 0)::float8 as unsubs
                       from wh.metrics_daily m
                      where m.company_id = $1::uuid and m.source = 'newsletter' and m.dims ? 'issue' and m.day <= $2 and m.day > $2 - 365
                      group by 1) x
              order by x.day desc limit 9",
        )
        .bind(w.co)
        .bind(today)
        .fetch_all(w.db)
        .await?;
        let sends: Vec<Send> = rows
            .iter()
            .map(|r| {
                let issue: String = r.get("issue");
                Send {
                    title: r
                        .get::<Option<String>, _>("title")
                        .unwrap_or_else(|| issue.clone()),
                    issue,
                    day: r.get("day"),
                    sends: r.get("sends"),
                    opens: r.get("opens"),
                    clicks: r.get("clicks"),
                    unsubs: r.get("unsubs"),
                }
            })
            .collect();
        if let Some(last) = sends.first().filter(|s| (today - s.day).num_days() <= 7) {
            let earlier: Vec<&Send> = sends[1..].iter().filter(|s| s.sends >= 50.0).collect();
            let when = mdm(
                &w.tz,
                DateTime::from_naive_utc_and_offset(
                    last.day.and_hms_opt(12, 0, 0).unwrap_or_default(),
                    Utc,
                ),
            );
            if last.sends >= 200.0 && earlier.len() >= 4 {
                let rel = th(w, "newsletter.openDrop") / 100.0;
                let g = Gate::new(rel, 0.0, 0.01);
                let open_rates: Vec<f64> = earlier.iter().map(|s| s.opens / s.sends).collect();
                let click_rates: Vec<f64> = earlier.iter().map(|s| s.clicks / s.sends).collect();
                let opens =
                    rules::changed(last.opens / last.sends, &open_rates, g).filter(|c| c.down());
                let clicks =
                    rules::changed(last.clicks / last.sends, &click_rates, g).filter(|c| c.down());
                if let Some((what, c)) = opens
                    .map(|c| ("opened", c))
                    .or(clicks.map(|c| ("clicked", c)))
                {
                    let rate = |x: f64| n((x * 1000.0).round() / 10.0);
                    let title = if what == "opened" {
                        msg(
                            "{issue} opened at {rate}%. Your usual is {usual}% ({sends} sends).",
                            &[
                                ("issue", last.title.clone().into()),
                                ("rate", rate(c.now)),
                                ("usual", rate(c.usual)),
                                ("sends", n(last.sends)),
                            ],
                        )
                    } else {
                        msg(
                            "{issue} got clicks from {rate}% of readers. Your usual is {usual}% ({sends} sends).",
                            &[
                                ("issue", last.title.clone().into()),
                                ("rate", rate(c.now)),
                                ("usual", rate(c.usual)),
                                ("sends", n(last.sends)),
                            ],
                        )
                    };
                    let why = msg(
                        "The send on {date} against your last {count} issues.",
                        &[
                            ("date", when.clone()),
                            ("count", n(earlier.len().min(8) as f64)),
                        ],
                    );
                    out.push(seen(
                        Card {
                            agent: "newsletter",
                            kind: "newsletter.openDrop",
                            subject: format!("issue:{}", last.issue),
                            name: last.title.clone(),
                            title,
                            why: why.clone(),
                            source: msg("from your newsletter", &[]),
                            action: open(
                                msg("Check sending setup", &[]),
                                "newsletter",
                                "issues",
                                json!({ "issue": last.issue }),
                            ),
                            paid: None,
                            urgent: false,
                            evidence: vec![ev("newsletter", &why, None)],
                        },
                        "down",
                        c.rel.abs(),
                    ));
                }
            }
            let floor = th(w, "newsletter.unsubSpike");
            if earlier.len() >= 3 {
                let mut prev: Vec<f64> = earlier.iter().map(|s| s.unsubs).collect();
                prev.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let usual = prev[prev.len() / 2];
                if last.unsubs >= floor && last.unsubs >= 2.0 * usual {
                    let why = msg(
                        "The send on {date} to {sends} people, against your last {count} issues.",
                        &[
                            ("date", when.clone()),
                            ("sends", n(last.sends)),
                            ("count", n(earlier.len().min(8) as f64)),
                        ],
                    );
                    out.push(seen(
                        Card {
                            agent: "newsletter",
                            kind: "newsletter.unsubSpike",
                            subject: format!("issue:{}", last.issue),
                            name: last.title.clone(),
                            title: msg(
                                "{issue} had {count} unsubscribes. Your usual is {usual}.",
                                &[
                                    ("issue", last.title.clone().into()),
                                    ("count", n(last.unsubs)),
                                    ("usual", n(usual)),
                                ],
                            ),
                            why: why.clone(),
                            source: msg("from your newsletter", &[]),
                            action: open(
                                msg("See the issue", &[]),
                                "newsletter",
                                "issues",
                                json!({ "issue": last.issue }),
                            ),
                            paid: None,
                            urgent: false,
                            evidence: vec![ev("newsletter", &why, None)],
                        },
                        "up",
                        last.unsubs / usual.max(1.0),
                    ));
                }
            }
        }
    }
    // One account, several readers clicking this week.
    let people = th(w, "newsletter.accountEngaged");
    let rows = sqlx::query(
        "select e.key as domain, coalesce(e.attrs->>'name', e.key) as name, count(distinct v.person_id) as people, count(*) as clicks, max(v.at) as last
           from wh.events v join entities e on e.id = v.account_id
          where v.company_id = $1::uuid and v.kind = 'newsletter_click' and v.at > $2 - interval '7 days' and v.at <= $2 and v.person_id is not null
          group by 1, 2 having count(distinct v.person_id) >= $3 order by 3 desc limit 10",
    )
    .bind(w.co)
    .bind(w.now)
    .bind(people as i64)
    .fetch_all(w.db)
    .await?;
    for r in &rows {
        let domain: String = r.get("domain");
        let name: String = r.get("name");
        let p: i64 = r.get("people");
        let c: i64 = r.get("clicks");
        let last: DateTime<Utc> = r.get("last");
        let why = msg(
            "{people} people from {name} clicked {clicks} links in the newsletter this week, the last {date}.",
            &[
                ("people", n(p as f64)),
                ("name", name.clone().into()),
                ("clicks", n(c as f64)),
                ("date", mdm(&w.tz, last)),
            ],
        );
        out.push(seen(
            Card {
                agent: "newsletter",
                kind: "newsletter.accountEngaged",
                subject: format!("account:{}", norm_domain(&domain)),
                name: name.clone(),
                title: msg(
                    "{count} people at {name} clicked your newsletter this week.",
                    &[("count", n(p as f64)), ("name", name.clone().into())],
                ),
                why: why.clone(),
                source: msg("from your newsletter", &[]),
                action: open(
                    msg("See the account", &[]),
                    "abm",
                    "account",
                    json!({ "domain": domain }),
                ),
                paid: None,
                urgent: false,
                evidence: vec![ev("newsletter", &why, Some(last))],
            },
            "up",
            p as f64,
        ));
    }
    Ok(out)
}
