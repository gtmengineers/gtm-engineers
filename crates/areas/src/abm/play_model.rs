//! The model of the older account plays (Node `pipeline/abm/play-model.ts`), kept so their saved specs can be read:
//! the catalog and its words, the 12 templates, `validateSpec`, the interpreter `advance` (shared by the live runner
//! and Test), cursors, the account filter, which signal fires a trigger, and the Assistant's plain-words edits.
//! Specs stay JSON in Node's shape and key order.
use crate::toolkit::js;
use futures::future::BoxFuture;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// (type, label, hint)
pub const TRIGGERS: [(&str, &str, &str); 12] = [
    (
        "visits",
        "Visits pages",
        "Someone from the account visits pages you pick",
    ),
    (
        "score",
        "Score crosses",
        "The account's score goes over a number",
    ),
    (
        "ad",
        "Engages with ads",
        "Clicks, likes or comments on your LinkedIn ads",
    ),
    (
        "people",
        "Several people this week",
        "N people from one account show up within 7 days",
    ),
    (
        "job_change",
        "Past champion changes jobs",
        "Someone who used you starts at a new company",
    ),
    (
        "enters",
        "Enters a tier or stage",
        "The account moves into a tier or stage",
    ),
    ("form", "Fills a form", "A form on your site is filled"),
    (
        "news",
        "Funding or hiring news",
        "The account raises money or hires for roles you help",
    ),
    (
        "new_person",
        "New person in the committee",
        "Someone new joins the buying committee",
    ),
    (
        "quiet",
        "Goes quiet",
        "No signal for N days after being active",
    ),
    (
        "program",
        "Added to a 1:1 program",
        "Someone starts a 1:1 program for the account",
    ),
    (
        "manual",
        "Run on chosen accounts",
        "Only when you start it on accounts you pick",
    ),
];
/// (type, label, icon, person, outreach)
pub const STEP_TYPES: [(&str, &str, &str, bool, bool); 10] = [
    ("email", "Draft email → Review", "mail", true, true),
    ("linkedin", "LinkedIn task", "user", true, true),
    (
        "ad_audience",
        "Add to ad audience",
        "megaphone",
        false,
        false,
    ),
    ("page", "Show page version", "globe", false, false),
    ("alert", "Alert the owner", "chat", false, false),
    ("crm", "Update CRM field", "building", false, false),
    ("wait", "Wait N days", "clock", false, false),
    (
        "wait_until",
        "Wait until a signal or N days",
        "clock",
        false,
        false,
    ),
    ("if", "If / else", "branch", false, false),
    ("program", "Start 1:1 program", "target", false, false),
];
pub const CONDS: [(&str, &str); 6] = [
    ("replied", "They replied"),
    ("visited", "They visited this week"),
    ("ad_engaged", "Engaged on ads this week"),
    ("tier1", "Tier 1 account"),
    ("has_email", "We have their email"),
    ("engaged", "Account is Engaged"),
];
pub const SIGNALS: [(&str, &str); 4] = [
    ("reply", "a reply"),
    ("visit", "a visit"),
    ("ad", "an ad click"),
    ("any", "any signal"),
];
pub const STAGE_NAMES: [(&str, &str); 4] = [
    ("unknown", "Unknown"),
    ("aware", "Aware"),
    ("engaged", "Engaged"),
    ("opportunity", "Opportunity"),
];
pub const SEGMENTS: [(&str, &str); 5] = [
    ("", "Any"),
    ("fit", "Good fit"),
    ("net-new", "Net new"),
    ("closed-lost", "Closed-lost"),
    ("open-deal", "Open deal"),
];
pub const LIVE_ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "User",
    "Technical",
    "Legal / procurement",
];
pub const MAX_STEPS: usize = 20;
const DAYMS: i64 = 86_400_000;

fn look(list: &[(&'static str, &'static str)], k: &str) -> Option<&'static str> {
    list.iter().find(|x| x.0 == k).map(|x| x.1)
}
pub fn cond_label(c: &str) -> &'static str {
    look(&CONDS, c).unwrap_or("They replied")
}
fn signal_label(s: &str) -> &'static str {
    look(&SIGNALS, s).unwrap_or("a reply")
}
fn stage_name(s: &str) -> String {
    look(&STAGE_NAMES, s).map_or_else(|| s.to_owned(), str::to_owned)
}
fn plural(n: &Value, w: &str) -> String {
    let s = js::string(n);
    let one = n.as_f64() == Some(1.);
    format!("{s} {w}{}", if one { "" } else { "s" })
}
fn s_or<'a>(v: &'a Value, d: &'a str) -> String {
    match v {
        Value::Null => d.to_owned(),
        _ => js::string(v),
    }
}
fn or_num(v: &Value, d: i64) -> Value {
    if v.is_null() { json!(d) } else { v.clone() }
}

pub fn trigger_text(t: &Value) -> String {
    let ty = t["type"].as_str().unwrap_or("");
    match ty {
        "score" => format!("Score crosses {}", js::string(&or_num(&t["above"], 60))),
        "visits" => match t["paths"].as_array().filter(|p| !p.is_empty()) {
            Some(p) => format!(
                "Visits {}",
                p.iter().map(js::string).collect::<Vec<_>>().join(", ")
            ),
            None => "Visits any page".into(),
        },
        "ad" => if js::truthy(&t["clicked"]) {
            "Clicks an ad"
        } else {
            "Engages with ads"
        }
        .into(),
        "people" => format!(
            "{}+ people in {} days",
            js::string(&or_num(&t["n"], 2)),
            js::string(&or_num(&t["days"], 7))
        ),
        "job_change" => "A past champion changes jobs".into(),
        "enters" => {
            let tier = js::truthy(&t["tier"]);
            let a = if tier {
                format!("Enters tier {}", js::string(&t["tier"]))
            } else {
                String::new()
            };
            let b = if js::truthy(&t["stage"]) {
                format!(
                    "{}{}",
                    if tier { "and " } else { "Enters " },
                    stage_name(&js::string(&t["stage"]))
                )
            } else {
                String::new()
            };
            let s = [a, b]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if s.is_empty() {
                "Enters a tier or stage".into()
            } else {
                s
            }
        }
        "form" => "Fills a form".into(),
        "news" => {
            let kinds = t["kinds"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![json!("funding"), json!("hiring")]);
            kinds
                .iter()
                .map(|k| match k.as_str() {
                    Some("funding") => "Raises money",
                    Some("hiring") => "Hires for your roles",
                    _ => "Makes news",
                })
                .collect::<Vec<_>>()
                .join(" or ")
        }
        "new_person" => "New person in the committee".into(),
        "quiet" => format!("Quiet for {} days", js::string(&or_num(&t["days"], 30))),
        "program" => "Added to a 1:1 program".into(),
        "manual" => "When you run it on accounts".into(),
        _ => "undefined".into(),
    }
}
pub fn filter_text(f: &Value) -> String {
    let tiers: Vec<String> = f["tiers"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default();
    let stages: Vec<String> = f["stages"]
        .as_array()
        .map(|a| a.iter().map(|s| stage_name(&js::string(s))).collect())
        .unwrap_or_default();
    let seg = js::string(&f["segment"]);
    let owner = s_or(&f["owner"], "");
    let parts = [
        if !tiers.is_empty() && tiers.len() < 3 {
            format!("Tier {}", tiers.join(", "))
        } else {
            "All tiers".into()
        },
        stages.join(", "),
        if f["segment"].is_null() || seg.is_empty() {
            String::new()
        } else {
            look(&SEGMENTS, &seg).map_or(seg.clone(), str::to_owned)
        },
        if owner.is_empty() {
            String::new()
        } else {
            format!("Owner {owner}")
        },
    ];
    parts
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}
pub fn people_text(p: &Value) -> String {
    let roles: Vec<String> = p["roles"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default();
    let who = if roles.is_empty() {
        "Best person by role".to_owned()
    } else {
        roles.join(", then ")
    };
    let n = p["routes"].as_array().map_or(0, Vec::len);
    format!(
        "{who} · up to {}{}",
        js::string(&p["max"]),
        if n > 0 {
            format!(" · {}", plural(&json!(n), "route"))
        } else {
            String::new()
        }
    )
}
pub fn step_text(s: &Value) -> String {
    match s["type"].as_str().unwrap_or("") {
        "email" => {
            let a = s_or(&s["angle"], "");
            if a.is_empty() {
                "Draft email".into()
            } else {
                format!("Draft email: {a}")
            }
        }
        "linkedin" => if s["task"] == "message" {
            "LinkedIn message task"
        } else {
            "Connect on LinkedIn task"
        }
        .into(),
        "ad_audience" => "Add to the tier's LinkedIn campaign".into(),
        "page" => "Show their page version".into(),
        "alert" => "Alert the owner".into(),
        "crm" => {
            let f = if js::truthy(&s["field"]) {
                js::string(&s["field"])
            } else {
                "a field".into()
            };
            let v = if js::truthy(&s["value"]) {
                js::string(&s["value"])
            } else {
                "…".into()
            };
            format!("Set {f} to {v}")
        }
        "wait" => format!("Wait {}", plural(&or_num(&s["days"], 3), "day")),
        "wait_until" => format!(
            "Wait for {} or {}",
            signal_label(s["signal"].as_str().unwrap_or("reply")),
            plural(&or_num(&s["days"], 5), "day")
        ),
        "if" => format!(
            "If {}",
            cond_label(s["cond"].as_str().unwrap_or("replied")).to_lowercase()
        ),
        "program" => "Start a 1:1 program (8 weeks)".into(),
        _ => "undefined".into(),
    }
}
pub fn stop_text(s: &Value) -> String {
    let on: Vec<&str> = [
        ("reply", "reply"),
        ("meeting", "meeting"),
        ("deal", "open deal"),
        ("unsubscribe", "unsubscribe"),
    ]
    .iter()
    .filter(|(k, _)| js::truthy(&s[*k]))
    .map(|x| x.1)
    .collect();
    if on.is_empty() {
        "Runs to the end".into()
    } else {
        format!("Stops on {}", on.join(", "))
    }
}

/// A play can only tighten the workspace guard: a longer re-entry, a lower cap, more left out.
pub fn effective_guard(g: &Value, ws: &Value) -> Value {
    let n = |v: &Value| js::to_number(v);
    let re = n(&ws["reentryDays"]).max(if g["reentryDays"].is_null() {
        0.
    } else {
        n(&g["reentryDays"])
    });
    let cap = n(&ws["weeklyCap"]).min(if g["weeklyCap"].is_null() {
        f64::INFINITY
    } else {
        n(&g["weeklyCap"])
    });
    let b = |k: &str| js::truthy(&ws[k]) || js::truthy(&g[k]);
    json!({ "reentryDays": js::jnum(re), "weeklyCap": js::jnum(cap), "customers": b("customers"), "openDeals": b("openDeals"), "competitors": b("competitors") })
}

// ---- templates -------------------------------------------------------------------------------------------------------
/// A new step id (Node `sid`): "s" + time and a counter in base 36 + 3 random characters.
pub fn sid() -> String {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let b36 = |mut n: u64| {
        let d = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut s = vec![];
        loop {
            s.push(d[(n % 36) as usize]);
            n /= 36;
            if n == 0 {
                break;
            }
        }
        s.reverse();
        String::from_utf8(s).unwrap_or_default()
    };
    let mut r = [0u8; 3];
    getrandom::fill(&mut r).expect("random");
    let tail: String = r
        .iter()
        .map(|x| b"0123456789abcdefghijklmnopqrstuvwxyz"[(*x % 36) as usize] as char)
        .collect();
    format!(
        "s{}{}{tail}",
        b36(chrono::Utc::now().timestamp_millis() as u64),
        b36(SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    )
}
fn step(ty: &str, o: Value) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(sid()));
    m.insert("type".into(), json!(ty));
    if let Value::Object(o) = o {
        for (k, v) in o {
            m.insert(k, v);
        }
    }
    Value::Object(m)
}
fn spec(trigger: Value, steps: Vec<Value>, accounts: Value, roles: &[&str], max: i64) -> Value {
    let mut acc = json!({ "tiers": [1, 2, 3], "stages": [], "segment": "", "owner": "" });
    if let Value::Object(o) = accounts {
        for (k, v) in o {
            acc[k] = v;
        }
    }
    json!({
        "trigger": trigger, "accounts": acc, "people": { "roles": roles, "max": max, "routes": [] }, "steps": steps,
        "stop": { "reply": true, "meeting": true, "deal": true, "unsubscribe": true },
        "guard": { "reentryDays": null, "weeklyCap": null, "customers": false, "openDeals": false, "competitors": false },
    })
}

/// The 12 templates (the first four are the original four plays).
pub fn templates() -> Vec<Value> {
    let t = |key: &str, legacy: Option<&str>, icon: &str, name: &str, d: &str, spec: Value| {
        let mut o = json!({ "key": key });
        if let Some(l) = legacy {
            o["legacy"] = json!(l);
        }
        o["icon"] = json!(icon);
        o["name"] = json!(name);
        o["description"] = json!(d);
        o["spec"] = spec;
        o
    };
    let e = Value::Null;
    vec![
        t(
            "tier1_pricing",
            Some("pricing"),
            "flame",
            "Tier 1 visits pricing",
            "Alert the owner and draft an email with a customer result",
            spec(
                json!({ "type": "visits", "paths": ["/pricing", "/demo"] }),
                vec![
                    step("alert", e.clone()),
                    step(
                        "email",
                        json!({ "angle": "a customer result that fits them" }),
                    ),
                ],
                json!({ "tiers": [1] }),
                &["Champion", "Economic buyer"],
                1,
            ),
        ),
        t(
            "champion_moved",
            Some("champion"),
            "user",
            "Champion changed jobs",
            "A personal note to a past champion at their new company",
            spec(
                json!({ "type": "job_change" }),
                vec![step(
                    "email",
                    json!({ "angle": "congratulations and how we helped before" }),
                )],
                e.clone(),
                &["Champion"],
                1,
            ),
        ),
        t(
            "buying_group",
            Some("multi"),
            "users",
            "Buying group forming",
            "Two or more people this week: one draft per person",
            spec(
                json!({ "type": "people", "n": 2, "days": 7 }),
                vec![step(
                    "email",
                    json!({ "angle": "something useful for their team" }),
                )],
                json!({ "tiers": [1, 2] }),
                &[],
                2,
            ),
        ),
        t(
            "ads_engaged",
            Some("ads"),
            "megaphone",
            "Engaged on ads",
            "A Connect on LinkedIn task for the owner",
            spec(
                json!({ "type": "ad" }),
                vec![step("linkedin", json!({ "task": "connect" }))],
                e.clone(),
                &["Economic buyer", "Champion"],
                1,
            ),
        ),
        t(
            "score_crossed",
            None,
            "target",
            "Score crossed threshold",
            "Alert, draft, then a LinkedIn task if no reply",
            spec(
                json!({ "type": "score", "above": 60 }),
                vec![
                    step("alert", e.clone()),
                    step(
                        "email",
                        json!({ "angle": "why now, with a customer result" }),
                    ),
                    step("wait_until", json!({ "signal": "reply", "days": 5 })),
                    step(
                        "if",
                        json!({ "cond": "replied", "then": [], "else": [step("linkedin", json!({ "task": "connect" }))] }),
                    ),
                ],
                json!({ "tiers": [1, 2] }),
                &["Champion", "Economic buyer"],
                1,
            ),
        ),
        t(
            "gone_quiet",
            None,
            "clock",
            "Gone quiet",
            "A useful resource with no ask, then back into ads",
            spec(
                json!({ "type": "quiet", "days": 30 }),
                vec![
                    step("email", json!({ "angle": "a useful resource, no ask" })),
                    step("wait", json!({ "days": 7 })),
                    step("ad_audience", e.clone()),
                ],
                json!({ "tiers": [1, 2], "stages": ["aware", "engaged"] }),
                &["Champion"],
                1,
            ),
        ),
        t(
            "new_hire",
            None,
            "user",
            "New hire in the committee",
            "Connect, then a welcome note two days later",
            spec(
                json!({ "type": "new_person" }),
                vec![
                    step("linkedin", json!({ "task": "connect" })),
                    step("wait", json!({ "days": 2 })),
                    step(
                        "email",
                        json!({ "angle": "welcome to the role, one useful idea" }),
                    ),
                ],
                json!({ "tiers": [1, 2] }),
                &[],
                1,
            ),
        ),
        t(
            "competitor_visit",
            None,
            "branch",
            "Competitor page visit",
            "They compare you: alert and a draft on how you differ",
            spec(
                json!({ "type": "visits", "paths": ["/compare", "/vs", "/alternatives"] }),
                vec![
                    step("alert", e.clone()),
                    step(
                        "email",
                        json!({ "angle": "how we compare", "namesCompetitor": true, "competitorYes": false }),
                    ),
                ],
                json!({ "tiers": [1, 2] }),
                &["Champion", "Economic buyer"],
                1,
            ),
        ),
        t(
            "news",
            None,
            "zap",
            "Funding or hiring news",
            "A timely note on their news, then LinkedIn",
            spec(
                json!({ "type": "news", "kinds": ["funding", "hiring"] }),
                vec![
                    step(
                        "email",
                        json!({ "angle": "their news and one relevant result" }),
                    ),
                    step("wait", json!({ "days": 5 })),
                    step("linkedin", json!({ "task": "connect" })),
                ],
                json!({ "tiers": [1, 2] }),
                &["Economic buyer", "Champion"],
                1,
            ),
        ),
        t(
            "open_deal",
            None,
            "check2",
            "Open deal support",
            "Ads, their page and an alert while the owner works the deal",
            spec(
                json!({ "type": "enters", "stage": "opportunity" }),
                vec![
                    step("ad_audience", e.clone()),
                    step("page", e.clone()),
                    step("alert", e.clone()),
                ],
                e.clone(),
                &[],
                1,
            ),
        ),
        t(
            "one_to_one",
            None,
            "target",
            "1:1 program",
            "Start the 8-week 1:1 program for the account",
            spec(
                json!({ "type": "manual" }),
                vec![step("program", json!({ "template": "tier1" }))],
                json!({ "tiers": [1] }),
                &[],
                1,
            ),
        ),
        t(
            "closed_lost",
            None,
            "history",
            "Closed-lost re-engage",
            "A closed-lost account is back: what changed since",
            spec(
                json!({ "type": "visits", "paths": [] }),
                vec![
                    step("alert", e.clone()),
                    step(
                        "email",
                        json!({ "angle": "what changed since we last spoke" }),
                    ),
                    step("wait_until", json!({ "signal": "reply", "days": 7 })),
                    step(
                        "if",
                        json!({ "cond": "replied", "then": [], "else": [step("linkedin", json!({ "task": "message" }))] }),
                    ),
                ],
                json!({ "segment": "closed-lost" }),
                &["Champion", "Economic buyer"],
                1,
            ),
        ),
    ]
}
pub fn template_of(key: &str) -> Option<Value> {
    templates().into_iter().find(|t| t["key"] == key)
}
pub fn template_for_legacy(k: &str) -> Option<Value> {
    templates().into_iter().find(|t| t["legacy"] == k)
}
pub fn blank_spec() -> Value {
    spec(
        json!({ "type": "manual" }),
        vec![step("email", json!({ "angle": "" }))],
        Value::Null,
        &[],
        1,
    )
}

// ---- validation ------------------------------------------------------------------------------------------------------
/// `Number(v)` where a missing key is `undefined` (NaN).
fn num_of(v: Option<&Value>) -> f64 {
    v.map_or(f64::NAN, js::to_number)
}
fn int(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> Value {
    let n = js::round(num_of(v));
    js::jnum(if n.is_finite() { n.min(hi).max(lo) } else { d })
}
fn st(v: Option<&Value>, max: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => js::string(x),
    };
    js::slice(js::trim(&s), max)
}
fn arr(v: Option<&Value>) -> Option<&Vec<Value>> {
    v.and_then(Value::as_array)
}

fn clean_step(s: &Value, depth: u8) -> Option<Value> {
    static ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,40}$").expect("re"));
    let ty = s.get("type").and_then(Value::as_str)?;
    let ty = STEP_TYPES.iter().find(|x| x.0 == ty)?.0;
    if ty == "if" && depth > 0 {
        return None;
    }
    let id = match s.get("id") {
        None | Some(Value::Null) => String::new(),
        Some(v) => js::string(v),
    };
    let mut out = Map::new();
    out.insert(
        "id".into(),
        json!(if ID.is_match(&id) { id } else { sid() }),
    );
    out.insert("type".into(), json!(ty));
    let g = |k: &str| s.get(k);
    match ty {
        "email" => {
            out.insert("angle".into(), json!(st(g("angle"), 200)));
            if g("namesCompetitor").is_some_and(js::truthy) {
                out.insert("namesCompetitor".into(), json!(true));
                out.insert(
                    "competitorYes".into(),
                    json!(g("competitorYes").is_some_and(js::truthy)),
                );
            }
        }
        "linkedin" => {
            out.insert(
                "task".into(),
                json!(if g("task") == Some(&json!("message")) {
                    "message"
                } else {
                    "connect"
                }),
            );
        }
        "crm" => {
            out.insert("field".into(), json!(st(g("field"), 60)));
            out.insert("value".into(), json!(st(g("value"), 120)));
        }
        "wait" => {
            out.insert("days".into(), int(g("days"), 1., 90., 3.));
        }
        "wait_until" => {
            out.insert("days".into(), int(g("days"), 1., 90., 5.));
            let sig = g("signal")
                .and_then(Value::as_str)
                .filter(|x| SIGNALS.iter().any(|y| y.0 == *x))
                .unwrap_or("reply");
            out.insert("signal".into(), json!(sig));
        }
        "if" => {
            let c = g("cond")
                .and_then(Value::as_str)
                .filter(|x| CONDS.iter().any(|y| y.0 == *x))
                .unwrap_or("replied");
            out.insert("cond".into(), json!(c));
            for side in ["then", "else"] {
                let v: Vec<Value> = arr(g(side))
                    .map(|a| a.iter().filter_map(|x| clean_step(x, 1)).take(8).collect())
                    .unwrap_or_default();
                out.insert(side.into(), Value::Array(v));
            }
        }
        "program" => {
            let t = st(g("template"), 40);
            out.insert(
                "template".into(),
                json!(if t.is_empty() { "tier1".into() } else { t }),
            );
        }
        _ => {}
    }
    Some(Value::Object(out))
}

/// Clean what a screen or the Assistant sent. Err: Node's plain words when it can't be a play.
pub fn validate_spec(x: &Value) -> Result<Value, String> {
    let tr_in = x.get("trigger").cloned().unwrap_or(Value::Null);
    let t = tr_in
        .get("type")
        .and_then(Value::as_str)
        .and_then(|t| TRIGGERS.iter().find(|y| y.0 == t))
        .map_or("manual", |y| y.0);
    let tg = |k: &str| tr_in.get(k);
    let mut tr = Map::new();
    tr.insert("type".into(), json!(t));
    match t {
        "score" => {
            tr.insert("above".into(), int(tg("above"), 1., 100., 60.));
        }
        "visits" => {
            let paths: Vec<Value> = arr(tg("paths"))
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            let s = st(Some(p), 80).to_lowercase();
                            format!("/{}", s.trim_start_matches('/'))
                        })
                        .filter(|p| p.encode_utf16().count() > 1)
                        .take(12)
                        .map(Value::from)
                        .collect()
                })
                .unwrap_or_default();
            tr.insert("paths".into(), Value::Array(paths));
        }
        "ad" => {
            tr.insert(
                "clicked".into(),
                json!(tg("clicked").is_some_and(js::truthy)),
            );
        }
        "people" => {
            tr.insert("n".into(), int(tg("n"), 2., 10., 2.));
            tr.insert("days".into(), int(tg("days"), 1., 30., 7.));
        }
        "enters" => {
            let n = num_of(tg("tier"));
            let tier = if [1., 2., 3.].contains(&n) {
                js::jnum(n)
            } else {
                Value::Null
            };
            let stage = tg("stage")
                .and_then(Value::as_str)
                .filter(|s| STAGE_NAMES.iter().any(|y| y.0 == *s))
                .map_or(Value::Null, Value::from);
            let none = tier.is_null() && stage.is_null();
            tr.insert("tier".into(), if none { json!(1) } else { tier });
            tr.insert("stage".into(), stage);
        }
        "news" => {
            let mut k: Vec<Value> = arr(tg("kinds"))
                .map(|a| {
                    a.iter()
                        .filter(|k| {
                            k.as_str()
                                .is_some_and(|s| ["funding", "hiring", "news"].contains(&s))
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            if k.is_empty() {
                k = vec![json!("funding"), json!("hiring")];
            }
            tr.insert("kinds".into(), Value::Array(k));
        }
        "quiet" => {
            tr.insert("days".into(), int(tg("days"), 7., 180., 30.));
        }
        _ => {}
    }
    let a = x.get("accounts").cloned().unwrap_or(Value::Null);
    let mut tiers: Vec<i64> = vec![];
    let tin = arr(a.get("tiers"))
        .cloned()
        .unwrap_or_else(|| vec![json!(1), json!(2), json!(3)]);
    for v in tin {
        let n = js::to_number(&v);
        if [1., 2., 3.].contains(&n) && !tiers.contains(&(n as i64)) {
            tiers.push(n as i64);
        }
    }
    tiers.sort_unstable();
    let stages: Vec<Value> = arr(a.get("stages"))
        .map(|s| {
            s.iter()
                .filter(|v| {
                    v.as_str()
                        .is_some_and(|x| STAGE_NAMES.iter().any(|y| y.0 == x))
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let segment = a
        .get("segment")
        .and_then(Value::as_str)
        .filter(|s| SEGMENTS.iter().any(|y| y.0 == *s))
        .unwrap_or("");
    let accounts = json!({ "tiers": tiers, "stages": stages, "segment": segment, "owner": st(a.get("owner"), 120) });
    if tiers.is_empty() {
        return Err("Pick at least one tier".into());
    }
    let p = x.get("people").cloned().unwrap_or(Value::Null);
    let mut roles: Vec<String> = vec![];
    for r in arr(p.get("roles")).cloned().unwrap_or_default() {
        let s = st(Some(&r), 40);
        if !s.is_empty() && !roles.contains(&s) {
            roles.push(s);
        }
    }
    roles.truncate(6);
    let routes: Vec<Value> = arr(p.get("routes"))
        .map(|rs| {
            rs.iter()
                .take(6)
                .map(|r| {
                    let steps: Vec<Value> = arr(r.get("steps"))
                        .map(|s| {
                            s.iter()
                                .filter_map(|x| clean_step(x, 0))
                                .take(MAX_STEPS)
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({ "role": st(r.get("role"), 40), "steps": steps })
                })
                .filter(|r| r["role"] != "")
                .collect()
        })
        .unwrap_or_default();
    let people = json!({ "roles": roles, "max": int(p.get("max"), 1., 10., 1.), "routes": routes });
    let steps: Vec<Value> = arr(x.get("steps"))
        .map(|s| {
            s.iter()
                .filter_map(|x| clean_step(x, 0))
                .take(MAX_STEPS)
                .collect()
        })
        .unwrap_or_default();
    if steps.is_empty() && people["routes"].as_array().is_none_or(Vec::is_empty) {
        return Err("Add at least one step".into());
    }
    let s = x.get("stop").cloned().unwrap_or(Value::Null);
    let not_false = |k: &str| s.get(k) != Some(&json!(false));
    let stop = json!({ "reply": not_false("reply"), "meeting": not_false("meeting"), "deal": not_false("deal"), "unsubscribe": not_false("unsubscribe") });
    let g = x.get("guard").cloned().unwrap_or(Value::Null);
    let opt = |k: &str, lo: f64, hi: f64, d: f64| match g.get(k) {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) if s.is_empty() => Value::Null,
        v => int(v, lo, hi, d),
    };
    let b = |k: &str| g.get(k).is_some_and(js::truthy);
    let guard = json!({
        "reentryDays": opt("reentryDays", 1., 365., 30.), "weeklyCap": opt("weeklyCap", 1., 50., 3.),
        "customers": b("customers"), "openDeals": b("openDeals"), "competitors": b("competitors"),
    });
    Ok(
        json!({ "trigger": Value::Object(tr), "accounts": accounts, "people": people, "steps": steps, "stop": stop, "guard": guard }),
    )
}

// ---- the interpreter -------------------------------------------------------------------------------------------------
/// Where an enrollment is: step `i`, or the `j`th step of step `i`'s "then"/"else" branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub i: usize,
    pub side: Option<&'static str>,
    pub j: usize,
}
impl Cursor {
    pub fn at(i: usize) -> Self {
        Self {
            i,
            side: None,
            j: 0,
        }
    }
    pub fn from_json(v: &Value) -> Self {
        let side = match v["side"].as_str() {
            Some("then") => Some("then"),
            Some("else") => Some("else"),
            _ => None,
        };
        Self {
            i: v["i"].as_u64().unwrap_or(0) as usize,
            side,
            j: v["j"].as_u64().unwrap_or(0) as usize,
        }
    }
    pub fn to_json(&self) -> Value {
        match self.side {
            Some(s) => json!({ "i": self.i, "side": s, "j": self.j }),
            None => json!({ "i": self.i }),
        }
    }
}

/// The steps this person follows: their role's route, else the play's steps.
pub fn steps_for(spec: &Value, role: Option<&str>) -> Vec<Value> {
    if let Some(r) = spec["people"]["routes"].as_array().and_then(|rs| {
        rs.iter().find(|x| {
            let rr = x["role"].as_str().unwrap_or("");
            !rr.is_empty() && Some(rr) == role
        })
    }) {
        return r["steps"].as_array().cloned().unwrap_or_default();
    }
    spec["steps"].as_array().cloned().unwrap_or_default()
}
pub fn step_at<'a>(steps: &'a [Value], c: &Cursor) -> Option<&'a Value> {
    let s = steps.get(c.i)?;
    match c.side {
        None => Some(s),
        Some(side) => s[side].as_array().and_then(|b| b.get(c.j)),
    }
}
fn next_cursor(steps: &[Value], c: &Cursor) -> Cursor {
    if let Some(side) = c.side {
        let n = steps
            .get(c.i)
            .and_then(|s| s[side].as_array())
            .map_or(0, Vec::len);
        let j = c.j + 1;
        return if j < n {
            Cursor {
                i: c.i,
                side: Some(side),
                j,
            }
        } else {
            Cursor::at(c.i + 1)
        };
    }
    Cursor::at(c.i + 1)
}

/// One enrollment: cursor, status, wake time, when the wait began, why it stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Enrol {
    pub cursor: Cursor,
    pub status: String,
    pub wake_at: Option<i64>,
    pub wait_from: Option<i64>,
    pub reason: String,
}
impl Enrol {
    pub fn to_json(&self) -> Value {
        json!({ "cursor": self.cursor.to_json(), "status": self.status, "wakeAt": self.wake_at, "waitFrom": self.wait_from, "reason": self.reason })
    }
}

/// What the interpreter asks of the outside (the live runner or Test).
pub trait RunIo: Send {
    fn now(&self) -> i64;
    /// Why this enrollment stops now (reply, meeting, deal, unsubscribe), or None.
    fn stop_reason(&mut self) -> BoxFuture<'_, Option<String>>;
    fn cond<'a>(&'a mut self, c: &'a str) -> BoxFuture<'a, bool>;
    /// Did this signal kind come in since `since`?
    fn signal_since<'a>(&'a mut self, kind: &'a str, since: i64) -> BoxFuture<'a, bool>;
    /// Do the action: guardrails first; (outcome "done" | "skipped" | "stopped" | "would", note).
    fn act<'a>(&'a mut self, step: &'a Value) -> BoxFuture<'a, (String, String)>;
    fn log<'a>(
        &'a mut self,
        step: Option<&'a Value>,
        outcome: &'a str,
        note: &'a str,
    ) -> BoxFuture<'a, ()>;
}

fn day_iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Move one enrollment forward until it waits, ends or stops. `fast_waits` (Test): waits pass at once.
pub async fn advance(
    e: &Enrol,
    steps: &[Value],
    io: &mut dyn RunIo,
    fast_waits: bool,
    max: usize,
) -> Enrol {
    let mut cur = e.clone();
    for _ in 0..max {
        if cur.status != "active" && cur.status != "waiting" {
            return cur;
        }
        if let Some(why) = io.stop_reason().await {
            io.log(None, "stopped", &why).await;
            return Enrol {
                status: "stopped".into(),
                reason: why,
                wake_at: None,
                ..cur
            };
        }
        let Some(s) = step_at(steps, &cur.cursor).cloned() else {
            io.log(None, "done", "Reached the end").await;
            return Enrol {
                status: "done".into(),
                wake_at: None,
                ..cur
            };
        };
        let t = io.now();
        let ty = s["type"].as_str().unwrap_or("");
        if ty == "wait" || ty == "wait_until" {
            let days_v = or_num(&s["days"], if ty == "wait" { 3 } else { 5 });
            let days = js::to_number(&days_v);
            let sig = s["signal"].as_str().unwrap_or("reply");
            if fast_waits {
                let note = if ty == "wait" {
                    format!("Would wait {}", plural(&days_v, "day"))
                } else {
                    format!(
                        "Would wait for {}, up to {}",
                        signal_label(sig),
                        plural(&days_v, "day")
                    )
                };
                io.log(Some(&s), "waited", &note).await;
                cur.cursor = next_cursor(steps, &cur.cursor);
                continue;
            }
            let Some(wake) = cur.wake_at else {
                let w = t + (days * DAYMS as f64) as i64;
                io.log(Some(&s), "waiting", &format!("Until {}", day_iso(w)))
                    .await;
                return Enrol {
                    status: "waiting".into(),
                    wake_at: Some(w),
                    wait_from: Some(t),
                    ..cur
                };
            };
            if ty == "wait_until" && io.signal_since(sig, cur.wait_from.unwrap_or(t)).await {
                io.log(Some(&s), "waited", &format!("Got {}", signal_label(sig)))
                    .await;
                cur = Enrol {
                    status: "active".into(),
                    wake_at: None,
                    wait_from: None,
                    cursor: next_cursor(steps, &cur.cursor),
                    ..cur
                };
                continue;
            }
            if t < wake {
                return Enrol {
                    status: "waiting".into(),
                    ..cur
                };
            }
            io.log(
                Some(&s),
                "waited",
                &format!("Waited {}", plural(&days_v, "day")),
            )
            .await;
            cur = Enrol {
                status: "active".into(),
                wake_at: None,
                wait_from: None,
                cursor: next_cursor(steps, &cur.cursor),
                ..cur
            };
            continue;
        }
        if ty == "if" {
            let c = s["cond"].as_str().unwrap_or("replied");
            let yes = io.cond(c).await;
            let side = if yes { "then" } else { "else" };
            io.log(
                Some(&s),
                "branch",
                &format!("{}: {}", cond_label(c), if yes { "yes" } else { "no" }),
            )
            .await;
            let has = s[side].as_array().is_some_and(|a| !a.is_empty());
            cur.cursor = if has {
                Cursor {
                    i: cur.cursor.i,
                    side: Some(side),
                    j: 0,
                }
            } else {
                Cursor::at(cur.cursor.i + 1)
            };
            continue;
        }
        let (outcome, note) = io.act(&s).await;
        io.log(Some(&s), &outcome, &note).await;
        if outcome == "stopped" {
            return Enrol {
                status: "stopped".into(),
                reason: note,
                wake_at: None,
                ..cur
            };
        }
        cur = Enrol {
            status: "active".into(),
            cursor: next_cursor(steps, &cur.cursor),
            ..cur
        };
    }
    cur
}

/// Where an enrollment lands in a new version: the same step by id, else the same position, else the end.
pub fn move_cursor(old: &[Value], new: &[Value], c: &Cursor) -> Cursor {
    if let Some(s) = step_at(old, c) {
        for (i, n) in new.iter().enumerate() {
            if n["id"] == s["id"] {
                return Cursor::at(i);
            }
            for side in ["then", "else"] {
                if let Some(j) = n[side]
                    .as_array()
                    .and_then(|b| b.iter().position(|x| x["id"] == s["id"]))
                {
                    return Cursor {
                        i,
                        side: Some(side),
                        j,
                    };
                }
            }
        }
    }
    Cursor::at(c.i.min(new.len()))
}

/// "Step 3 of 5 · Wait 3 days".
pub fn cursor_label(steps: &[Value], c: &Cursor, status: &str) -> String {
    let s = step_at(steps, c);
    if status == "done" {
        return "Finished".into();
    }
    let Some(s) = s else {
        return "Finished".into();
    };
    format!(
        "Step {} of {}{} · {}",
        c.i + 1,
        steps.len(),
        match c.side {
            Some("then") => " (yes path)",
            Some(_) => " (no path)",
            None => "",
        },
        step_text(s)
    )
}

/// Why an account doesn't match the play's Accounts filter, or None.
pub fn account_matches(
    f: &Value,
    tier: Option<i64>,
    stage: &str,
    segment: Option<&str>,
    owner: Option<&str>,
) -> Option<String> {
    let tiers: Vec<i64> = f["tiers"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    let tier = tier.filter(|t| *t != 0);
    match tier {
        Some(t) if tiers.contains(&t) => {}
        Some(t) => {
            return Some(format!(
                "Tier {t} · the play takes {}",
                if tiers.len() == 3 {
                    "any tier".to_owned()
                } else {
                    format!(
                        "tier {}",
                        tiers
                            .iter()
                            .map(i64::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            ));
        }
        None => return Some("Not a target account".into()),
    }
    let stages: Vec<&str> = f["stages"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !stages.is_empty() && !stages.contains(&stage) {
        return Some(format!("Stage {}", stage_name(stage)));
    }
    let seg = f["segment"].as_str().unwrap_or("");
    if !seg.is_empty() && segment != Some(seg) {
        return Some(format!("Not {}", look(&SEGMENTS, seg).unwrap_or(seg)));
    }
    let ow = f["owner"].as_str().unwrap_or("");
    if !ow.is_empty() && owner.unwrap_or("").to_lowercase() != ow.to_lowercase() {
        return Some(format!("Owner isn't {ow}"));
    }
    None
}

/// Does a new signal fire this event trigger?
pub fn signal_fires(t: &Value, kind: &str, detail: &Value, people7d: Option<f64>) -> bool {
    let p = if !detail["path"].is_null() {
        &detail["path"]
    } else {
        &detail["page"]
    };
    let path = s_or(p, "").to_lowercase();
    let kinds_has = |k: &str| {
        t["kinds"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == k))
    };
    match t["type"].as_str().unwrap_or("") {
        "visits" => {
            (kind == "visit" || kind == "visit_high")
                && t["paths"]
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .is_none_or(|a| {
                        a.iter().any(|p| {
                            let p = js::string(p);
                            path == p
                                || path.starts_with(&format!("{p}/"))
                                || path.starts_with(&format!("{p}-"))
                        })
                    })
        }
        "ad" => {
            if js::truthy(&t["clicked"]) {
                kind == "ad_click"
            } else {
                ["ad", "ad_click", "ad_engaged"].contains(&kind)
            }
        }
        "people" => {
            kind == "multi_person"
                && people7d.unwrap_or_else(|| {
                    if detail["people"].is_null() {
                        2.
                    } else {
                        js::to_number(&detail["people"])
                    }
                }) >= (if t["n"].is_null() {
                    2.
                } else {
                    js::to_number(&t["n"])
                })
        }
        "job_change" => kind == "job_change",
        "form" => kind == "form",
        "news" => {
            if t["kinds"].is_null() {
                kind == "funding" || kind == "hiring"
            } else {
                kinds_has(kind)
            }
        }
        _ => false,
    }
}

fn steps_mut(n: &mut Value) -> &mut Vec<Value> {
    if !n["steps"].is_array() {
        n["steps"] = json!([]);
    }
    n["steps"].as_array_mut().expect("steps")
}

/// The Assistant's stand-in: plain-words edits ("add a 3 day wait", "remove step 2", "only tier 1").
pub fn assist_edit(spec: &Value, text: &str) -> Option<(Value, String)> {
    macro_rules! re {
        ($s:expr) => {{
            static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).expect("re"));
            &*R
        }};
    }
    let t = text.to_lowercase();
    let mut next = spec.clone();
    let num = |r: &Regex| -> f64 {
        r.captures(&t)
            .and_then(|c| c[1].parse::<f64>().ok())
            .unwrap_or(f64::NAN)
    };
    if let Some(c) = re!(r"(?:remove|delete|drop)\s+step\s+([0-9]+)").captures(&t) {
        let i = c[1].parse::<usize>().ok()?.checked_sub(1)?;
        let st = steps_mut(&mut next);
        if i >= st.len() {
            return None;
        }
        let x = st.remove(i);
        return Some((next, format!("Removed step {} ({}).", i + 1, step_text(&x))));
    }
    if re!(r"only tier|tier [0-9] only|just tier").is_match(&t) {
        let mut tiers: Vec<i64> = re!(r"tier\s*([0-9])")
            .captures_iter(&t)
            .filter_map(|c| c[1].parse::<i64>().ok())
            .filter(|n| (1..=3).contains(n))
            .collect();
        if !tiers.is_empty() {
            tiers.sort_unstable();
            tiers.dedup();
            next["accounts"]["tiers"] = json!(tiers);
            let said = format!(
                "Only tier {} accounts now.",
                tiers
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return Some((next, said));
        }
    }
    let days = num(re!(r"([0-9]+)\s*day"));
    if t.contains("wait") && days.is_finite() {
        let s = if re!(r"until|reply|or").is_match(&t) {
            step(
                "wait_until",
                json!({ "days": js::jnum(days), "signal": "reply" }),
            )
        } else {
            step("wait", json!({ "days": js::jnum(days) }))
        };
        let said = format!("Added \"{}\" at the end.", step_text(&s));
        steps_mut(&mut next).push(s);
        return Some((next, said));
    }
    if t.contains("linkedin") && re!(r"add|then|also").is_match(&t) {
        let s = step(
            "linkedin",
            json!({ "task": if t.contains("message") { "message" } else { "connect" } }),
        );
        let said = format!("Added \"{}\" at the end.", step_text(&s));
        steps_mut(&mut next).push(s);
        return Some((next, said));
    }
    if re!(r"email|draft").is_match(&t) && re!(r"add|then|also|another|follow").is_match(&t) {
        let s = step(
            "email",
            json!({ "angle": if t.contains("follow") { "a short follow-up" } else { "" } }),
        );
        let said = format!("Added \"{}\" at the end.", step_text(&s));
        steps_mut(&mut next).push(s);
        return Some((next, said));
    }
    if re!(r"alert|tell (the )?owner|slack").is_match(&t) {
        steps_mut(&mut next).insert(0, step("alert", Value::Null));
        return Some((next, "The owner is alerted first now.".into()));
    }
    if re!(r"\bads?\b|audience").is_match(&t) && re!(r"add|put|then").is_match(&t) {
        let s = step("ad_audience", Value::Null);
        let said = format!("Added \"{}\".", step_text(&s));
        steps_mut(&mut next).push(s);
        return Some((next, said));
    }
    let n = num(re!(r"([0-9]+)"));
    if t.contains("score") && n.is_finite() {
        next["trigger"] = json!({ "type": "score", "above": js::jnum(n) });
        return Some((
            next,
            format!("Starts when the score crosses {}.", js::num_str(n)),
        ));
    }
    if re!(r"cap|a week|per week").is_match(&t) && n.is_finite() {
        next["guard"]["weeklyCap"] = js::jnum(n);
        return Some((
            next,
            format!(
                "Up to {} touches per account a week in this play.",
                js::num_str(n)
            ),
        ));
    }
    None
}
