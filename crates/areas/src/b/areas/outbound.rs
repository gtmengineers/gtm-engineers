//! Outbound's views (the app's `lib/views/outbound.ts`): flows, Work, lists, campaigns, Find leads, plays, saved
//! columns, the campaign plan, drafts, replies, meetings, results, sending, records, the list table (each demo state of
//! its cells), the Library's tables and the data tools.
use super::kit::*;
use crate::toolkit::js;
use serde_json::{Value, json};

pub const VIEWS: &[&str] = &[
    "outbound.flows",
    "outbound.work",
    "outbound.lists",
    "outbound.campaigns",
    "outbound.find",
    "outbound.plan",
    "outbound.icps",
    "outbound.plays",
    "outbound.play",
    "outbound.saved",
    "outbound.campaignPlan",
    "outbound.drafts",
    "outbound.replies",
    "outbound.meetings",
    "outbound.results",
    "outbound.sending",
    "outbound.records",
    "outbound.columns",
    "outbound.ops",
    "outbound.profile",
];
pub const THINGS: &[&str] = &["outbound.campaign", "outbound.person"];
pub const LISTS: &[&str] = &[
    "outbound.leads",
    "outbound.list",
    "outbound.accountsTable",
    "outbound.people",
    "outbound.savedColumn",
    "outbound.recipe",
];
pub const TOOLS: &[&str] = &[
    "outbound.tool.people",
    "outbound.tool.email",
    "outbound.tool.company",
    "outbound.tool.tech",
    "outbound.tool.hiring",
    "outbound.tool.research",
    "outbound.tool.engagers",
    "outbound.tool.maps",
    "outbound.tool.lookalikes",
];

/* ------------------------------------------------------------------ the list table (cells in each demo state) */

fn list_cols(f: &Fx) -> Vec<Value> {
    let tools: Vec<Value> = f
        .a("WATERFALL")
        .iter()
        .map(|w| {
            obj(vec![
                ("tool", def(g(w, "tool"))),
                ("found", def(g(w, "found"))),
                ("price", def(g(w, "price"))),
            ])
        })
        .collect();
    vec![
        json!({ "id": "company", "label": "Company", "kind": "text", "width": 190, "frozen": true }),
        json!({ "id": "person", "label": "Person", "kind": "person", "width": 170 }),
        json!({ "id": "title", "label": "Title", "kind": "text", "width": 210 }),
        json!({ "id": "email", "label": "Work email", "kind": "email", "width": 240, "from": "Waterfall · 6 tools", "price": "$0.03", "tools": tools }),
        json!({ "id": "fit", "label": "Fit", "kind": "score", "width": 110, "from": "Score against your ICP", "price": "$0.0005" }),
        json!({ "id": "employees", "label": "Employees", "kind": "number", "width": 110, "num": true }),
        json!({ "id": "tech", "label": "Tech stack", "kind": "data", "width": 220, "from": "BuiltWith", "price": "$0.04", "tools": [{ "tool": "BuiltWith", "found": 371 }] }),
        json!({ "id": "research", "label": "In-house legal?", "kind": "research", "width": 180, "from": "Web research", "price": "$0.006" }),
        json!({ "id": "line", "label": "First line", "kind": "ai", "width": 320, "from": "Your AI", "inputs": ["person", "title", "research"], "onlyIf": "Fit is Keep" }),
        json!({ "id": "instantly", "label": "Instantly", "kind": "send", "width": 140, "from": "Instantly (your key)", "dest": { "name": "Instantly", "state": "key" }, "inputs": ["email", "line"], "onlyIf": "Work email is Verified" }),
        json!({ "id": "hubspot", "label": "HubSpot", "kind": "send", "width": 140, "from": "HubSpot", "dest": { "name": "HubSpot", "state": "soon" } }),
    ]
}
fn list_sources() -> Value {
    json!([
        { "name": "LinkedIn post engagers · redlines post", "when": "Daily 8:00", "on": true },
        { "name": "Companies hiring · Legal Operations Manager", "when": "Mondays 8:00", "on": true },
        { "name": "Google Maps · freight companies in 10 cities", "when": "Every 30 days", "on": false },
    ])
}
fn cells(l: &Value, i: usize, mode: &str) -> Result<Value, Crash> {
    let email = if mode == "running" && i >= 5 {
        json!({ "state": if i >= 9 { "queued" } else { "finding" } })
    } else if mode == "held" && i >= 8 {
        json!({ "state": "hold" })
    } else if is(g(l, "emailState"), "verified") {
        let mut e = obj(vec![
            ("v", def(g(l, "email"))),
            ("by", def(g(l, "emailFrom"))),
            ("cost", Some(json!("$0.0005"))),
        ]);
        if i == 0 {
            e = with(
                &e,
                vec![(
                    "history",
                    json!([{ "v": "anika.rao@brightwellhealth.com", "at": "Nov 28", "by": "Findymail" }]),
                )],
            );
        }
        e
    } else if is(g(l, "emailState"), "risky") {
        obj(vec![
            ("v", def(g(l, "email"))),
            ("state", Some(json!("risky"))),
            ("by", Some(json!("MillionVerifier: catch-all domain"))),
            ("cost", Some(json!("$0.002"))),
        ])
    } else {
        json!({ "state": "none", "by": "Every tool in the order", "cost": "Not charged" })
    };
    let tech = if mode == "notrun" {
        json!({ "state": "notrun" })
    } else if mode == "errors" && i % 7 == 2 {
        json!({ "state": "error", "error": "BuiltWith: timeout after 30 s", "cost": "Not charged" })
    } else if mode == "held" && i >= 8 {
        json!({ "state": "hold" })
    } else if mode == "running" && i >= 7 {
        json!({ "state": "queued" })
    } else if is(g(l, "techState"), "none") {
        json!({ "state": "none", "by": "BuiltWith" })
    } else {
        let mut x = obj(vec![
            ("v", def(g(l, "tech"))),
            ("by", Some(json!("BuiltWith"))),
            ("cost", Some(json!("$0.04"))),
        ]);
        if i == 0 {
            x = with(
                &x,
                vec![(
                    "fields",
                    json!([
                        ["CRM", "Salesforce"],
                        ["Contracts", "Ironclad"],
                        ["Chat", "Slack"],
                        ["Signed up", "2021"]
                    ]),
                )],
            );
        }
        x
    };
    let line = if mode == "ai" {
        json!({ "state": "ai" })
    } else if mode == "held" && i >= 8 {
        json!({ "state": "hold" })
    } else if mode == "running" && i >= 4 {
        json!({ "state": "finding" })
    } else {
        let mut x = obj(vec![
            ("v", def(g(l, "firstLine"))),
            ("by", Some(json!("Your AI"))),
        ]);
        if i == 2 {
            x = with(
                &x,
                vec![(
                    "comments",
                    json!([{ "who": "Jordan", "text": "Is this the right angle for Ardent? @Sarah", "at": "Dec 5" }]),
                )],
            );
        }
        if i == 1 {
            x = with(&x, vec![("locked", json!(true))]);
        }
        x
    };
    let research = if i % 4 == 3 {
        json!({ "state": "notrun" })
    } else {
        json!({
            "v": if i == 4 { "No · 2 sources · medium" } else { "Yes · 2 sources · high" }, "by": "Web research", "cost": "$0.006",
            "fields": [["Source 1", format!("{}/about/leadership", t(g(l, "domain")))], ["Source 2", "linkedin.com/company"], ["Confidence", if i == 4 { "Medium" } else { "High" }]],
        })
    };
    Ok(obj(vec![
        ("company", def(g(l, "company"))),
        ("person", def(g(l, "name"))),
        ("title", def(g(l, "title"))),
        ("email", Some(email)),
        (
            "fit",
            Some(obj(vec![
                ("v", def(g(l, "fit"))),
                ("by", Some(json!("Judge"))),
                ("cost", Some(json!("$0.0005"))),
            ])),
        ),
        ("employees", Some(json!(locale(g(l, "employees"))?))),
        ("tech", Some(tech)),
        ("research", Some(research)),
        ("line", Some(line)),
        (
            "instantly",
            Some(if i < 6 {
                json!({ "v": "Sent · paused campaign", "by": "Instantly" })
            } else {
                json!({ "state": "notrun" })
            }),
        ),
        (
            "hubspot",
            Some(
                json!({ "state": "queued", "by": "Waits until HubSpot is connected (coming soon)" }),
            ),
        ),
    ]))
}
fn lead_rows(f: &Fx, mode: &str) -> Result<Vec<Value>, Crash> {
    if mode == "empty" {
        return Ok(vec![]);
    }
    let mut r = vec![];
    for (i, l) in f.a("LEADS").iter().enumerate() {
        r.push(obj(vec![
            ("id", def(g(l, "id"))),
            ("cells", Some(cells(l, i, mode)?)),
        ]));
    }
    // The same person came in twice (a webinar import): Remove duplicates shows it in its preview.
    let Some(first) = r.first() else { return Ok(r) };
    let again = json!({ "id": "p1-again", "cells": with(&first["cells"], vec![("company", json!("Brightwell Health Inc.")), ("line", json!({ "state": "notrun" }))]) });
    let mut out: Vec<Value> = r.iter().take(6).cloned().collect();
    out.push(again);
    out.extend(r.iter().skip(6).cloned());
    Ok(out)
}

/* ------------------------------------------------------------------ small tables (Library items, tools) */

fn c3(id: &str, label: &str, kind: &str) -> Value {
    col(id, label, kind, 180, false)
}
/// Outbound's `tablePage`: a page from the query's cursor, with its own total.
fn table(
    tk: &Tk,
    name: Value,
    noun: [&str; 2],
    columns: Vec<Value>,
    list: &[Value],
    total: Option<Value>,
    q: &Value,
) -> Value {
    let rows = rows_of(list);
    let total = total.unwrap_or_else(|| json!(rows.len()));
    let mut s = serde_json::Map::new();
    if !name.is_null() {
        s.insert("name".into(), name);
    }
    s.insert("noun".into(), json!(noun));
    if !total.is_null() {
        s.insert("total".into(), total);
    }
    s.insert("columns".into(), Value::Array(columns));
    tk.page_of(Value::Object(s), rows, g(q, "cursor"))
}
fn people_cols() -> Vec<Value> {
    vec![
        col("company", "Company", "text", 190, false),
        c3("person", "Person", "person"),
        col("title", "Title", "text", 220, false),
        col("email", "Work email", "email", 240, false),
    ]
}
fn leads(f: &Fx, from: usize, k: usize) -> Vec<Value> {
    f.a("LEADS")
        .iter()
        .skip(from)
        .take(k)
        .map(|l| json!({ "company": g(l, "company"), "person": g(l, "name"), "title": g(l, "title"), "email": if truthy(g(l, "email")) { g(l, "email").clone() } else { json!("") } }))
        .collect()
}
fn domain_of(v: &Value) -> Result<String, Crash> {
    let d = g(v, "domain");
    let d = if truthy(d) {
        text(d, "replace")?.to_owned()
    } else {
        "brightwellhealth.org".into()
    };
    Ok(d.strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(&d)
        .to_owned())
}

/* ------------------------------------------------------------------ campaigns */

fn campaign_rows(f: &Fx) -> Vec<Value> {
    let r = f.v("RESULTS");
    let by_campaign = a(g(r, "byCampaign"));
    let sent = sum(by_campaign, |c| n(g(c, "sent")));
    let pos = sum(by_campaign, |c| n(g(c, "pos")));
    let drafts = f.a("DRAFTS");
    let ready = count(drafts, |d| is(g(d, "state"), "ready"));
    let red = count(drafts, |d| is(g(d, "state"), "red"));
    let hiring = find(f.a("MY_PLAYS"), |p| is(g(p, "id"), "hiring"));
    let legal = find(f.a("LISTS"), |l| is(g(l, "id"), "legal-q1"));
    let hiring_list = find(f.a("LISTS"), |l| is(g(l, "id"), "hiring-dec"));
    // A new company has no campaigns yet.
    if !truthy(hiring) || !truthy(legal) || !truthy(hiring_list) || by_campaign.is_empty() {
        return vec![];
    }
    let meetings = f.v("MEETINGS");
    let reply_rate = {
        let row = find(a(g(r, "rows")), |x| is(at(a(x), 0), "Reply rate"));
        let v = if row.is_null() { &NULL } else { at(a(row), 1) };
        if v.is_null() { json!("") } else { v.clone() }
    };
    vec![
        json!({
            "id": "carriers-q1", "name": "Carriers Q1", "sub": "Mid-size carriers · 2 versions", "on": true, "art": "camp:carriers-q1",
            "emailed": jn(sent), "positive": jn(pos), "waiting": 0, "replyRate": reply_rate,
            "held": count(a(g(meetings, "past")), |m| is(g(m, "result"), "Showed")), "booked": a(g(meetings, "upcoming")).len(),
            "versions": by_campaign.iter().map(|c| obj(vec![("name", def(g(c, "name"))), ("reply", def(g(c, "reply")))])).collect::<Vec<_>>(),
        }),
        obj(vec![
            ("id", Some(json!("legal-q1"))),
            ("name", Some(json!("Legal ops Q1"))),
            ("sub", Some(json!("Legal ops Q1 list · first send"))),
            ("on", Some(json!(true))),
            ("art", Some(json!("camp:legal-q1"))),
            ("emailed", Some(json!(0))),
            ("positive", Some(json!(0))),
            ("waiting", Some(json!(drafts.len()))),
            ("drafts", Some(json!(drafts.len()))),
            ("ready", Some(json!(ready))),
            ("red", Some(json!(red))),
            ("listPeople", def(g(legal, "rows"))),
        ]),
        obj(vec![
            ("id", Some(json!("hiring"))),
            ("name", def(g(hiring, "name"))),
            (
                "sub",
                Some(json!(format!("Play · {}", t(g(hiring, "when"))))),
            ),
            ("on", Some(json!(is(g(hiring, "status"), "Live")))),
            ("art", Some(json!("camp:hiring"))),
            ("emailed", Some(json!(0))),
            ("positive", Some(json!(0))),
            ("waiting", def(g(hiring, "review"))),
            ("last", def(g(hiring, "last"))),
            ("review", def(g(hiring, "review"))),
            ("listName", Some(json!("Hiring-signal outbound"))),
            ("listPeople", def(g(hiring_list, "rows"))),
        ]),
    ]
}

/* ------------------------------------------------------------------ results */

fn results(f: &Fx) -> Value {
    let r = f.v("RESULTS");
    let weeks = a(g(r, "byWeek"));
    let sent = sum(weeks, |w| n(g(w, "sent")));
    let replies = sum(weeks, |w| n(g(w, "rep")));
    let none = json!({ "sent": 0, "rep": 0 });
    let pick = |k| {
        let v = from_end(weeks, k);
        if v.is_null() { none.clone() } else { v.clone() }
    };
    let (prev, last) = (pick(2), pick(1));
    let rate = |r: f64, s: f64| {
        if s != 0.0 && !s.is_nan() {
            (r / s) * 100.0
        } else {
            0.0
        }
    };
    let mut run = 0.0;
    let cumulative: Vec<Value> = weeks
        .iter()
        .map(|w| {
            run += n(g(w, "sent"));
            jn(run)
        })
        .collect();
    let has_sent = sent != 0.0 && !sent.is_nan();
    let stats = |rows: [[&str; 2]; 6]| if has_sent { json!(rows) } else { json!([]) };
    let row_of = |label: &str| {
        let row = find(a(g(r, "rows")), |x| is(at(a(x), 0), label));
        let v = if row.is_null() { &NULL } else { at(a(row), 1) };
        if v.is_null() { json!("") } else { v.clone() }
    };
    let (ps, pr, ls, lr) = (
        n(g(&prev, "sent")),
        n(g(&prev, "rep")),
        n(g(&last, "sent")),
        n(g(&last, "rep")),
    );
    let seg = a(g(r, "bySegment"));
    let max1 = |x: f64| if x.is_nan() { x } else { x.max(1.0) };
    obj(vec![
        ("fix", def(g(r, "fix"))),
        ("stats", def(g(r, "rows"))),
        (
            "weekStats",
            Some(stats([
                ["Emailed", "212"],
                ["Reply rate", "4.2%"],
                ["Positive replies", "3"],
                ["Bounce rate", "0.9%"],
                ["People per lead", "71"],
                ["Meetings", "1"],
            ])),
        ),
        (
            "goodStats",
            Some(stats([
                ["Emailed", "1,140"],
                ["Reply rate", "4.6%"],
                ["Positive replies", "9"],
                ["Bounce rate", "0.8%"],
                ["People per lead", "127"],
                ["Meetings", "4"],
            ])),
        ),
        ("sent", Some(jn(sent))),
        ("replies", Some(jn(replies))),
        (
            "replyRate",
            Some(json!(format!("{}%", to_fixed(rate(replies, sent), 1)))),
        ),
        ("positive", Some(jn(sum(seg, |x| n(g(x, "pos")))))),
        ("meetings", Some(jn(sum(seg, |x| n(g(x, "meet")))))),
        ("peoplePerLead", Some(row_of("People per lead"))),
        (
            "upcomingMeetings",
            Some(json!(a(g(f.v("MEETINGS"), "upcoming")).len())),
        ),
        (
            "sentChange",
            Some(if ps != 0.0 && !ps.is_nan() {
                jn(js::round(((ls - ps) / ps) * 100.0))
            } else {
                json!(0)
            }),
        ),
        (
            "replyRateChange",
            Some(jn(js::to_number(&json!(to_fixed(
                rate(lr, ls) - rate(pr, ps),
                1
            ))))),
        ),
        ("lastWeekReplies", def(g(&last, "rep"))),
        ("weeks", def(g(r, "byWeek"))),
        ("cumulativeSent", Some(Value::Array(cumulative))),
        (
            "weeklyReplyRate",
            Some(Value::Array(
                weeks
                    .iter()
                    .map(|w| jn(rate(n(g(w, "rep")), n(g(w, "sent")))))
                    .collect(),
            )),
        ),
        (
            "byOffer",
            Some(Value::Array(
                a(g(r, "byOffer"))
                    .iter()
                    .map(|o| {
                        with(
                            o,
                            vec![("ppl", jn(js::round(n(g(o, "sent")) / max1(n(g(o, "pos"))))))],
                        )
                    })
                    .collect(),
            )),
        ),
        ("byCampaign", def(g(r, "byCampaign"))),
    ])
}

/* ------------------------------------------------------------------ everything else */

fn plan_sources() -> Vec<Value> {
    vec![
        json!({ "name": "TIA member directory", "use": "Some senders use this", "price": "$0.01 a page", "state": "pulled", "rows": "480 companies" }),
        json!({ "name": "FMCSA carrier registry", "use": "Few senders use this", "price": "$0.02 a page", "state": "pulled", "rows": "92 companies" }),
        json!({ "name": "Google Maps · 10 cities", "use": "Most senders use this", "price": "$0.02 a city" }),
        json!({ "name": "Google results · \"in-house counsel\" freight", "use": "Few senders use this", "price": "$0.002 a search" }),
        json!({ "name": "Our company index · 500 rows", "use": "Most senders use this", "price": "$12.00" }),
        json!({ "name": "Government registries", "use": "Not available yet", "price": "", "state": "off" }),
    ]
}
fn play_steps() -> Value {
    json!([
        { "name": "Find US companies hiring a Legal Operations Manager or Contract Manager", "tool": "Job boards", "price": "$0.04 a company" },
        { "name": "Check fit against Legal ops (200–2,000 people, in-house legal)", "tool": "Judge", "price": "$0.0005 a row" },
        { "name": "Find the Head of Legal Ops or General Counsel", "tool": "Our company index", "price": "$0.02 a company" },
        { "name": "Find and verify a work email", "tool": "Waterfall · 6 tools", "price": "$0.03 a found email" },
        { "name": "Your AI writes a first line about the role they're hiring", "tool": "Your AI" },
        { "name": "Send to your Review", "tool": "Outbound › Review" },
    ])
}
/// The demo's starting campaign plan (Carriers Q1).
fn campaign_plan() -> Value {
    json!({
        "name": "Carriers Q1",
        "steps": [
            { "id": "who", "name": "Who", "line": "Mid-size carriers · 210 people", "fields": [
                { "kind": "select", "id": "segment", "label": "Segment", "value": "Mid-size carriers", "options": ["Mid-size carriers", "3PLs", "Brokers", "All of Legal ops Q1"] },
                { "kind": "select", "id": "sends", "label": "Sends as", "value": "Sarah Kim · Instantly", "options": ["Sarah Kim · Instantly", "Jordan Lee · Instantly"] },
            ] },
            { "id": "offer", "name": "Offer", "line": "A/B: half get each", "fields": [
                { "kind": "split", "id": "offer", "label": "Offer A / Offer B", "a": "Cut carrier contract review from a week to a day.", "b": "Every clause and approval in one place, not 40 email threads.", "share": 50 },
                { "kind": "select", "id": "framework", "label": "Framework", "value": "Problem → proof → soft ask", "options": ["Problem → proof → soft ask", "Question first", "Short and direct"] },
            ] },
            { "id": "email1", "name": "Email 1", "line": "Subject and body vary per person", "fields": [
                { "kind": "spintax", "id": "subject", "label": "Subject", "value": "{Carrier redlines|Quarterly carrier renewals|Redlines by email}" },
                { "kind": "spintax", "id": "open", "label": "Opening", "value": "{Hi|Hello} {first name}, {saw|noticed} {company}'s carrier network {grew|doubled} this year." },
                { "kind": "text", "id": "ask", "label": "The ask", "value": "Worth a 15-minute look?" },
            ] },
            { "id": "follow", "name": "Follow-up", "line": "After 3 days, same thread", "fields": [
                { "kind": "select", "id": "wait", "label": "Wait", "value": "3 days", "options": ["2 days", "3 days", "5 days"] },
                { "kind": "spintax", "id": "body", "label": "Follow-up", "value": "{Worth a look|Still worth a look}, or should I close this?" },
            ] },
        ],
        "versions": [{ "id": "v2", "label": "v2", "when": "Today 10:20", "by": "Sarah" }, { "id": "v1", "label": "v1", "when": "Dec 5", "by": "Your AI" }],
    })
}
/// The plan's steps with nothing filled in yet.
fn blank_plan() -> Value {
    let plan = campaign_plan();
    let steps: Vec<Value> = a(&plan["steps"])
        .iter()
        .map(|s| {
            let fields: Vec<Value> = a(&s["fields"])
                .iter()
                .map(|fl| {
                    let mut x = with(fl, vec![]);
                    if let Some(m) = x.as_object_mut() {
                        if fl.get("value").is_some() {
                            m.insert("value".into(), json!(""));
                        }
                        if fl.get("a").is_some() {
                            m.insert("a".into(), json!(""));
                            m.insert("b".into(), json!(""));
                        }
                        if fl.get("options").is_some()
                            && (is(&fl["id"], "segment") || is(&fl["id"], "sends"))
                        {
                            m.insert("options".into(), json!([]));
                        }
                    }
                    x
                })
                .collect();
            with(
                s,
                vec![("line", json!("")), ("fields", Value::Array(fields))],
            )
        })
        .collect();
    json!({ "name": "New campaign", "versions": [], "steps": steps })
}
fn huge_replies(f: &Fx) -> Vec<Value> {
    let replies = f.a("REPLIES");
    f.a("LEADS")
        .iter()
        .take(24)
        .enumerate()
        .map(|(k, l)| {
            let age = if k < 2 {
                format!("{} min", 7 + k * 4)
            } else if k < 10 {
                format!("{k} h")
            } else {
                format!("{} d", k.div_ceil(8))
            };
            let mut base = with(at(replies, k % 3), vec![("id", json!(format!("h{k}")))]);
            if let Some(m) = base.as_object_mut() {
                for (key, v) in [("name", g(l, "name")), ("company", g(l, "company"))] {
                    if v.is_null() {
                        m.shift_remove(key);
                    } else {
                        m.insert(key.into(), v.clone());
                    }
                }
                m.insert("age".into(), json!(age));
                m.insert("late".into(), json!(k < 2));
            }
            base
        })
        .collect()
}
fn work_counts(items: &[Value]) -> impl Fn(&str) -> usize + '_ {
    move |grp| count(items, |w| is(g(w, "group"), grp))
}

fn view(f: &Fx, tk: &Tk, id: &str, params: &Value) -> Option<Out> {
    let page = |s: Value, rows: Vec<Value>| Ok(tk.page(s, rows));
    let leads_all = f.a("LEADS");
    Some(match id {
        "outbound.flows" => page(
            obj(vec![
                ("total", Some(json!(f.a("OB_FLOWS").len()))),
                ("startCards", def(f.v("START_CARDS"))),
                ("moreStart", def(f.v("MORE_START"))),
            ]),
            f.a("OB_FLOWS").to_vec(),
        ),
        "outbound.work" => {
            let all = f.a("OB_WORK");
            let items: Vec<Value> = if is(g(params, "variant"), "empty") {
                all.iter()
                    .filter(|w| !is(g(w, "group"), "needs"))
                    .cloned()
                    .collect()
            } else {
                all.to_vec()
            };
            let c = work_counts(&items);
            page(
                json!({ "total": items.len(), "needs": c("needs"), "running": c("running"), "waiting": c("waiting"), "scheduled": c("scheduled"), "done": c("done"), "lists": f.a("LISTS").iter().take(4).collect::<Vec<_>>() }),
                items.clone(),
            )
        }
        "outbound.lists" => {
            let lists = f.a("LISTS");
            page(
                json!({
                    "lists": lists.len(), "people": jn(sum(lists, |l| n(g(l, "rows")))), "kept": count(lists, |l| truthy(g(l, "from"))),
                    "folders": (["Legal ops", "Inbound"].iter().map(|name| json!({ "name": name, "lists": count(lists, |l| is(g(l, "folder"), name)) })).collect::<Vec<_>>()),
                }),
                lists.to_vec(),
            )
        }
        "outbound.campaigns" => {
            let rows = campaign_rows(f);
            let s = |k: &str| jn(sum(&rows, |c| n(g(c, k))));
            page(
                json!({ "campaigns": rows.len(), "emailed": s("emailed"), "positive": s("positive"), "waiting": s("waiting") }),
                rows.clone(),
            )
        }
        "outbound.find" => {
            let found = f.v("FOUND");
            // What a search found: all of it, with how many. (No search yet: the demo's 14 leads.)
            if found.is_null() {
                page(
                    json!({ "shown": 14 }),
                    leads_all.iter().take(14).cloned().collect(),
                )
            } else {
                page(json!({ "shown": a(found).len() }), a(found).to_vec())
            }
        }
        "outbound.plan" => page(json!({ "sources": 6 }), plan_sources()),
        "outbound.icps" => page(json!({ "total": f.a("ICPS").len() }), f.a("ICPS").to_vec()),
        "outbound.plays" => {
            let tpl = f.a("TEMPLATES");
            let plays = f.a("MY_PLAYS");
            page(
                obj(vec![
                    (
                        "live",
                        Some(json!(count(plays, |p| is(g(p, "status"), "Live")))),
                    ),
                    ("templates", def(f.v("TEMPLATES"))),
                    (
                        "groups",
                        Some(Value::Array(distinct(
                            tpl.iter().map(|x| g(x, "group").clone()),
                        ))),
                    ),
                ]),
                plays.to_vec(),
            )
        }
        "outbound.play" => page(
            json!({ "steps": play_steps() }),
            leads_all.iter().take(7).cloned().collect(),
        ),
        "outbound.saved" => page(
            obj(vec![
                ("recipes", def(f.v("RECIPES"))),
                (
                    "test",
                    Some(Value::Array(leads_all.iter().take(3).cloned().collect())),
                ),
            ]),
            f.a("SAVED").to_vec(),
        ),
        "outbound.campaignPlan" => {
            // The company's saved version of the plan, else the steps with nothing filled in yet.
            let saved = f.v("CAMPAIGN_PLAN_SAVED");
            let plan = if !saved.is_null() {
                saved.clone()
            } else if truthy(f.v("DEMO_PLAN")) && !campaign_rows(f).is_empty() {
                campaign_plan()
            } else {
                blank_plan()
            };
            page(plan, vec![])
        }
        "outbound.drafts" => {
            let d = f.a("DRAFTS");
            page(
                json!({ "total": d.len(), "ready": count(d, |x| is(g(x, "state"), "ready")), "red": count(d, |x| is(g(x, "state"), "red")) }),
                d.to_vec(),
            )
        }
        "outbound.replies" => {
            let r = f.a("REPLIES");
            let hot: Vec<&Value> = r
                .iter()
                .filter(|x| is(g(x, "intent"), "Interested"))
                .collect();
            let first = hot.first().map_or(Value::Null, |h| {
                obj(vec![("name", def(g(h, "name"))), ("age", def(g(h, "age")))])
            });
            page(
                json!({
                    "total": r.len(), "interested": hot.len(), "firstInterested": first, "moreInfo": count(r, |x| is(g(x, "intent"), "More info")),
                    "huge": if is(g(params, "variant"), "huge") { Value::Array(huge_replies(f)) } else { Value::Null },
                }),
                r.to_vec(),
            )
        }
        "outbound.meetings" => {
            let m = f.v("MEETINGS");
            let up = a(g(m, "upcoming"));
            page(
                obj(vec![
                    ("rate", def(g(m, "rate"))),
                    (
                        "held",
                        Some(json!(count(a(g(m, "past")), |x| is(
                            g(x, "result"),
                            "Showed"
                        )))),
                    ),
                    ("booked", Some(json!(up.len()))),
                    ("past", def(g(m, "past"))),
                ]),
                up.to_vec(),
            )
        }
        "outbound.results" => page(results(f), a(g(f.v("RESULTS"), "bySegment")).to_vec()),
        "outbound.sending" => page(
            obj(vec![
                ("mailboxes", Some(json!(f.a("MAILBOXES").len()))),
                ("domains", def(f.v("DOMAINS"))),
            ]),
            f.a("MAILBOXES").to_vec(),
        ),
        "outbound.records" => {
            let accs = f.a("ACCOUNTS");
            let rows: Vec<Value> = if is(g(params, "variant"), "replied") {
                accs.iter()
                    .filter(|x| !is(g(x, "stage"), "Emailed") && !is(g(x, "stage"), "In a list"))
                    .cloned()
                    .collect()
            } else {
                accs.to_vec()
            };
            page(
                json!({ "accounts": rows.len(), "people": leads_all.iter().take(12).collect::<Vec<_>>() }),
                rows,
            )
        }
        "outbound.columns" => {
            let order: Vec<String> = f
                .a("WATERFALL")
                .iter()
                .map(|w| {
                    if g(w, "tool").is_null() {
                        String::new()
                    } else {
                        t(g(w, "tool"))
                    }
                })
                .collect();
            page(
                json!({ "order": order.join(" → ") }),
                f.a("WATERFALL").to_vec(),
            )
        }
        "outbound.ops" => {
            let ops = f.v("OPS");
            page(
                obj(vec![("requests", def(g(ops, "requests")))]),
                a(g(ops, "clients")).to_vec(),
            )
        }
        "outbound.profile" => page(f.v("OUTBOUND_PROFILE").clone(), vec![]),
        _ => return None,
    })
}

fn thing(f: &Fx, tk: &Tk, kind: &str, id: &str) -> Option<Out> {
    let leads_all = f.a("LEADS");
    Some(match kind {
        "outbound.campaign" => (|| {
            let rows = campaign_rows(f);
            let c = find(&rows, |c| is(g(c, "id"), id));
            let campaign = if c.is_null() { at(&rows, 0) } else { c };
            if campaign.is_null() {
                // No campaigns yet: the app crashes; we answer 404.
                return Err(Fail::NotFound("That campaign isn't in Outbound".into()));
            }
            let play = find(f.a("MY_PLAYS"), |x| is(g(x, "id"), "hiring"));
            let found_n = p(play, "found")?;
            let hiring: Vec<Value> = leads_all
                .iter()
                .filter(|l| !is(g(l, "hiring"), "—"))
                .cloned()
                .collect();
            let found = if found_n.is_null() {
                hiring
            } else {
                slice(&hiring, 0.0, Some(nan0(n(found_n))))
            };
            let review = g(play, "review");
            let drafts = f.a("DRAFTS");
            let to_review = if review.is_null() {
                drafts.to_vec()
            } else {
                slice(drafts, 0.0, Some(nan0(n(review))))
            };
            let list = if id == "hiring" {
                find(f.a("LISTS"), |l| is(g(l, "id"), "hiring-dec"))
            } else {
                find(f.a("LISTS"), |l| is(g(l, "id"), "legal-q1"))
            };
            let r = f.v("RESULTS");
            Ok(tk.page(
                obj(vec![
                    ("campaign", def(campaign)),
                    ("people", def(f.v("LEADS"))),
                    ("drafts", def(f.v("DRAFTS"))),
                    ("replies", def(f.v("REPLIES"))),
                    ("upcoming", def(g(f.v("MEETINGS"), "upcoming"))),
                    ("weeks", def(g(r, "byWeek"))),
                    ("byCampaign", def(g(r, "byCampaign"))),
                    ("found", Some(Value::Array(found))),
                    ("toReview", Some(Value::Array(to_review))),
                    ("play", Some(play.clone())),
                    ("list", def(list)),
                ]),
                vec![],
            ))
        })(),
        "outbound.person" => Ok(tk.page(obj(vec![("person", def(at(leads_all, 0)))]), vec![])),
        _ => return None,
    })
}
/// A slice bound: NaN counts as 0.
fn nan0(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x }
}

fn list(f: &Fx, tk: &Tk, id: &str, q: &Value) -> Option<Out> {
    let params = g(q, "params");
    let leads_all = f.a("LEADS");
    Some(match id {
        "outbound.leads" => (|| {
            let total = {
                let x = g(params, "total");
                if x.is_null() {
                    json!(412)
                } else {
                    jn(js::to_number(x))
                }
            };
            let mode = {
                let m = g(params, "mode");
                if m.is_null() {
                    "normal".to_owned()
                } else {
                    t(m)
                }
            };
            let s = json!({ "total": total, "columns": list_cols(f), "sources": list_sources() });
            Ok(tk.page_of(s, lead_rows(f, &mode)?, g(q, "cursor")))
        })(),
        "outbound.list" => {
            let lists = f.a("LISTS");
            let want = g(params, "id");
            let i = find_index(lists, |l| js::strict_eq(g(l, "id"), want)).max(0) as usize;
            let Some(l) = lists.get(i).filter(|l| truthy(l)) else {
                return Some(Ok(table(
                    tk,
                    json!("List"),
                    ["person", "people"],
                    people_cols(),
                    &[],
                    Some(json!(0)),
                    q,
                )));
            };
            let own: Vec<Value> = leads_all
                .iter()
                .filter(|x| js::strict_eq(g(x, "segment"), g(l, "name")))
                .map(|x| json!({ "company": g(x, "company"), "person": g(x, "name"), "title": g(x, "title"), "email": if truthy(g(x, "email")) { g(x, "email").clone() } else { json!("") } }))
                .collect();
            let (rows, total) = if own.is_empty() {
                (leads(f, i % 6, 18), g(l, "rows").clone())
            } else {
                (own.clone(), json!(own.len()))
            };
            Ok(table(
                tk,
                g(l, "name").clone(),
                ["person", "people"],
                people_cols(),
                &rows,
                Some(total),
                q,
            ))
        }
        "outbound.accountsTable" => {
            let rows: Vec<Value> = f
                .a("ACCOUNTS")
                .iter()
                .map(|x| json!({ "company": g(x, "company"), "icp": g(x, "icp"), "stage": g(x, "stage"), "last": g(x, "last") }))
                .collect();
            Ok(table(
                tk,
                json!("Outbound accounts"),
                ["account", "accounts"],
                vec![
                    col("company", "Account", "text", 220, false),
                    col("icp", "ICP", "pick", 140, false),
                    col("stage", "Outreach", "pick", 140, false),
                    col("last", "Last touch", "text", 180, false),
                ],
                &rows,
                Some(json!(420)),
                q,
            ))
        }
        "outbound.people" => Ok(table(
            tk,
            json!("Outbound people"),
            ["person", "people"],
            people_cols(),
            &leads(f, 0, 24),
            Some(json!(1182)),
            q,
        )),
        "outbound.savedColumn" => {
            let saved = f.a("SAVED");
            let s = find(saved, |x| js::strict_eq(g(x, "id"), g(params, "id")));
            let s = if s.is_null() { at(saved, 0) } else { s };
            if !truthy(s) {
                return Some(Ok(table(
                    tk,
                    json!("Saved column"),
                    ["list", "lists"],
                    vec![col("list", "Used in", "text", 220, false)],
                    &[],
                    Some(json!(0)),
                    q,
                )));
            }
            let rows: Vec<Value> = ["Legal ops Q1", "Mid-size carriers", "Webinar leads Nov"]
                .iter()
                .map(|l| json!({ "list": l, "state": g(s, "state"), "cost": g(s, "cost") }))
                .collect();
            Ok(table(
                tk,
                g(s, "name").clone(),
                ["list", "lists"],
                vec![
                    col("list", "Used in", "text", 220, false),
                    col("state", "State", "pick", 100, false),
                    col("cost", "Cost", "text", 120, false),
                ],
                &rows,
                Some(json!(3)),
                q,
            ))
        }
        "outbound.recipe" => {
            let recipes = f.a("RECIPES");
            let r = find(recipes, |x| js::strict_eq(g(x, "id"), g(params, "id")));
            let r = if r.is_null() { at(recipes, 0) } else { r };
            if !truthy(r) {
                return Some(Ok(table(
                    tk,
                    json!("Recipe"),
                    ["step", "steps"],
                    vec![col("step", "Step", "text", 240, false)],
                    &[],
                    Some(json!(0)),
                    q,
                )));
            }
            let rows = vec![
                json!({ "step": "Company details", "from": "Our company index" }),
                json!({ "step": "Tech stack", "from": "BuiltWith" }),
                json!({ "step": "Research angle", "from": "Your AI" }),
            ];
            Ok(table(
                tk,
                g(r, "name").clone(),
                ["step", "steps"],
                vec![
                    col("step", "Step", "text", 240, false),
                    col("from", "From", "text", 160, false),
                ],
                &rows,
                Some(json!(3)),
                q,
            ))
        }
        _ => return None,
    })
}

fn action(f: &Fx, tk: &Tk, id: &str, v: &Value) -> Option<Out> {
    let leads_all = f.a("LEADS");
    let tp = |name: String, noun: [&str; 2], cols: Vec<Value>, rows: &[Value]| {
        table(tk, json!(name), noun, cols, rows, None, &NULL)
    };
    Some(match id {
        "outbound.tool.people" => (|| {
            let d = domain_of(p(v, "role").map(|_| v)?)?;
            let rows: Vec<Value> = [("Owen Hart", "Director, Legal Operations"), ("Maya Chen", "Head of Legal Ops"), ("Nina Patel", "Contracts Manager")]
                .iter()
                .map(|(name, title)| json!({ "name": name, "title": title, "email": format!("{}@{d}", name.split(' ').next().unwrap_or("").to_lowercase()) }))
                .collect();
            Ok(tp(
                format!("{} at {d}", t(g(v, "role"))),
                ["person", "people"],
                vec![
                    c3("name", "Person", "person"),
                    col("title", "Title", "text", 240, false),
                    col("email", "Work email", "email", 240, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.email" => (|| {
            let name = t(p(v, "name")?);
            let d = domain_of(v)?;
            let first = name.split(' ').next().unwrap_or("").to_lowercase();
            let rows = vec![
                json!({ "tool": "Blitz", "result": "—", "state": "Not found" }),
                json!({ "tool": "Kitt", "result": format!("{first}@{d}"), "state": "Verified" }),
            ];
            Ok(tp(
                format!("Email for {name}"),
                ["result", "results"],
                vec![
                    col("tool", "Tool", "text", 160, false),
                    col("result", "Result", "email", 260, false),
                    col("state", "State", "text", 140, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.company" => (|| {
            let d = domain_of(p(v, "domain").map(|_| v)?)?;
            let rows: Vec<Value> = [
                ("Employees", "1,980"),
                ("Industry", "Freight & logistics"),
                ("Location", "Chicago, IL"),
                ("Founded", "1998"),
                ("Funding", "Private"),
            ]
            .iter()
            .map(|(a, b)| json!({ "field": a, "value": b }))
            .collect();
            Ok(tp(
                d,
                ["field", "fields"],
                vec![
                    col("field", "Field", "text", 160, false),
                    col("value", "Value", "text", 280, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.tech" => (|| {
            let d = domain_of(p(v, "domain").map(|_| v)?)?;
            let rows: Vec<Value> = [
                ("Salesforce", "CRM"),
                ("DocuSign", "E-signature"),
                ("Slack", "Chat"),
                ("Ironclad", "Contracts"),
            ]
            .iter()
            .map(|(a, b)| json!({ "tool": a, "kind": b }))
            .collect();
            Ok(tp(
                format!("Tech stack · {d}"),
                ["tool", "tools"],
                vec![
                    col("tool", "Tool", "text", 200, false),
                    col("kind", "Kind", "pick", 160, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.hiring" => (|| {
            let role = t(p(v, "role")?);
            let rows: Vec<Value> = leads_all.iter().take(8).enumerate().map(|(i, l)| json!({ "company": g(l, "company"), "job": role, "posted": format!("Dec {}", 6 - (i % 5)) })).collect();
            Ok(tp(
                format!("Hiring: {role}"),
                ["company", "companies"],
                vec![
                    col("company", "Company", "text", 220, false),
                    col("job", "Job", "text", 240, false),
                    col("posted", "Posted", "date", 110, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.research" => (|| {
            let q = t(p(v, "q")?);
            let rows = vec![
                json!({ "answer": "Yes · 1 GC, 2 counsel", "source": "halcyonbio.com/about/leadership", "conf": "High" }),
                json!({ "answer": "Hiring a Legal Ops lead", "source": "linkedin.com/jobs", "conf": "Medium" }),
            ];
            Ok(tp(
                q,
                ["source", "sources"],
                vec![
                    col("answer", "Answer", "text", 220, false),
                    col("source", "Source", "url", 260, false),
                    col("conf", "Confidence", "pick", 120, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.engagers" => Ok(tp(
            "Post engagers".into(),
            ["person", "people"],
            people_cols(),
            &leads(f, 4, 16),
        )),
        "outbound.tool.maps" => (|| {
            let cities = t(g(v, "cities"));
            let parts: Vec<&str> = cities.split(',').collect();
            if parts.len() < 3 {
                // The app crashes on fewer than three; the tool's form asks for three.
                return Err(Fail::Bad("Name three cities, separated by commas".into()));
            }
            let mut rows = vec![];
            for (i, l) in leads_all.iter().skip(6).take(8).enumerate() {
                let city = parts.get(i % 3).ok_or_else(|| {
                    Crash("Cannot read properties of undefined (reading 'trim')".into())
                })?;
                rows.push(json!({ "name": g(l, "company"), "city": js::trim(city), "site": g(l, "domain") }));
            }
            Ok(tp(
                format!("{} in {cities}", t(g(v, "what"))),
                ["business", "businesses"],
                vec![
                    col("name", "Business", "text", 220, false),
                    col("city", "City", "text", 140, false),
                    col("site", "Website", "url", 220, false),
                ],
                &rows,
            ))
        })(),
        "outbound.tool.lookalikes" => (|| {
            let mut rows = vec![];
            for l in leads_all.iter().skip(10).take(8) {
                let seg = text(g(l, "segment"), "toLowerCase")?.to_lowercase();
                rows.push(json!({ "company": g(l, "company"), "why": format!("{} people · {seg} · in-house legal", locale(g(l, "employees"))?) }));
            }
            Ok(tp(
                "Lookalikes".into(),
                ["company", "companies"],
                vec![
                    col("company", "Company", "text", 220, false),
                    col("why", "Why it's alike", "text", 300, false),
                ],
                &rows,
            ))
        })(),
        _ => return None,
    })
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    match kind {
        Kind::Views => view(f, tk, id, arg),
        Kind::Things => thing(f, tk, id, &t(arg)),
        Kind::Lists => list(f, tk, id, arg),
        Kind::Actions => action(f, tk, id, arg),
    }
}
