//! Two suggestions that start the loop (find what to change, change it, find out whether it worked): searches that cost
//! money in Google Ads and bring nothing, and a connected tool nobody is improving yet. Each opens a chat with the ask
//! already said; nothing changes without a yes there.
use super::R;
use super::suggest::{Card, W, ev, open};
use crate::toolkit::js;
use gtm_core::i18n::{msg, msgn};
use serde_json::{Value, json};

const BLOCK_ASK: &str = "Which Google searches should we block? Look at what people typed that cost us money in the last 30 days and brought nothing. Leave out anything a real buyer could type, and show me one list to approve.";

/// Searches with two clicks or more and no conversion in 30 days, in an account that does get conversions (without any,
/// nobody can tell a bad search from a missing tag), when they are at least a twentieth of what searches cost.
pub async fn wasted_searches(w: &W<'_>) -> R<Vec<Card>> {
    let r: Option<(i64, f64, f64, f64, Option<String>)> = sqlx::query_as(
        "with t as (
           select dims->>'term' as term, sum(value) filter (where metric = 'term_spend') as spend,
                  sum(value) filter (where metric = 'term_clicks') as clicks, coalesce(sum(value) filter (where metric = 'term_conversions'), 0) as conv
             from wh.metrics_daily where company_id = $1::uuid and source = 'google_ads' and metric like 'term_%' and day > ($2::timestamptz)::date - 31
            group by 1)
         select count(*) filter (where conv = 0 and clicks >= 2), coalesce(sum(spend) filter (where conv = 0 and clicks >= 2), 0)::float8,
                coalesce(sum(spend), 0)::float8, coalesce(sum(conv), 0)::float8,
                (select cursor->>'currency' from wh.sources where company_id = $1::uuid and source = 'google_ads' and enabled)
           from t",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_optional(w.db)
    .await?;
    let Some((n, lost, all, conv, cur)) = r else {
        return Ok(vec![]);
    };
    if n < 3 || conv <= 0. || lost < all / 20. {
        return Ok(vec![]);
    }
    let amount = match cur.as_deref() {
        None | Some("" | "USD") => format!("${}", js::locale(js::round(lost))),
        Some(c) => format!("{} {c}", js::locale(js::round(lost))),
    };
    let title = msgn(
        n,
        "{count} Google search cost {amount} in 30 days and brought nothing",
        "{count} Google searches cost {amount} in 30 days and brought nothing",
        &[("amount", amount.into())],
    );
    let why = msg(
        "People typed them, clicked your ad and did nothing after. I'll pick the ones no buyer would type; you approve one list.",
        &[],
    );
    Ok(vec![Card {
        agent: "ads",
        kind: "ads.wastedSearches",
        subject: "account:google_ads".into(),
        name: String::new(),
        title,
        why: why.clone(),
        source: msg("from Google Ads", &[]),
        action: open(
            msg("See which to block", &[]),
            "ads",
            "",
            json!({ "ask": BLOCK_ASK }),
        ),
        paid: None,
        urgent: false,
        evidence: vec![ev("ads", &why, Some(w.now))],
    }])
}

/// The connected tools a loop can improve, in the order they're offered: (source, its name, whose work it is).
const LOOPS: &[(&str, &str, &str)] = &[
    ("google_ads", "Google Ads", "ads"),
    ("meta_ads", "Meta Ads", "ads"),
    ("linkedin_ads", "LinkedIn Ads", "ads"),
    ("search_console", "Search Console", "search"),
    ("google_analytics", "Google Analytics", "search"),
    ("clarity", "Microsoft Clarity", "search"),
];

/// "Google Ads is connected. Want it better every week?": one tool at a time, once it has numbers, never for one that
/// was turned down or whose agent already runs on repeat.
pub async fn start_loop(w: &W<'_>) -> R<Vec<Card>> {
    let ready: Vec<String> = sqlx::query_scalar(
        "select s.source from wh.sources s where s.company_id = $1::uuid and s.enabled and s.status not in ('failing', 'disconnected', 'paused')
            and exists (select 1 from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source and m.day > ($2::timestamptz)::date - 14)
            and not exists (select 1 from suggestions g where g.company_id = s.company_id and g.kind = 'chief.startLoop' and g.subject_key = 'loop:' || s.source and g.status in ('done', 'hidden'))
         union all
         select 'clarity' from added_tools a where a.company_id = $1::uuid and a.preset = 'clarity' and a.status = 'ok'
            and not exists (select 1 from suggestions g where g.company_id = a.company_id and g.kind = 'chief.startLoop' and g.subject_key = 'loop:clarity' and g.status in ('done', 'hidden'))",
    )
    .bind(w.co)
    .bind(w.now)
    .fetch_all(w.db)
    .await?;
    let busy: Vec<String> = sqlx::query_scalar(
        "select distinct s->>'agent' from goal_plans p, jsonb_array_elements(p.steps) s
          where p.company_id = $1::uuid and p.state in ('running', 'paused') and p.repeat is not null and s->>'agent' is not null",
    )
    .bind(w.co)
    .fetch_all(w.db)
    .await?;
    let Some((source, name, _)) = LOOPS
        .iter()
        .find(|l| ready.iter().any(|r| r == l.0) && !busy.iter().any(|b| b == l.2))
    else {
        return Ok(vec![]);
    };
    let v: [(&str, Value); 1] = [("tool", (*name).into())];
    let why = msg(
        "Each week I look for what to change, ask you once, change it, and two weeks later tell you whether it worked.",
        &[],
    );
    Ok(vec![Card {
        agent: "chief",
        kind: "chief.startLoop",
        subject: format!("loop:{source}"),
        name: String::new(),
        title: msg("{tool} is connected. Want it better every week?", &v),
        why: why.clone(),
        source: msg("from {tool}", &v),
        action: open(
            msg("Set it up", &[]),
            "chief",
            "",
            json!({ "ask": format!("Set up a weekly loop for {name}: find what to change, ask me, change it, then check whether it worked.") }),
        ),
        paid: None,
        urgent: false,
        evidence: vec![ev("chief", &why, Some(w.now))],
    }])
}
