//! ABM's views for a company with its own ABM (the app's `pipeline/abm-flow/views.ts` and the Library tables of
//! `pipeline/abm-flow/real.ts`): worked out from its ABM document, never from the older warehouse records (those are
//! the demo company's). Same shapes as the builder's, with the document's words mapped onto them:
//!   tier ← the account's priority (1:1 = 1, 1:few = 2, else 3); stage ← target…won; role "Technical" → "Technical
//!   evaluator"; a play's channel ← the stage it works on (moved and spend are 0); results keep no weekly series.
use super::kit::{a, count, g, is, jn, normalize, usd2};
use super::{Error, R};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

/// The views a company's own ABM answers (the rest stay on the builder).
pub const VIEWS: &[&str] = &[
    "abm.accounts",
    "abm.people",
    "abm.signals",
    "abm.stageChanges",
    "abm.work",
    "abm.needs",
    "abm.plays",
    "abm.buyingGroups",
    "abm.results",
    "abm.spend",
    "abm.candidates",
    "abm.ourAds",
    "abm.adsByAccount",
    "abm.connections",
];
pub const THINGS: &[&str] = &["abm.group", "abm.play"];
pub const LISTS: &[&str] = &["abm.list.accounts", "abm.list.people", "abm.list.group"];

/// Where each of ABM's Flows › Tools is done for a company with its own ABM.
pub fn tool_panel(id: &str) -> Option<&'static str> {
    match id {
        "abm.tool.group" => Some("Buying groups › Find the missing roles"),
        "abm.tool.research" => Some("Accounts › an account › Run a check now"),
        "abm.tool.visits" => Some("Website visits"),
        _ => None,
    }
}

const PER_PERSON: f64 = 0.4;
const DAY: f64 = 86_400_000.0;
const ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical evaluator",
    "User",
    "Procurement",
];
const STAGES: [&str; 6] = [
    "Target",
    "Aware",
    "Interested",
    "Sales ready",
    "Opportunity",
    "Won",
];

/// The company's ABM document and its version (None before ABM is set up).
pub async fn doc(db: &PgPool, company: &str) -> R<(Option<Value>, i64)> {
    let r: Option<(Value, i32)> =
        sqlx::query_as("select doc, version from abm_flow where company_id = $1")
            .bind(company)
            .fetch_optional(db)
            .await?;
    Ok(match r {
        Some((d, v)) if v != 0 => (Some(d), i64::from(v)),
        _ => (None, 0),
    })
}

fn hash(v: &Value) -> i64 {
    i64::from(super::super::js_hash(&crate::wh::store::stringify(v)))
}
fn time(v: &Value) -> f64 {
    crate::abm_flow::js::time(v)
}
fn recent(iso: &Value, days: f64, now: f64) -> bool {
    js::truthy(iso) && now - time(iso) < days * DAY
}
fn stage_label(s: &Value) -> Option<&'static str> {
    Some(match s.as_str()? {
        "target" => "Target",
        "aware" => "Aware",
        "interested" => "Interested",
        "sales" => "Sales working",
        "opportunity" => "Opportunity",
        "won" => "Won",
        _ => return None,
    })
}
/// `stageOf`: the document's stage in the screens' words.
fn stage_of(s: &Value) -> Option<&'static str> {
    if is(s, "sales") {
        Some("Sales ready")
    } else {
        stage_label(s)
    }
}
fn opt(s: Option<&str>) -> Option<Value> {
    s.map(|x| json!(x))
}
fn tier_of(acc: &Value) -> i64 {
    match g(acc, "priority").as_str() {
        Some("1:1") => 1,
        Some("1:few") => 2,
        _ => 3,
    }
}
fn role_of(r: &Value) -> Value {
    if is(r, "Technical") {
        json!("Technical evaluator")
    } else if r.is_null() {
        json!("")
    } else {
        r.clone()
    }
}
fn live_signals(acc: &Value) -> Vec<&Value> {
    a(g(acc, "signals"))
        .iter()
        .filter(|s| !js::truthy(g(s, "ignored")))
        .collect()
}
fn kind_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "demo" => "Demo request or reply",
        "pricing" => "Pricing or demo page",
        "strong" => "Integrations or security page",
        "content" => "Report download or webinar",
        "ad" => "Ad click",
        "seen" => "Saw an ad (adds nothing)",
        "hiring" => "Hiring for the role",
        "found" => "Research finding (adds nothing)",
        "other" => "Blog or other page",
        _ => return None,
    })
}
fn tag_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "engaged_post" => "Engaged with a post",
        "new_team" => "Building a new team",
        "g2" => "G2 buyer intent",
        "event" => "On an event list",
        _ => return None,
    })
}
fn strength(s: &Value) -> &'static str {
    let k = g(s, "kind");
    if is(k, "demo") || is(k, "pricing") {
        "Strong"
    } else if ["strong", "content", "ad", "hiring"]
        .iter()
        .any(|x| is(k, x))
        || js::truthy(g(s, "tag"))
    {
        "Medium"
    } else {
        "Light"
    }
}

/// `Math.min`/`Math.max` as JavaScript does them (NaN wins).
fn jmin(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else {
        x.min(y)
    }
}
fn jmax(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        f64::NAN
    } else {
        x.max(y)
    }
}
fn num(v: &Value) -> f64 {
    super::kit::n(v)
}
/// The engagement score (`lib/abm-engine.ts` score): every counted signal's points for who it was, fading with age,
/// each kind capped per week; at most 100.
fn score(rules: &Value, acc: &Value, now: f64) -> f64 {
    let age = |iso: &Value| jmax(0.0, (now - time(iso)) / DAY);
    let still = |iso: &Value| {
        let d = age(iso);
        let (full, half, gone) = (
            num(g(rules, "fullDays")),
            num(g(rules, "halfDays")),
            num(g(rules, "goneDays")),
        );
        if d <= full {
            1.0
        } else if d <= half {
            1.0 - 0.5 * ((d - full) / (half - full))
        } else if d <= gone {
            0.5 * (1.0 - (d - half) / (gone - half))
        } else {
            0.0
        }
    };
    let who = |s: &Value| {
        let r = g(s, "role");
        if is(r, "anonymous") {
            num(g(rules, "anonymous"))
        } else if is(r, "none") || !js::truthy(r) {
            num(g(rules, "noRole"))
        } else {
            num(g(rules, "role"))
        }
    };
    let counted = |s: &Value| {
        let m = g(s, "match");
        !js::truthy(g(s, "ignored"))
            && (m.is_null() || num(m) >= num(g(rules, "matchMin")) || js::truthy(g(s, "confirmed")))
    };
    let mut sig: Vec<&Value> = a(g(acc, "signals")).iter().collect();
    sig.sort_by(|x, y| {
        let (p, q) = (g(x, "at"), g(y, "at"));
        match (p.as_str(), q.as_str()) {
            (Some(p), Some(q)) if p < q => std::cmp::Ordering::Less,
            _ => std::cmp::Ordering::Greater,
        }
    });
    let mut used: Vec<(String, f64)> = vec![];
    let mut total = 0.0;
    for s in sig {
        if !counted(s) {
            continue;
        }
        let base = {
            let p = g(g(rules, "points"), &js::tpl(g(s, "kind")));
            if p.is_null() { 0.0 } else { num(p) }
        };
        let raw = base * who(s);
        let wk = format!(
            "{}:{}",
            js::tpl(g(s, "kind")),
            js::num_str((age(g(s, "at")) / 7.0).floor())
        );
        let before = used.iter().find(|(k, _)| *k == wk).map_or(0.0, |x| x.1);
        let room = jmax(0.0, num(g(rules, "weeklyCap")) - before);
        let take = jmin(raw, room);
        match used.iter_mut().find(|(k, _)| *k == wk) {
            Some(x) => x.1 = before + take,
            None => used.push((wk, before + take)),
        }
        total += js::round(take * still(g(s, "at")));
    }
    jmin(100.0, total)
}

fn missing_at(acc: &Value) -> Vec<Value> {
    let have: Vec<Value> = a(g(acc, "people"))
        .iter()
        .map(|p| role_of(g(p, "role")))
        .collect();
    ROLES
        .iter()
        .filter(|r| !have.iter().any(|h| is(h, r)))
        .map(|r| json!(r))
        .collect()
}
fn account_of(d: &Value, acc: &Value, now: f64) -> Value {
    let sigs = live_signals(acc);
    let rules = if g(d, "rules").is_null() {
        crate::abm_flow::engine::default_rules()
    } else {
        g(d, "rules").clone()
    };
    let people = a(g(acc, "people"));
    let employees = g(acc, "employees");
    let icp = a(g(acc, "icps")).first().unwrap_or(&Value::Null);
    let or_blank = |v: &Value| if v.is_null() { json!("") } else { v.clone() };
    let mut pairs: Vec<(&str, Option<Value>)> = vec![
        ("id", super::kit::def(g(acc, "id"))),
        ("name", super::kit::def(g(acc, "name"))),
        ("domain", super::kit::def(g(acc, "domain"))),
        ("icp", Some(or_blank(icp))),
        ("tier", Some(json!(tier_of(acc)))),
        ("owner", Some(or_blank(g(acc, "owner")))),
        ("stage", opt(stage_of(g(acc, "stage")))),
        ("score", Some(jn(score(&rules, acc, now)))),
        (
            "week",
            Some(json!(
                sigs.iter().filter(|s| recent(g(s, "at"), 7.0, now)).count()
            )),
        ),
        ("people", Some(json!(people.len()))),
        (
            "engaged",
            Some(json!(count(people, |p| is(g(p, "engagement"), "engaged")))),
        ),
        (
            "size",
            Some(json!(if js::truthy(employees) {
                format!(
                    "{} people",
                    super::kit::locale(employees).unwrap_or_default()
                )
            } else {
                String::new()
            })),
        ),
        ("city", Some(or_blank(g(acc, "place")))),
        ("signals", Some(json!(sigs.len()))),
    ];
    if js::truthy(g(acc, "deal")) {
        pairs.push(("flag", Some(json!("Open deal"))));
    }
    if js::truthy(g(g(acc, "picked"), "why")) {
        pairs.push(("why", Some(g(g(acc, "picked"), "why").clone())));
    }
    pairs.push(("spark", Some(json!([]))));
    pairs.push(("lastTouch", Some(or_blank(g(acc, "latest")))));
    pairs.push(("spend", Some(or_blank_num(g(g(acc, "ads"), "spend")))));
    super::kit::obj(pairs)
}
fn or_blank_num(v: &Value) -> Value {
    if v.is_null() { json!(0) } else { v.clone() }
}
fn person_of(acc: &Value, p: &Value) -> Value {
    let latest = g(p, "latest");
    let eng = g(p, "engagement");
    let or = |d: &str| {
        if js::truthy(latest) {
            latest.clone()
        } else {
            json!(d)
        }
    };
    let mut pairs: Vec<(&str, Option<Value>)> = vec![
        ("id", super::kit::def(g(p, "id"))),
        ("name", super::kit::def(g(p, "name"))),
        ("title", super::kit::def(g(p, "title"))),
        ("role", Some(role_of(g(p, "role")))),
        ("account", super::kit::def(g(acc, "id"))),
    ];
    if is(eng, "engaged") {
        pairs.push(("engaged", Some(or("Engaged"))));
    }
    pairs.push((
        "touch",
        Some(if is(eng, "reached") {
            or("Reached")
        } else if is(eng, "engaged") {
            or("Engaged")
        } else {
            json!("—")
        }),
    ));
    pairs.push(("source", super::kit::def(g(p, "source"))));
    pairs.push((
        "email",
        Some(json!(if js::truthy(g(p, "email")) {
            if g(p, "emailOk") == &json!(false) {
                "catch-all"
            } else {
                "verified"
            }
        } else {
            "none"
        })),
    ));
    super::kit::obj(pairs)
}
fn signal_of(acc: &Value, s: &Value) -> Value {
    let tag = g(s, "tag");
    let kind = g(s, "kind");
    let ty = if js::truthy(tag) {
        opt(tag_label(&js::tpl(tag)))
    } else {
        opt(kind_label(&js::tpl(kind))).or_else(|| super::kit::def(kind))
    };
    let date = if g(s, "eventAt").is_null() {
        g(s, "at")
    } else {
        g(s, "eventAt")
    };
    super::kit::obj(vec![
        ("id", super::kit::def(g(s, "id"))),
        ("type", ty),
        ("account", super::kit::def(g(acc, "id"))),
        ("text", super::kit::def(g(s, "what"))),
        ("date", super::kit::def(date)),
        ("source", super::kit::def(g(s, "source"))),
        ("strength", Some(json!(strength(s)))),
    ])
}
fn changes_of(acc: &Value) -> Vec<Value> {
    let h = a(g(acc, "history"));
    h.iter()
        .enumerate()
        .skip(1)
        .map(|(i, m)| {
            let by = js::tpl(g(m, "by")).to_lowercase();
            let who = if by.contains("hubspot") {
                "From HubSpot"
            } else if [
                "auto", "rule", "engine", "agent", "worker", "playbook", "abm",
            ]
            .iter()
            .any(|w| by.contains(w))
            {
                "Automatic"
            } else {
                "By a person"
            };
            super::kit::obj(vec![
                ("id", Some(json!(format!("{}-{i}", js::tpl(g(acc, "id")))))),
                ("account", super::kit::def(g(acc, "id"))),
                ("from", opt(stage_of(g(&h[i - 1], "to")))),
                ("to", opt(stage_of(g(m, "to")))),
                ("when", super::kit::def(g(m, "at"))),
                ("by", Some(json!(who))),
                ("why", super::kit::def(g(m, "why"))),
            ])
        })
        .collect()
}
fn group_of(acc: &Value) -> Value {
    let ppl: Vec<Value> = a(g(acc, "people"))
        .iter()
        .map(|p| person_of(acc, p))
        .collect();
    let missing = missing_at(acc);
    let engaged: Vec<&Value> = ppl.iter().filter(|p| js::truthy(g(p, "engaged"))).collect();
    let latest = engaged.first().map_or(Value::Null, |e| {
        let what = js::tpl(g(e, "engaged"));
        json!({ "name": g(e, "name"), "what": what.split(" · ").next().unwrap_or("") })
    });
    super::kit::obj(vec![
        ("id", super::kit::def(g(acc, "id"))),
        ("name", super::kit::def(g(acc, "name"))),
        ("domain", super::kit::def(g(acc, "domain"))),
        ("found", Some(json!(ppl.len()))),
        ("engaged", Some(json!(engaged.len()))),
        ("missing", Some(json!(missing.len()))),
        ("rolesFound", Some(json!(ROLES.len() - missing.len()))),
        ("rolesTotal", Some(json!(ROLES.len()))),
        ("missingRoles", Some(Value::Array(missing.clone()))),
        ("latest", Some(latest)),
        (
            "verified",
            Some(json!(count(&ppl, |p| is(g(p, "email"), "verified")))),
        ),
        (
            "findPrice",
            Some(json!(usd2(missing.len() as f64 * PER_PERSON))),
        ),
    ])
}
fn reached(p: &Value) -> usize {
    match g(p, "cells") {
        Value::Object(m) => m.len(),
        Value::Array(x) => x.len(),
        Value::String(s) => s.encode_utf16().count(),
        _ => 0,
    }
}
fn play_row(p: &Value) -> Value {
    super::kit::obj(vec![
        ("id", super::kit::def(g(p, "id"))),
        ("play", super::kit::def(g(p, "name"))),
        ("channel", opt(stage_label(g(p, "stage")))),
        ("reached", Some(json!(reached(p)))),
        ("moved", Some(json!(0))),
        ("spend", Some(json!(0))),
        ("per", Some(json!(0))),
    ])
}
/// What needs a person in the company's ABM, and what's running (`lib/abm-needs.ts`).
fn needs(d: &Value) -> Vec<(&'static str, String, &'static str, &'static str)> {
    let accounts = a(g(d, "accounts"));
    let mut out = vec![];
    let line = super::super::chief::count_line;
    let hand = count(accounts, |x| {
        let h = g(x, "handoff");
        js::truthy(h) && !js::truthy(g(h, "accepted")) && !js::truthy(g(h, "notNow"))
    });
    if hand > 0 {
        out.push((
            "handoff",
            format!("{} waiting", line(hand, "hand-off")),
            "Open hand-offs",
            "handoff",
        ));
    }
    let drafts = count(a(g(d, "asks")), |k| is(g(k, "status"), "waiting"));
    if drafts > 0 {
        out.push((
            "emails",
            format!("{} to review", line(drafts, "draft")),
            "Review drafts",
            "emails",
        ));
    }
    let ads = count(a(g(d, "creatives")), |c| is(g(c, "status"), "waiting"));
    if ads > 0 {
        out.push((
            "ads",
            format!("{} to approve", line(ads, "ad")),
            "Review ads",
            "ads",
        ));
    }
    if !accounts.is_empty() && !js::truthy(g(g(g(d, "plan"), "signed"), "marketing")) {
        out.push((
            "plan",
            "The plan isn't signed".into(),
            "Open the plan",
            "plan",
        ));
    }
    let stuck = count(accounts, super::super::chief::is_stuck);
    if stuck > 0 {
        out.push((
            "monday",
            format!("{} stuck", line(stuck, "account")),
            "Open Monday review",
            "monday",
        ));
    }
    if accounts.is_empty() {
        out.push((
            "accounts",
            "No target accounts yet".into(),
            "Add accounts",
            "candidates",
        ));
    }
    out
}
fn running(d: &Value) -> Vec<String> {
    let accounts = a(g(d, "accounts"));
    let line = super::super::chief::count_line;
    let people = count(accounts, |x| js::truthy(g(x, "peopleAsked")));
    let checks = count(accounts, |x| js::truthy(g(x, "checkAsked")));
    let writing = count(a(g(d, "asks")), |k| is(g(k, "status"), "writing"));
    [
        if js::truthy(g(g(d, "sync"), "fitsAsked")) {
            "Finding companies that fit your ICPs".to_owned()
        } else {
            String::new()
        },
        if people > 0 {
            format!("Finding people at {}", line(people, "account"))
        } else {
            String::new()
        },
        if checks > 0 {
            format!("Research on {}", line(checks, "account"))
        } else {
            String::new()
        },
        if writing > 0 {
            format!("{} being written by your AI", line(writing, "draft"))
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect()
}
fn spend_rows(d: &Value) -> Vec<Value> {
    a(g(d, "campaigns"))
        .iter()
        .map(|c| {
            let st = g(c, "status");
            let committed = if is(st, "live") || is(st, "ready") {
                num(g(c, "daily")) * 30.0
            } else {
                0.0
            };
            super::kit::obj(vec![
                ("id", super::kit::def(g(c, "id"))),
                ("what", super::kit::def(g(c, "name"))),
                ("committed", Some(jn(committed))),
                ("spent", super::kit::def(g(c, "spend"))),
                ("left", Some(jn(jmax(0.0, committed - num(g(c, "spend")))))),
            ])
        })
        .collect()
}
fn sum_key(rows: &[Value], k: &str) -> Value {
    jn(rows.iter().fold(0.0, |s, r| s + num(g(r, k))))
}
fn by_date_desc(rows: &mut [Value], k: &str) {
    rows.sort_by(|x, y| {
        let d = time(g(y, k)) - time(g(x, k));
        d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// One view's summary and rows from the document.
fn make(d: &Value, id: &str, now: f64) -> (Value, Vec<Value>) {
    let accounts = a(g(d, "accounts"));
    match id {
        "abm.accounts" => {
            let rows: Vec<Value> = accounts
                .iter()
                .map(|x| {
                    super::kit::with(
                        &account_of(d, x, now),
                        vec![("missingRoles", Value::Array(missing_at(x)))],
                    )
                })
                .collect();
            let gaps: usize = rows.iter().map(|r| a(&r["missingRoles"]).len()).sum();
            let st = |s: &str| count(&rows, |x| is(g(x, "stage"), s));
            (
                json!({
                    "total": rows.len(), "salesReady": st("Sales ready"), "opportunity": st("Opportunity"), "warmer": count(&rows, |x| num(g(x, "week")) > 0.0),
                    "byTier": ([1, 2, 3].iter().map(|t| json!({ "tier": t, "count": count(&rows, |x| g(x, "tier") == &json!(t)) })).collect::<Vec<_>>()),
                    "byStage": STAGES.iter().map(|s| json!({ "stage": s, "count": st(s) })).collect::<Vec<_>>(),
                    "gaps": gaps, "gapAccounts": count(&rows, |x| !a(g(x, "missingRoles")).is_empty()),
                    "findPrice": "$0.76", "findGapsPrice": usd2(gaps as f64 * PER_PERSON), "findAllPrice": usd2(rows.len() as f64 * PER_PERSON),
                }),
                rows,
            )
        }
        "abm.people" => {
            let rows: Vec<Value> = accounts
                .iter()
                .flat_map(|x| a(g(x, "people")).iter().map(move |p| person_of(x, p)))
                .collect();
            (
                json!({ "total": rows.len(), "byRole": ROLES.iter().map(|r| json!({ "role": r, "count": count(&rows, |p| is(g(p, "role"), r)) })).collect::<Vec<_>>() }),
                rows,
            )
        }
        "abm.signals" => {
            let mut rows: Vec<Value> = accounts
                .iter()
                .flat_map(|x| live_signals(x).into_iter().map(move |s| signal_of(x, s)))
                .collect();
            by_date_desc(&mut rows, "date");
            (json!({ "total": rows.len() }), rows)
        }
        "abm.stageChanges" => {
            let mut rows: Vec<Value> = accounts.iter().flat_map(changes_of).collect();
            by_date_desc(&mut rows, "when");
            (json!({ "total": rows.len() }), rows)
        }
        "abm.work" => {
            let mut rows: Vec<Value> = needs(d).into_iter().map(|(id, title, button, open)| json!({ "id": id, "group": "needs", "title": title, "sub": "", "primary": button, "state": open })).collect();
            rows.extend(running(d).into_iter().enumerate().map(|(i, t)| json!({ "id": format!("running-{i}"), "group": "running", "title": t, "sub": "" })));
            let c = |grp: &str| count(&rows, |w| is(g(w, "group"), grp));
            (
                json!({ "needs": c("needs"), "running": c("running"), "waiting": 0, "scheduled": 0, "done": 0 }),
                rows,
            )
        }
        "abm.needs" => {
            let rows: Vec<Value> = needs(d).into_iter().map(|(id, title, button, open)| json!({ "id": id, "title": title, "sub": "", "primary": button, "go": open })).collect();
            (json!({ "total": rows.len() }), rows)
        }
        "abm.plays" => {
            let rows: Vec<Value> = a(g(d, "plays")).iter().map(play_row).collect();
            (
                json!({ "plays": rows.len(), "moved": 0, "spend": 0, "cheapest": null }),
                rows,
            )
        }
        "abm.buyingGroups" => {
            let rows: Vec<Value> = accounts
                .iter()
                .filter(|x| !a(g(x, "people")).is_empty())
                .map(group_of)
                .collect();
            let missing = rows.iter().fold(0.0, |s, r| s + num(g(r, "missing")));
            (
                json!({ "groups": rows.len(), "people": sum_key(&rows, "found"), "engaged": sum_key(&rows, "engaged"), "missing": jn(missing), "findPrice": usd2(missing * PER_PERSON) }),
                rows,
            )
        }
        "abm.results" => {
            let sp = spend_rows(d);
            (
                json!({
                    "worked": a(g(d, "plays")).iter().map(play_row).collect::<Vec<_>>(), "last": 0, "change": 0, "lift": 0,
                    "moved": accounts.iter().map(|x| a(g(x, "history")).iter().skip(1).filter(|m| recent(g(m, "at"), 30.0, now)).count()).sum::<usize>(),
                    "plays": a(g(d, "plays")).len(),
                    "salesReady": count(accounts, |x| is(g(x, "stage"), "sales")), "opportunity": count(accounts, |x| is(g(x, "stage"), "opportunity")),
                    "spent": sum_key(&sp, "spent"), "committed": sum_key(&sp, "committed"),
                    "signals": accounts.iter().map(|x| live_signals(x).len()).sum::<usize>(),
                }),
                vec![],
            )
        }
        "abm.spend" => {
            let rows = spend_rows(d);
            (
                json!({ "spent": sum_key(&rows, "spent"), "committed": sum_key(&rows, "committed") }),
                rows,
            )
        }
        "abm.candidates" => {
            let finds = a(g(d, "finds"));
            let cands = a(g(d, "candidates"));
            let rows: Vec<Value> = cands
                .iter()
                .map(|c| {
                    let fit = {
                        let f0 = super::kit::find(finds, |f| {
                            js::strict_eq(g(f, "domain"), g(c, "domain"))
                        });
                        let x = g(f0, "fit");
                        if x.is_null() { json!(0) } else { x.clone() }
                    };
                    let icp = a(g(c, "icps"))
                        .first()
                        .cloned()
                        .filter(|v| !v.is_null())
                        .unwrap_or_else(|| json!(""));
                    let mut pairs: Vec<(&str, Option<Value>)> = vec![
                        ("id", super::kit::def(g(c, "id"))),
                        ("name", super::kit::def(g(c, "name"))),
                        ("domain", super::kit::def(g(c, "domain"))),
                        ("icp", Some(icp)),
                        ("fit", Some(fit)),
                        ("why", super::kit::def(g(c, "why"))),
                        ("signals", Some(json!("—"))),
                    ];
                    if !js::truthy(g(c, "fits")) {
                        pairs.push((
                            "flag",
                            Some(if js::truthy(g(c, "whyNot")) {
                                g(c, "whyNot").clone()
                            } else {
                                json!("Not a fit")
                            }),
                        ));
                    }
                    if js::truthy(g(c, "decision")) {
                        pairs.push(("agree", Some(g(c, "decision").clone())));
                    }
                    super::kit::obj(pairs)
                })
                .collect();
            let kept = count(cands, |c| {
                js::truthy(g(c, "fits")) && !is(g(c, "decision"), "dropped")
            });
            (json!({ "total": rows.len(), "kept": kept }), rows)
        }
        "abm.ourAds" => {
            let rows: Vec<Value> = a(g(d, "creatives"))
                .iter()
                .map(|c| {
                    let intro = if g(c, "intro").is_null() {
                        g(c, "sub")
                    } else {
                        g(c, "intro")
                    };
                    super::kit::obj(vec![
                        ("id", super::kit::def(g(c, "id"))),
                        ("who", super::kit::def(g(c, "name"))),
                        ("headline", super::kit::def(g(c, "headline"))),
                        ("intro", super::kit::def(intro)),
                        (
                            "pic",
                            Some(if g(c, "img").is_null() {
                                json!("")
                            } else {
                                g(c, "img").clone()
                            }),
                        ),
                        (
                            "accounts",
                            Some(json!(if js::truthy(g(c, "accountId")) { 1 } else { 0 })),
                        ),
                    ])
                })
                .collect();
            (json!({ "total": rows.len() }), rows)
        }
        "abm.adsByAccount" => {
            let rows: Vec<Value> = accounts
                .iter()
                .filter(|x| js::truthy(g(x, "ads")))
                .map(|x| {
                    let ads = g(x, "ads");
                    let mut pairs = vec![
                        ("id", super::kit::def(g(x, "id"))),
                        ("name", super::kit::def(g(x, "name"))),
                        ("imp", super::kit::def(g(ads, "impressions"))),
                        ("clicks", super::kit::def(g(ads, "clicks"))),
                        ("spend", super::kit::def(g(ads, "spend"))),
                    ];
                    if num(g(ads, "impressions")) < 1000.0 {
                        pairs.push(("low", Some(json!(true))));
                    }
                    super::kit::obj(pairs)
                })
                .collect();
            (json!({ "total": rows.len() }), rows)
        }
        "abm.connections" => {
            let c = g(g(d, "setup"), "connected");
            let rows: Vec<Value> = [
                ("HubSpot", "Accounts, deals and owners", "hubspot"),
                ("Slack", "Hand-offs and the weekly review", "slack"),
                ("Website tag", "Which companies visit your site", "tag"),
                ("LinkedIn", "Company ads and engagement", "linkedin"),
            ]
            .iter()
            .map(|(tool, line, k)| json!({ "tool": tool, "line": line, "state": if js::truthy(g(c, k)) { "on" } else { "off" } }))
            .collect();
            (
                json!({ "total": rows.len(), "on": count(&rows, |r| is(g(r, "state"), "on")) }),
                rows,
            )
        }
        _ => (Value::Null, vec![]),
    }
}
/// Before ABM is set up there's nothing of the company's: the same shapes, empty.
fn blank() -> Value {
    json!({ "accounts": [], "plays": [], "candidates": [], "finds": [], "campaigns": [], "creatives": [], "setup": { "connected": { "hubspot": false, "slack": false, "tag": false, "linkedin": false } }, "plan": { "signed": {} } })
}
/// Every row in one page; the version is the document's (with what was asked).
fn page_out(
    id: &str,
    version: i64,
    extra: &Value,
    since: Option<i64>,
    summary: Value,
    rows: Vec<Value>,
) -> Value {
    let v = hash(&json!([id, version, extra]));
    if since == Some(v) {
        return super::super::same(v);
    }
    let mut out = json!({ "version": v, "summary": summary, "rows": rows, "nextCursor": null, "updatedAt": super::super::now_iso() });
    normalize(&mut out);
    out
}
fn now() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}

/// One of [`VIEWS`] for a company with its own ABM.
pub async fn view(
    db: &PgPool,
    company: &str,
    id: &str,
    params: &Value,
    since: Option<i64>,
) -> R<Value> {
    let (d, version) = doc(db, company).await?;
    let v = hash(&json!([id, version, params]));
    if since == Some(v) {
        return Ok(super::super::same(v));
    }
    let d = d.unwrap_or_else(blank);
    let (summary, rows) = make(&d, id, now());
    Ok(page_out(id, version, params, since, summary, rows))
}

/// abm.group (an account's buying group) and abm.play (a play and its accounts) for a company with its own ABM.
pub async fn thing(
    db: &PgPool,
    company: &str,
    kind: &str,
    id: &str,
    since: Option<i64>,
) -> R<super::Found> {
    let (d, version) = doc(db, company).await?;
    let idv = json!(id);
    let none = |what: &str| format!("{what} isn't in ABM");
    let Some(d) = d else {
        return Ok(Err(none(if kind == "abm.group" {
            "That account"
        } else {
            "That play"
        })));
    };
    let accounts = a(g(&d, "accounts"));
    match kind {
        "abm.group" => {
            let acc = super::kit::find(accounts, |x| js::strict_eq(g(x, "id"), &idv));
            if acc.is_null() {
                return Ok(Err(none("That account")));
            }
            let gr = group_of(acc);
            let ppl: Vec<Value> = a(g(acc, "people"))
                .iter()
                .map(|p| person_of(acc, p))
                .collect();
            let summary = json!({
                "account": account_of(&d, acc, now()), "people": gr["found"], "rolesFound": gr["rolesFound"], "rolesTotal": gr["rolesTotal"],
                "missing": gr["missingRoles"], "engaged": gr["engaged"], "verified": gr["verified"],
                "touched": count(&ppl, |p| !is(g(p, "touch"), "—")), "findPrice": gr["findPrice"],
            });
            Ok(Ok(page_out(kind, version, &idv, since, summary, ppl)))
        }
        "abm.play" => {
            let p = super::kit::find(a(g(&d, "plays")), |x| js::strict_eq(g(x, "id"), &idv));
            if p.is_null() {
                return Ok(Err(none("That play")));
            }
            let ids: Vec<String> = match g(p, "cells") {
                Value::Object(m) => m.keys().cloned().collect(),
                Value::Array(x) => (0..x.len()).map(|i| i.to_string()).collect(),
                _ => vec![],
            };
            let rows: Vec<Value> = ids
                .iter()
                .filter_map(|aid| accounts.iter().find(|x| is(g(x, "id"), aid)))
                .map(|x| {
                    super::kit::obj(vec![
                        ("id", super::kit::def(g(x, "id"))),
                        ("name", super::kit::def(g(x, "name"))),
                        ("tier", Some(json!(tier_of(x)))),
                        ("stage", opt(stage_of(g(x, "stage")))),
                        ("moved", Some(json!(false))),
                        ("spend", Some(json!(0))),
                    ])
                })
                .collect();
            let steps: Vec<Value> = a(g(p, "steps"))
                .iter()
                .map(|s| g(s, "name").clone())
                .collect();
            let summary =
                json!({ "play": play_row(p), "steps": steps, "movedShare": 0, "perReached": 0 });
            Ok(Ok(page_out(kind, version, &idv, since, summary, rows)))
        }
        _ => Err(Error::Other(format!("No item kind {kind}"))),
    }
}

/// Library › Accounts and People as tables: the accounts and buying groups ABM's screens show.
pub async fn list(db: &PgPool, company: &str, id: &str, q: &Value, since: Option<i64>) -> R<Value> {
    let (d, version) = doc(db, company).await?;
    let params = g(q, "params");
    let v = hash(&json!([
        id,
        version,
        if params.is_null() {
            json!({})
        } else {
            params.clone()
        }
    ]));
    if since == Some(v) {
        return Ok(super::super::same(v));
    }
    let d = d.unwrap_or_else(blank);
    let accounts = a(g(&d, "accounts"));
    let col = |id: &str, label: &str, kind: &str, width: i64, num: bool| {
        let mut c = json!({ "id": id, "label": label, "kind": kind, "width": width });
        if num {
            c["num"] = json!(true);
        }
        c
    };
    let dash = |v: &Value| {
        if js::truthy(v) {
            v.clone()
        } else {
            json!("–")
        }
    };
    let (name, noun, columns, all): (String, [&str; 2], Vec<Value>, Vec<Value>) =
        if id == "abm.list.accounts" {
            let all = accounts
                .iter()
                .map(|x| {
                    super::kit::obj(vec![
                        ("name", super::kit::def(g(x, "name"))),
                        ("domain", super::kit::def(g(x, "domain"))),
                        ("stage", opt(stage_label(g(x, "stage")))),
                        ("owner", Some(dash(g(x, "owner")))),
                        ("people", Some(json!(a(g(x, "people")).len().to_string()))),
                        ("signals", Some(json!(live_signals(x).len().to_string()))),
                    ])
                })
                .collect();
            (
                "All target accounts".into(),
                ["account", "accounts"],
                vec![
                    col("name", "Account", "text", 220, false),
                    col("domain", "Website", "url", 180, false),
                    col("stage", "Stage", "pick", 130, false),
                    col("owner", "Owner", "text", 120, false),
                    col("people", "Buying group", "number", 120, true),
                    col("signals", "Signals", "number", 90, true),
                ],
                all,
            )
        } else {
            let only: Vec<&Value> = if id == "abm.list.group" {
                accounts
                    .iter()
                    .filter(|x| js::strict_eq(g(x, "id"), g(params, "account")))
                    .collect()
            } else {
                accounts.iter().collect()
            };
            let name = if id == "abm.list.group" {
                format!(
                    "{} buying group",
                    only.first().map_or_else(
                        || "Account".to_owned(),
                        |x| if g(x, "name").is_null() {
                            "Account".to_owned()
                        } else {
                            js::tpl(g(x, "name"))
                        }
                    )
                )
            } else {
                "Every buying group".into()
            };
            let all = only
                .iter()
                .flat_map(|x| {
                    a(g(x, "people")).iter().map(move |p| {
                        let role = g(p, "role");
                        super::kit::obj(vec![
                            ("name", super::kit::def(g(p, "name"))),
                            ("account", super::kit::def(g(x, "name"))),
                            (
                                "role",
                                Some(if role.is_null() {
                                    json!("–")
                                } else {
                                    role.clone()
                                }),
                            ),
                            ("title", Some(dash(g(p, "title")))),
                        ])
                    })
                })
                .collect();
            (
                name,
                ["person", "people"],
                vec![
                    col("name", "Person", "text", 180, false),
                    col("account", "Account", "text", 200, false),
                    col("role", "Role", "pick", 150, false),
                    col("title", "Title", "text", 220, false),
                ],
                all,
            )
        };
    let cursor = g(q, "cursor");
    let from = {
        let x = if cursor.is_null() {
            0.0
        } else {
            js::to_number(cursor)
        };
        if x.is_nan() { 0.0 } else { x }
    };
    let page_rows: Vec<Value> = super::kit::slice(&all, from, Some(from + 50.0))
        .into_iter()
        .enumerate()
        .map(|(i, cells)| json!({ "id": format!("r{}", js::num_str(from + i as f64 + 1.0)), "cells": cells }))
        .collect();
    let next = if from + 50.0 < all.len() as f64 {
        json!(js::num_str(from + 50.0))
    } else {
        Value::Null
    };
    let mut s = Map::new();
    s.insert("name".into(), json!(name));
    s.insert("noun".into(), json!(noun));
    s.insert("total".into(), json!(all.len()));
    s.insert("columns".into(), Value::Array(columns));
    let mut out = json!({ "version": v, "summary": s, "rows": page_rows, "nextCursor": next, "updatedAt": super::super::now_iso() });
    normalize(&mut out);
    Ok(out)
}

/// What the customer's AI tools read from a company's own ABM (the app's `abm-flow/views.ts`, for
/// `pipeline/engine/abm-pr-tools.ts`).
pub mod for_tools {
    use super::*;
    /// `accountOf(d, a)` at `now` (ms).
    pub fn account(d: &Value, acc: &Value, now: f64) -> Value {
        account_of(d, acc, now)
    }
    /// `personOf(a, p)`.
    pub fn person(acc: &Value, p: &Value) -> Value {
        person_of(acc, p)
    }
    /// `stageOf(s)`.
    pub fn stage(s: &Value) -> Option<&'static str> {
        stage_of(s)
    }
    /// A signal's name: its tag's label, else its kind's (`TAG_LABEL` / `KIND_LABEL`), else the kind itself.
    pub fn signal_kind(s: &Value) -> Value {
        if let Some(t) = g(s, "tag").as_str().filter(|t| !t.is_empty()) {
            return tag_label(t).map_or(Value::Null, |x| json!(x));
        }
        let k = g(s, "kind");
        k.as_str()
            .and_then(kind_label)
            .map_or_else(|| k.clone(), |x| json!(x))
    }
    /// `daysInStage(a)`: whole days since the account entered its stage (its last move), at `now` (ms).
    pub fn days_in_stage(acc: &Value, now: f64) -> i64 {
        let at = a(g(acc, "history"))
            .last()
            .and_then(|m| g(m, "at").as_str())
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|t| t.timestamp_millis() as f64);
        at.map_or(0, |t| ((now - t) / 86_400_000.0).floor().max(0.0) as i64)
    }
}
