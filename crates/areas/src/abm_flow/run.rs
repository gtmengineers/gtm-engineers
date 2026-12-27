//! ABM plays that run (`lib/abm-run.ts`): a published play's triggers start one run per account, each run walks the
//! canvas (Do, If, Wait until, Stop) and logs every block it passes. Pure: works on the ABM document as JSON.
//! Ids come from `ids`, which returns a JS `Math.random().toString(36)` style string ("0.xxxxxxxx…").

use super::engine::default_rules;
use super::graph::{cond_text, in_play, meets, stage_ix, stage_label, start_of};
use super::js::{DAY, arr, ensure, ensure_arr, iso, ms, num, obj, s as js, st, truthy};
use chrono::{Datelike, TimeZone, Timelike, Utc};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

pub type Ids<'a> = &'a mut dyn FnMut() -> String;

const MAX_RUNS: usize = 400;
const OPEN: [&str; 3] = ["running", "yes", "waiting"];
const ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical",
    "User",
    "Procurement",
];

/// `uid()`: 8 characters of the random string.
pub fn uid(ids: Ids) -> String {
    ids().chars().skip(2).take(8).collect()
}

/// A random id source for real use (not reproducible): "0." and 11 base-36 characters.
pub fn random_ids() -> impl FnMut() -> String {
    use std::hash::{BuildHasher, Hasher};
    let state = std::collections::hash_map::RandomState::new();
    let mut n: u64 = 0;
    move || {
        n += 1;
        let mut h = state.build_hasher();
        h.write_u64(n);
        let mut x = h.finish();
        let mut out = String::from("0.");
        for _ in 0..11 {
            out.push(char::from_digit((x % 36) as u32, 36).unwrap_or('0'));
            x /= 36;
        }
        out
    }
}

/// A number as Node would store it (integers as integers).
fn jn(f: f64) -> Value {
    if f == f.trunc() && f.abs() < 9e15 {
        json!(f as i64)
    } else {
        json!(f)
    }
}

pub struct Block {
    pub name: &'static str,
    pub credits: f64,
    pub yes: Option<&'static str>,
}
/// `BLOCK`: what each Do block is, what it costs and whether a person approves it.
pub fn block(tpl: &str) -> Option<Block> {
    let b = |name, credits, yes| Some(Block { name, credits, yes });
    match tpl {
        "people" => b("Find people", 6.0, None),
        "research" => b("Research", 4.0, None),
        "aud" => b("Ad audience", 0.0, None),
        "ads" => b("LinkedIn ads", 0.0, None),
        "page" => b("Page", 3.0, Some("you")),
        "case" => b("Business case page", 3.0, Some("you")),
        "post" => b("Rep post", 1.0, Some("rep")),
        "brief" => b("Brief for the rep", 1.0, Some("rep")),
        "email" => b("Email", 1.0, Some("you")),
        "linkedin" => b("LinkedIn task", 0.0, None),
        "crm" => b("Update HubSpot", 0.0, None),
        "program" => b("1:1 program", 0.0, None),
        "mail" => b("Mail", 0.0, Some("mail")),
        "invite" => b("Event invite", 0.0, Some("mail")),
        "tell" => b("Tell the rep", 0.0, None),
        _ => None,
    }
}
fn tpl(x: &Value) -> String {
    x["tpl"].as_str().unwrap_or("").to_owned()
}

/// `stepKeys`: Do blocks → the play's step keys (Runs columns).
pub fn step_keys(g: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(st0) = start_of(g) else {
        return out;
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut done: HashSet<String> = HashSet::new();
    let mut q: VecDeque<String> = VecDeque::from([js(&st0["id"])]);
    while let Some(id) = q.pop_front() {
        if !done.insert(id.clone()) {
            continue;
        }
        if let Some(x) = arr(&g["nodes"]).iter().find(|y| js(&y["id"]) == id)
            && x["kind"] == "do"
        {
            let mut k = if x["tpl"].is_null() {
                js(&x["id"])
            } else {
                js(&x["tpl"])
            };
            while seen.contains(&k) {
                k.push('2');
            }
            seen.insert(k.clone());
            out.insert(js(&x["id"]), k);
        }
        for e in arr(&g["edges"]).iter().filter(|y| js(&y["from"]) == id) {
            q.push_back(js(&e["to"]));
        }
    }
    out
}

/// `nodeLabel`.
pub fn node_label(x: &Value) -> String {
    match x["kind"].as_str() {
        Some("do") => block(&tpl(x)).map_or("Do", |b| b.name).into(),
        Some("if") => format!("If · {}", cond_text(x)),
        Some("wait") => {
            let until = x["until"].as_str();
            if until == Some("days") {
                format!(
                    "Wait until {} days pass",
                    x["days"].as_f64().map_or("2".into(), num)
                )
            } else {
                let what = match until {
                    Some("visit") => "a visit",
                    Some("reply") => "a reply",
                    _ => "an ad click",
                };
                format!(
                    "Wait until {what} or {} days",
                    x["days"].as_f64().map_or("7".into(), num)
                )
            }
        }
        Some("stop") => "Stop".into(),
        _ => "Start".into(),
    }
}

fn stop_why(p: &Value, a: Option<&Value>, r: &Value) -> Option<String> {
    let a = match a {
        None => return Some("No longer a target account".into()),
        Some(a) => a,
    };
    if truthy(&a["paused"]) {
        return Some(format!("Paused by {}", js(&a["paused"]["by"])));
    }
    if stage_ix(st(&a["stage"])) > stage_ix(st(&p["stage"])) {
        return Some(format!("Moved to {}", stage_label(st(&a["stage"]))));
    }
    if truthy(&a["deal"]) && ms(&a["deal"]["opened"]) >= ms(&r["started"]) {
        return Some("A deal opened".into());
    }
    if arr(&a["signals"])
        .iter()
        .any(|x| x["kind"] == "demo" && ms(&x["at"]) >= ms(&r["started"]))
    {
        return Some("They replied or asked for a demo".into());
    }
    None
}

/// `mailVia`: which of the customer's own tools sends each kind.
pub fn mail_via(t: &Value, kind: &str) -> Option<&'static str> {
    let on = |k: &str| truthy(&t[k]);
    match kind {
        "gift" => {
            if on("goody") {
                Some("goody")
            } else if on("snappy") {
                Some("snappy")
            } else {
                None
            }
        }
        "card" => on("thanks").then_some("thanks"),
        _ => {
            if on("lob") {
                Some("lob")
            } else if on("postgrid") {
                Some("postgrid")
            } else if on("thanks") {
                Some("thanks")
            } else {
                None
            }
        }
    }
}
pub fn any_mail_tool(t: &Value) -> bool {
    truthy(t) && t.as_object().is_some_and(|m| m.values().any(truthy))
}
fn mail_kind_label(k: &str) -> &'static str {
    match k {
        "postcard" => "Postcard",
        "card" => "Handwritten card",
        "gift" => "Gift",
        _ => "undefined",
    }
}

/// `mailPlan`: who gets the mail and how ({to, via, kind, message, gift}); None = no tool or no one.
pub fn mail_plan(s: &Value, a: &Value, x: &Value) -> Option<Value> {
    let t = &s["setup"]["mailTools"];
    let invite = x["tpl"] == "invite";
    let cfg = if x["mail"].is_null() {
        let kind = if invite {
            "postcard"
        } else if mail_via(t, "gift").is_some() {
            "gift"
        } else {
            "postcard"
        };
        let message = if invite {
            "{first_name}, we'd like you at our roundtable for {company}'s peers. Details on the back."
        } else {
            "{first_name}, a small thank-you from us."
        };
        json!({ "kind": kind, "message": message })
    } else {
        x["mail"].clone()
    };
    let wanted = js(&cfg["kind"]);
    let kind = [wanted.as_str(), "postcard", "gift"]
        .into_iter()
        .find(|k| mail_via(t, k).is_some())?
        .to_owned();
    let via = mail_via(t, &kind)?;
    let people: Vec<&Value> = arr(&a["people"])
        .iter()
        .filter(|y| kind != "gift" || truthy(&y["email"]))
        .collect();
    let role = if cfg["role"].is_null() {
        json!("Champion")
    } else {
        cfg["role"].clone()
    };
    let who = people
        .iter()
        .find(|y| y["role"] == role)
        .or_else(|| people.iter().find(|y| y["role"] == "Champion"))
        .or_else(|| people.first())?;
    let name = js(&who["name"]);
    let first = name.split(' ').next().unwrap_or(&name).to_owned();
    let message = js(&cfg["message"])
        .replace("{first_name}", &first)
        .replace("{company}", &js(&a["name"]));
    let gift = if kind == "gift" {
        if cfg["gift"].is_null() {
            json!({ "id": "", "name": "Gift of choice" })
        } else {
            cfg["gift"].clone()
        }
    } else {
        Value::Null
    };
    Some(obj(vec![
        (
            "to",
            obj(vec![
                ("name", who["name"].clone()),
                ("title", who["title"].clone()),
                ("email", who["email"].clone()),
                ("company", a["name"].clone()),
            ]),
        ),
        ("via", json!(via)),
        ("kind", json!(kind)),
        ("message", json!(message)),
        ("gift", gift),
    ]))
}

struct Res {
    out: String,
    credits: f64,
    wait: bool,
    skip: Option<&'static str>,
}
fn res(out: impl Into<String>, credits: f64) -> Res {
    Res {
        out: out.into(),
        credits,
        wait: false,
        skip: None,
    }
}

fn set_cell(
    s: &mut Value,
    pi: usize,
    aid: &str,
    key: &str,
    state: &str,
    v: &str,
    sub: Option<String>,
) {
    let cells = ensure(&mut s["plays"][pi], "cells", json!({}));
    let row = ensure(cells, aid, json!({}));
    row[key] = obj(vec![
        ("state", json!(state)),
        ("v", json!(v)),
        ("s", sub.map_or(Value::Null, Value::String)),
    ]);
}

/// The account owner, or "you"/"the rep"/"the team" when there is none.
fn owner_or(a: &Value, none: &str) -> String {
    if a["owner"] == "–" {
        none.into()
    } else {
        js(&a["owner"])
    }
}
fn lead_or_you(s: &Value) -> Value {
    if truthy(&s["plan"]["lead"]) {
        s["plan"]["lead"].clone()
    } else {
        json!("You")
    }
}
fn task_owner(s: &Value, a: &Value) -> Value {
    if a["owner"] == "–" {
        lead_or_you(s)
    } else {
        a["owner"].clone()
    }
}
fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { one.into() } else { many.into() }
}

/// One Do block, for real on the account.
#[allow(clippy::too_many_arguments)]
fn do_block(
    s: &mut Value,
    pi: usize,
    ai: usize,
    x: &Value,
    key: &str,
    now: f64,
    dry: bool,
    rules: &Value,
    ids: Ids,
) -> Res {
    let p = s["plays"][pi].clone();
    let a = s["accounts"][ai].clone();
    let aid = js(&a["id"]);
    let t = tpl(x);
    let b = block(&t);
    let (bname, bcredits) = b.as_ref().map_or(("Do", 0.0), |b| (b.name, b.credits));
    macro_rules! cell {
        ($state:expr, $v:expr, $sub:expr) => {
            if !dry {
                set_cell(s, pi, &aid, key, $state, $v, $sub);
            }
        };
    }
    if let Some(only) = x["onlyIf"].as_array().filter(|o| !o.is_empty())
        && only.iter().any(|k| !meets(rules, s, &a, st(k), None, now))
    {
        cell!("off", "Skipped", Some("Only run if: not met".into()));
        return Res {
            skip: Some("only run if"),
            ..res("Skipped: its “only run if” isn’t met", 0.0)
        };
    }
    let pstage = st(&p["stage"]).to_owned();
    let aname = js(&a["name"]);
    let open_ask = |s: &Value| {
        arr(&s["asks"]).iter().any(|y| {
            y["nodeId"] == x["id"]
                && y["accountId"] == a["id"]
                && y["playId"] == p["id"]
                && (y["status"] == "writing" || y["status"] == "waiting")
        })
    };
    match t.as_str() {
        "research" => {
            if !dry {
                let acc = &mut s["accounts"][ai];
                if acc["checkAsked"].is_null() {
                    acc["checkAsked"] = json!(iso(now));
                }
            }
            cell!(
                "run",
                "Checking",
                Some("The report lands in a few minutes".into())
            );
            res(
                "Research check asked · the report lands on the account in a few minutes",
                bcredits,
            )
        }
        "people" => {
            let miss: Vec<&str> = ROLES
                .iter()
                .copied()
                .filter(|r| !arr(&a["people"]).iter().any(|p| p["role"] == *r))
                .take(3)
                .collect();
            if !dry && !miss.is_empty() {
                s["accounts"][ai]["peopleAsked"] =
                    json!({ "roles": miss, "at": iso(now), "play": p["name"] });
            }
            let joined = miss.join(", ");
            if miss.is_empty() {
                cell!("ok", "Complete", Some("Every buying role filled".into()));
                res("Buying group already complete", 0.0)
            } else {
                cell!("run", "Searching", Some(format!("Looking for: {joined}")));
                res(
                    format!(
                        "Looking for {} · they're added to the buying group as they're found",
                        joined.to_lowercase()
                    ),
                    bcredits.min(miss.len() as f64 * 2.0),
                )
            }
        }
        "aud" | "ads" => {
            if !truthy(&s["setup"]["connected"]["linkedin"]) {
                cell!("off", "Waits", Some("LinkedIn Ads not connected".into()));
                return Res {
                    skip: Some("linkedin"),
                    ..res("Skipped: LinkedIn Ads isn’t connected", 0.0)
                };
            }
            let mut ci = arr(&s["campaigns"]).iter().position(|y| {
                y["stage"] == p["stage"] && !truthy(&y["accountId"]) && !truthy(&y["industry"])
            });
            let fallback = format!("{} · from plays", stage_label(&pstage));
            if ci.is_none() && !dry {
                let c = json!({ "id": format!("ca-{}-{}", pstage, uid(ids)), "name": fallback, "stage": p["stage"], "daily": 25, "status": "ready", "impressions": 0, "clicks": 0, "spend": 0 });
                let cs = ensure_arr(s, "campaigns");
                cs.push(c);
                ci = Some(cs.len() - 1);
            }
            let c = ci.map(|i| s["campaigns"][i].clone());
            let name = c.as_ref().map_or(fallback.clone(), |c| js(&c["name"]));
            if let Some(c) = &c
                && truthy(&c["linkedin"])
                && (c["linkedin"]["state"] == "active" || c["linkedin"]["state"] == "paused")
            {
                cell!("ok", "In the campaign", Some("Running on LinkedIn".into()));
                return res(
                    format!(
                        "In “{name}”, running on LinkedIn · it joins when you press “Add new companies on LinkedIn” on the campaign"
                    ),
                    0.0,
                );
            }
            if !c.as_ref().is_some_and(|c| truthy(&c["li"])) {
                if !dry
                    && t == "ads"
                    && let Some(i) = ci
                {
                    s["campaigns"][i]["status"] = json!("waiting");
                }
                cell!("ok", "Set it up once", Some(name.clone()));
                return res(
                    format!(
                        "“{name}” needs setting up once (objective and ad) · after that the play keeps its companies up to date"
                    ),
                    0.0,
                );
            }
            let i = ci.expect("campaign");
            if !dry {
                s["campaigns"][i]["pushAsked"] = json!(iso(now));
                if t == "ads" && s["campaigns"][i]["status"] != "live" {
                    s["campaigns"][i]["status"] = json!("waiting");
                }
            }
            cell!(
                "ok",
                "Updating the draft",
                Some(if t == "ads" {
                    "You launch it".into()
                } else {
                    name.clone()
                })
            );
            res(
                format!(
                    "{aname} is in “{name}” · its LinkedIn draft is updated, nothing spends{}",
                    if t == "ads" { " · you launch it" } else { "" }
                ),
                0.0,
            )
        }
        "page" | "case" => {
            if !dry && !open_ask(s) {
                let ask = obj(vec![
                    ("id", json!(format!("ak-{}", uid(ids)))),
                    ("playId", p["id"].clone()),
                    ("nodeId", x["id"].clone()),
                    ("accountId", a["id"].clone()),
                    ("stepKey", json!(key)),
                    ("kind", json!("page")),
                    ("uses", x["uses"].clone()),
                    ("status", json!("writing")),
                    ("at", json!(iso(now))),
                ]);
                ensure_arr(s, "asks").insert(0, ask);
            }
            cell!(
                "wait",
                "Your Claude is writing",
                Some("Approve it in Pages".into())
            );
            Res {
                wait: true,
                ..res(
                    format!(
                        "{aname}'s version of your page is being written by your Claude · approve it in Pages"
                    ),
                    bcredits,
                )
            }
        }
        "post" | "brief" => {
            if !dry && !open_ask(s) {
                let ask = obj(vec![
                    ("id", json!(format!("ak-{}", uid(ids)))),
                    ("playId", p["id"].clone()),
                    ("nodeId", x["id"].clone()),
                    ("accountId", a["id"].clone()),
                    ("stepKey", json!(key)),
                    ("kind", json!(t)),
                    ("uses", x["uses"].clone()),
                    ("status", json!("writing")),
                    ("at", json!(iso(now))),
                ]);
                ensure_arr(s, "asks").insert(0, ask);
            }
            let rep = owner_or(&a, "the rep");
            cell!("wait", "Your Claude is writing", Some(format!("For {rep}")));
            Res {
                wait: true,
                ..res(
                    format!("{bname} being written by your Claude · waits for {rep}"),
                    bcredits,
                )
            }
        }
        "mail" | "invite" => {
            if let Some(m) = mail_plan(s, &a, x) {
                let waiting = arr(&s["mail"]).iter().any(|y| {
                    y["nodeId"] == x["id"]
                        && y["accountId"] == a["id"]
                        && y["playId"] == p["id"]
                        && y["status"] == "waiting"
                });
                if !dry && !waiting {
                    let test = s["setup"]["mailTools"][st(&m["via"])] == "test";
                    let mut item = obj(vec![
                        ("id", json!(format!("ml-{}", uid(ids)))),
                        ("playId", p["id"].clone()),
                        ("runId", json!("")),
                        ("nodeId", x["id"].clone()),
                        ("accountId", a["id"].clone()),
                        ("stepKey", json!(key)),
                    ]);
                    for (k, v) in m.as_object().cloned().unwrap_or_default() {
                        item[k] = v;
                    }
                    item["status"] = json!("waiting");
                    item["at"] = json!(iso(now));
                    item["test"] = json!(test);
                    ensure_arr(s, "mail").insert(0, item);
                }
                let to = js(&m["to"]["name"]);
                cell!(
                    "wait",
                    "Waiting for you",
                    Some(format!("{} to {to}", mail_kind_label(st(&m["kind"]))))
                );
                let what = match st(&m["kind"]) {
                    "gift" => format!(
                        "{} by email",
                        m["gift"]["name"]
                            .as_str()
                            .map_or("A gift".into(), str::to_owned)
                    ),
                    "card" => "A handwritten card".into(),
                    _ => "A postcard".into(),
                };
                let title = if truthy(&m["to"]["title"]) {
                    format!(" ({})", js(&m["to"]["title"]))
                } else {
                    String::new()
                };
                return Res {
                    wait: true,
                    ..res(format!("{what} to {to}{title} · waits for your yes"), 0.0)
                };
            }
            let text = if t == "mail" {
                format!("Mail to {aname}")
            } else {
                format!("Event invite for {aname}")
            };
            if !dry {
                let note = format!(
                    "From “{}” · {}",
                    js(&p["name"]),
                    if !any_mail_tool(&s["setup"]["mailTools"]) {
                        "connect Lob or Goody in Settings › Connections to send it from the play"
                    } else {
                        "no one in the buying group to send it to yet"
                    }
                );
                let task = json!({ "id": format!("t-{}", uid(ids)), "text": text, "owner": task_owner(s, &a), "due": iso(now + 3.0 * DAY), "week": "this", "accountId": a["id"], "note": note });
                ensure_arr(s, "tasks").push(task);
            }
            let you = owner_or(&a, "you");
            cell!("ok", "Task made", Some(format!("For {you}")));
            res(format!("{text}: a task for {you}, due in 3 days"), 0.0)
        }
        "email" => {
            let roles: Vec<Value> = match x["email"]["roles"].as_array() {
                Some(r) if !r.is_empty() => r.clone(),
                _ => vec![json!("Champion")],
            };
            let recent_to: Vec<Value> = arr(&s["asks"])
                .iter()
                .filter(|y| {
                    y["kind"] == "email"
                        && now - ms(&y["at"]) < 7.0 * DAY
                        && y["status"] != "skipped"
                })
                .map(|y| y["to"]["personId"].clone())
                .collect();
            let mut uniq: Vec<Value> = vec![];
            for v in recent_to {
                if !uniq.contains(&v) {
                    uniq.push(v);
                }
            }
            let recent_to = uniq;
            let by_signal = x["email"]["who"] == "signal";
            let sig: Vec<&Value> = arr(&a["signals"])
                .iter()
                .filter(|y| {
                    !truthy(&y["ignored"])
                        && truthy(&y["tag"])
                        && truthy(&y["personId"])
                        && now - ms(&y["at"]) < 30.0 * DAY
                })
                .collect();
            let who: Vec<&Value> = arr(&a["people"])
                .iter()
                .filter(|y| {
                    truthy(&y["email"])
                        && !recent_to.contains(&y["id"])
                        && if by_signal {
                            sig.iter().any(|z| z["personId"] == y["id"])
                        } else {
                            truthy(&y["role"]) && roles.contains(&y["role"])
                        }
                })
                .collect();
            if who.is_empty() {
                let none = if by_signal {
                    "no one behind the signal with an email".to_owned()
                } else {
                    format!(
                        "no {} with an email",
                        roles
                            .iter()
                            .map(js)
                            .collect::<Vec<_>>()
                            .join(" or ")
                            .to_lowercase()
                    )
                };
                let mut cap = none.clone();
                cap.replace_range(0..1, &none[0..1].to_uppercase());
                cell!("off", "No one to email", Some(cap));
                return Res {
                    skip: Some("no one"),
                    ..res(
                        format!(
                            "Skipped: {none}{}",
                            if recent_to.is_empty() {
                                ""
                            } else {
                                " (or emailed in the last 7 days)"
                            }
                        ),
                        0.0,
                    )
                };
            }
            if !dry {
                for y in &who {
                    let uses = if by_signal {
                        let mut u: Vec<Value> = arr(&x["uses"]).to_vec();
                        u.extend(
                            sig.iter()
                                .filter(|z| z["personId"] == y["id"])
                                .take(2)
                                .map(|z| z["what"].clone()),
                        );
                        Value::Array(u)
                    } else {
                        x["uses"].clone()
                    };
                    let ask = obj(vec![
                        ("id", json!(format!("ak-{}", uid(ids)))),
                        ("playId", p["id"].clone()),
                        ("nodeId", x["id"].clone()),
                        ("accountId", a["id"].clone()),
                        ("stepKey", json!(key)),
                        ("kind", json!("email")),
                        ("uses", uses),
                        (
                            "to",
                            obj(vec![
                                ("personId", y["id"].clone()),
                                ("name", y["name"].clone()),
                                ("email", y["email"].clone()),
                                ("title", y["title"].clone()),
                                ("role", y["role"].clone()),
                            ]),
                        ),
                        ("status", json!("writing")),
                        ("at", json!(iso(now))),
                    ]);
                    ensure_arr(s, "asks").insert(0, ask);
                }
            }
            let n = who.len();
            let es = plural(n, "", "s");
            cell!(
                "wait",
                "Your Claude is writing",
                Some(format!("{n} email{es} to review"))
            );
            Res {
                wait: true,
                ..res(
                    format!(
                        "{n} email{es} ({}) being written by your Claude · wait for your yes",
                        who.iter()
                            .map(|y| js(&y["name"]))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    n as f64,
                )
            }
        }
        "linkedin" => {
            let who: Vec<&Value> = arr(&a["people"])
                .iter()
                .filter(|y| truthy(&y["role"]))
                .take(3)
                .collect();
            let message = x["task"] == "message";
            if !dry {
                for y in &who {
                    let task = json!({
                        "id": format!("t-{}", uid(ids)),
                        "text": format!("{} {} ({}) on LinkedIn", if message { "Message" } else { "Connect with" }, js(&y["name"]), js(&y["title"])),
                        "owner": task_owner(s, &a), "due": iso(now + 2.0 * DAY), "week": "this", "accountId": a["id"],
                        "note": format!("{aname} · from “{}”{}", js(&p["name"]), if truthy(&y["linkedin"]) { format!(" · {}", js(&y["linkedin"])) } else { String::new() }),
                    });
                    ensure_arr(s, "tasks").push(task);
                }
            }
            let you = owner_or(&a, "you");
            let n = who.len();
            if n > 0 {
                cell!("ok", &format!("{n} tasks"), Some(format!("For {you}")));
                res(
                    format!(
                        "{n} LinkedIn task{} for {you}: {} {}",
                        plural(n, "", "s"),
                        if message { "message" } else { "connect with" },
                        who.iter()
                            .map(|y| js(&y["name"]))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    0.0,
                )
            } else {
                cell!("off", "No one yet", Some(format!("For {you}")));
                Res {
                    skip: Some("no one"),
                    ..res("Skipped: no one in the buying group yet", 0.0)
                }
            }
        }
        "crm" => {
            let typed = x["crm"]["text"].as_str().map(str::trim).unwrap_or("");
            let nx = if typed.is_empty() {
                format!(
                    "{}: {}",
                    js(&p["name"]),
                    if truthy(&a["latest"]) {
                        js(&a["latest"])
                    } else {
                        stage_label(st(&a["stage"]))
                    }
                )
            } else {
                typed.to_owned()
            };
            if !dry {
                let who = if x["crm"]["who"].is_null() {
                    json!("sales")
                } else {
                    x["crm"]["who"].clone()
                };
                s["accounts"][ai]["next"] = json!({ "who": who, "text": nx });
            }
            let hub = truthy(&s["setup"]["connected"]["hubspot"]);
            cell!(
                "ok",
                "Updated",
                Some(
                    if hub {
                        "HubSpot card"
                    } else {
                        "On the account"
                    }
                    .into()
                )
            );
            res(
                format!(
                    "Next step: “{nx}”{}",
                    if hub {
                        " · on the account's HubSpot card at the next sync"
                    } else {
                        " · saved on the account (HubSpot isn't connected)"
                    }
                ),
                0.0,
            )
        }
        "program" => {
            if !dry {
                s["accounts"][ai]["priority"] = json!("1:1");
                let task = json!({ "id": format!("t-{}", uid(ids)), "text": format!("Plan the 1:1 program for {aname}"), "owner": lead_or_you(s), "due": iso(now + 2.0 * DAY), "week": "this", "accountId": a["id"], "note": format!("From “{}” · its own page, ads and a weekly check", js(&p["name"])) });
                ensure_arr(s, "tasks").push(task);
            }
            cell!(
                "ok",
                "1:1",
                Some("Its own page, ads and weekly check".into())
            );
            res(
                format!(
                    "{aname} moved to 1:1: plays for 1:1 accounts pick it up, and a task to plan its program"
                ),
                0.0,
            )
        }
        "tell" => {
            let latest = if truthy(&a["latest"]) {
                Some(js(&a["latest"]))
            } else {
                None
            };
            if !dry {
                let text = format!(
                    "{aname}: {} · from “{}”{}",
                    latest
                        .clone()
                        .unwrap_or_else(|| format!("now in {}", stage_label(st(&a["stage"])))),
                    js(&p["name"]),
                    if truthy(&a["next"]["text"]) {
                        format!(" · next: {}", js(&a["next"]["text"]))
                    } else {
                        String::new()
                    }
                );
                let tell = json!({ "id": format!("tl-{}", uid(ids)), "accountId": a["id"], "owner": a["owner"], "at": iso(now), "text": text });
                ensure_arr(s, "tells").insert(0, tell);
                let note = json!({ "id": format!("{aid}-n{}", uid(ids)), "at": iso(now), "by": "Agent", "kind": "agent", "text": format!("“{}”: told {} · {}", js(&p["name"]), owner_or(&a, "the team"), latest.clone().unwrap_or_else(|| stage_label(st(&a["stage"])))) });
                ensure_arr(&mut s["accounts"][ai], "notes").insert(0, note);
            }
            let slack = truthy(&s["setup"]["connected"]["slack"]);
            let how = if slack { "Slack and email" } else { "Email" };
            cell!("ok", "Sent", Some(how.into()));
            res(
                format!(
                    "Told {} by {}",
                    owner_or(&a, "the team"),
                    if slack { "Slack and email" } else { "email" }
                ),
                0.0,
            )
        }
        _ => {
            cell!("ok", "Done", None);
            res("Done", bcredits)
        }
    }
}

/// Has what a Wait until block waits for happened since it started?
fn wait_met(a: &Value, x: &Value, from: f64, now: f64) -> Option<String> {
    let sig: Vec<&Value> = arr(&a["signals"])
        .iter()
        .filter(|y| ms(&y["at"]) >= from)
        .collect();
    let until = x["until"].as_str();
    let any = |ks: &[&str]| sig.iter().any(|y| ks.contains(&st(&y["kind"])));
    if until == Some("visit") && any(&["pricing", "strong", "content", "other"]) {
        return Some("Someone visited the site".into());
    }
    if until == Some("reply") && any(&["demo"]) {
        return Some("Someone replied".into());
    }
    if until == Some("click") && any(&["ad"]) {
        return Some("An ad click".into());
    }
    let days = x["days"]
        .as_f64()
        .unwrap_or(if until == Some("days") { 2.0 } else { 7.0 });
    (now - from >= days * DAY).then(|| format!("{} days passed", num(days)))
}

fn log(
    steps: &mut Vec<Value>,
    path: &mut Vec<Value>,
    x: &Value,
    now: f64,
    out: &str,
    credits: f64,
    why: Option<String>,
) {
    let label = node_label(x);
    steps.push(obj(vec![
        ("node", x["id"].clone()),
        ("label", json!(label)),
        ("at", json!(iso(now))),
        ("out", json!(out)),
        ("ok", json!(true)),
        (
            "credits",
            if credits != 0.0 && !credits.is_nan() {
                jn(credits)
            } else {
                Value::Null
            },
        ),
        ("why", why.map_or(Value::Null, Value::String)),
    ]));
    path.push(json!(label));
}

/// `advance`: move one run as far as it can go now. `dry` changes nothing outside the run and skips waits and
/// approvals. `s` is the whole document, `pi` the play's index, `r` the run (taken out of the play).
#[allow(clippy::too_many_arguments)]
pub fn advance(
    s: &mut Value,
    pi: usize,
    g: &Value,
    r: &mut Value,
    now: f64,
    dry: bool,
    rules: &Value,
    ids: Ids,
) -> bool {
    let keys = step_keys(g);
    let mut moved = false;
    let mut guard = 0;
    let ai = arr(&s["accounts"])
        .iter()
        .position(|x| x["id"] == r["accountId"]);
    let stop = if dry {
        None
    } else {
        stop_why(&s["plays"][pi], ai.map(|i| &s["accounts"][i]), r)
    };
    if let Some(stop) = stop
        && r["status"] != "done"
    {
        r["status"] = json!("stopped");
        r["note"] = json!(stop);
        r["queue"] = json!([]);
        r["updated"] = json!(iso(now));
        return true;
    }
    let Some(ai) = ai else {
        return false;
    };
    let mut queue: VecDeque<String> = arr(&r["queue"]).iter().map(js).collect();
    let mut seen: Vec<String> = arr(&r["seen"]).iter().map(js).collect();
    let mut steps: Vec<Value> = arr(&r["steps"]).to_vec();
    let mut path: Vec<Value> = arr(&r["path"]).to_vec();
    let mut blocked: Vec<String> = vec![];
    let edges = arr(&g["edges"]).to_vec();
    let next = |id: &str, label: Option<&str>, seen: &Vec<String>, queue: &mut VecDeque<String>| {
        for e in edges
            .iter()
            .filter(|y| js(&y["from"]) == id && label.is_none_or(|l| y["label"] == l))
        {
            let to = js(&e["to"]);
            if !seen.contains(&to) && !queue.contains(&to) {
                queue.push_back(to);
            }
        }
    };
    let pid = s["plays"][pi]["id"].clone();
    let aid_v = s["accounts"][ai]["id"].clone();
    let aid = js(&aid_v);
    let started = ms(&r["started"]);
    while !queue.is_empty() && guard < 60 {
        guard += 1;
        let id = queue.pop_front().expect("queue");
        let Some(x) = arr(&g["nodes"])
            .iter()
            .find(|y| js(&y["id"]) == id)
            .cloned()
        else {
            continue;
        };
        let at = json!(iso(now));
        match x["kind"].as_str() {
            Some("start") => {
                seen.push(id.clone());
                next(&id, None, &seen, &mut queue);
                moved = true;
                continue;
            }
            Some("stop") => {
                seen.push(id.clone());
                log(&mut steps, &mut path, &x, now, "Stopped here", 0.0, None);
                moved = true;
                continue;
            }
            Some("if") => {
                let cond = if x["cond"].is_null() {
                    "roles".to_owned()
                } else {
                    js(&x["cond"])
                };
                let yes = meets(rules, s, &s["accounts"][ai], &cond, x["n"].as_f64(), now);
                seen.push(id.clone());
                log(
                    &mut steps,
                    &mut path,
                    &x,
                    now,
                    if yes { "Yes" } else { "No" },
                    0.0,
                    Some(format!(
                        "{}: {}",
                        cond_text(&x),
                        if yes { "met" } else { "not met" }
                    )),
                );
                next(&id, Some(if yes { "yes" } else { "no" }), &seen, &mut queue);
                moved = true;
                continue;
            }
            Some("wait") => {
                if !dry {
                    if r["waitFrom"].is_null() {
                        r["waitFrom"] = json!(iso(now));
                    }
                    let Some(met) = wait_met(&s["accounts"][ai], &x, ms(&r["waitFrom"]), now)
                    else {
                        blocked.push(id.clone());
                        continue;
                    };
                    if let Some(m) = r.as_object_mut() {
                        m.shift_remove("waitFrom");
                    }
                    seen.push(id.clone());
                    log(&mut steps, &mut path, &x, now, &met, 0.0, None);
                } else {
                    seen.push(id.clone());
                    log(
                        &mut steps,
                        &mut path,
                        &x,
                        now,
                        "Skipped in a test",
                        0.0,
                        None,
                    );
                }
                next(&id, None, &seen, &mut queue);
                moved = true;
                continue;
            }
            _ => {}
        }
        // Do
        let t = tpl(&x);
        let key = keys.get(&id).cloned().unwrap_or_else(|| {
            if x["tpl"].is_null() {
                id.clone()
            } else {
                t.clone()
            }
        });
        let b = block(&t);
        if let Some(b) = b.as_ref().filter(|b| b.yes.is_some())
            && steps.iter().any(|st0| js(&st0["node"]) == id)
        {
            let c = s["plays"][pi]["cells"][&aid][&key].clone();
            let page_live = t == "page"
                && arr(&s["pages"])
                    .iter()
                    .any(|pg| pg["accountId"] == aid_v && pg["status"] == "live");
            let same = |y: &Value| {
                js(&y["nodeId"]) == id
                    && y["accountId"] == aid_v
                    && y["playId"] == pid
                    && ms(&y["at"]) >= started
            };
            let mi = arr(&s["mail"]).iter().position(same);
            if let Some(mi) = mi
                && !truthy(&s["mail"][mi]["runId"])
            {
                s["mail"][mi]["runId"] = r["id"].clone();
            }
            let ml = mi.map(|i| s["mail"][i].clone());
            let aks: Vec<Value> = arr(&s["asks"])
                .iter()
                .filter(|y| same(y))
                .cloned()
                .collect();
            let done = |label: String,
                        out: String,
                        steps: &mut Vec<Value>,
                        seen: &mut Vec<String>,
                        queue: &mut VecDeque<String>| {
                seen.push(id.clone());
                steps.push(json!({ "node": id, "label": label, "at": at, "out": out, "ok": true }));
                next(&id, None, seen, queue);
            };
            if t == "email" && !aks.is_empty() {
                if aks
                    .iter()
                    .any(|y| y["status"] == "writing" || y["status"] == "waiting")
                {
                    blocked.push(id.clone());
                    continue;
                }
                let ok_n = aks.iter().filter(|y| y["status"] == "approved").count();
                let rest = aks.len() - ok_n;
                done(
                    "Email approved".into(),
                    format!(
                        "{ok_n} approved{} · they go out through your sender",
                        if rest > 0 {
                            format!(", {rest} not sent")
                        } else {
                            String::new()
                        }
                    ),
                    &mut steps,
                    &mut seen,
                    &mut queue,
                );
                moved = true;
                continue;
            }
            let ak = aks.first();
            if let Some(ak) = ak.filter(|ak| ak["status"] == "skipped") {
                let out = if ak["note"].is_null() {
                    "Skipped".into()
                } else {
                    js(&ak["note"])
                };
                done(
                    format!("{} not used", b.name),
                    out,
                    &mut steps,
                    &mut seen,
                    &mut queue,
                );
                moved = true;
                continue;
            }
            if let Some(ak) = ak.filter(|ak| ak["status"] == "approved") {
                let out = match ak["kind"].as_str() {
                    Some("brief") => "Sent to the rep".to_owned(),
                    Some("page") => format!(
                        "Live for {}{}",
                        js(&s["accounts"][ai]["name"]),
                        if truthy(&ak["link"]) {
                            format!(" · {}", js(&ak["link"]))
                        } else {
                            String::new()
                        }
                    ),
                    _ => "Ready for the rep to share".to_owned(),
                };
                done(
                    format!("{} approved", b.name),
                    out,
                    &mut steps,
                    &mut seen,
                    &mut queue,
                );
                moved = true;
                continue;
            }
            if let Some(ml) = ml.as_ref().filter(|m| m["status"] == "skipped") {
                let out = if ml["note"].is_null() {
                    "Skipped by you".into()
                } else {
                    js(&ml["note"])
                };
                done(
                    format!("{} not sent", b.name),
                    out,
                    &mut steps,
                    &mut seen,
                    &mut queue,
                );
                moved = true;
                continue;
            }
            if dry
                || c["state"] == "ok"
                || page_live
                || ml.as_ref().is_some_and(|m| m["status"] != "waiting")
            {
                done(
                    format!("{} approved", b.name),
                    "Approved".into(),
                    &mut steps,
                    &mut seen,
                    &mut queue,
                );
                moved = true;
                continue;
            }
            blocked.push(id.clone());
            continue;
        }
        let rs = do_block(s, pi, ai, &x, &key, now, dry, rules, ids);
        log(
            &mut steps,
            &mut path,
            &x,
            now,
            &rs.out,
            rs.credits,
            rs.skip.map(|k| format!("Skipped: {k}")),
        );
        if rs.wait && !dry {
            blocked.push(id.clone());
            moved = true;
            continue;
        }
        seen.push(id.clone());
        next(&id, None, &seen, &mut queue);
        moved = true;
    }
    let waits_yes = blocked.iter().any(|id| {
        arr(&g["nodes"])
            .iter()
            .find(|y| js(&y["id"]) == *id)
            .is_some_and(|y| y["kind"] == "do")
    });
    let mut q: Vec<String> = blocked;
    q.extend(queue);
    let status = if q.is_empty() {
        "done"
    } else if waits_yes {
        "yes"
    } else {
        "waiting"
    };
    r["queue"] = json!(q);
    r["seen"] = json!(seen);
    r["steps"] = Value::Array(steps);
    r["path"] = Value::Array(path);
    if r["status"] != status {
        r["status"] = json!(status);
        moved = true;
    }
    if moved {
        r["updated"] = json!(iso(now));
    }
    moved
}

fn new_run(p: &Value, a: &Value, now: f64, by: &str, ids: Ids) -> Value {
    let st0 = start_of(&p["graph"]).map_or(Value::Null, |x| x["id"].clone());
    json!({
        "id": format!("run-{}", uid(ids)), "accountId": a["id"],
        "version": if p["version"].is_null() { json!(1) } else { p["version"].clone() },
        "status": "running", "queue": [st0], "seen": [], "path": [], "steps": [],
        "started": iso(now), "updated": iso(now), "by": by
    })
}

/// `entering`: accounts (indexes) the play's triggers bring in now that don't already have a run.
pub fn entering(s: &Value, p: &Value, now: f64, rules: &Value) -> Vec<usize> {
    if !truthy(&p["graph"]) {
        return vec![];
    }
    let st0 = start_of(&p["graph"]).map_or(&Value::Null, |x| &x["start"]);
    let reentry = st0["leaveDays"].as_f64().unwrap_or(45.0) * DAY;
    let runs = arr(&p["runs"]);
    let skip = arr(&p["skip"]);
    in_play(s, p, &p["graph"], rules, now)
        .into_iter()
        .filter(|&i| {
            let a = &s["accounts"][i];
            !skip.contains(&a["id"])
                && !truthy(&a["deal"])
                && !runs.iter().any(|r| {
                    r["accountId"] == a["id"]
                        && (OPEN.contains(&st(&r["status"])) || now - ms(&r["started"]) < reentry)
                })
        })
        .collect()
}

fn schedule_due(p: &Value, sched: &str, now: f64) -> bool {
    let Some(d) = Utc.timestamp_millis_opt(now as i64).single() else {
        return false;
    };
    let today = iso(now)[..10].to_owned();
    let at = p["schedAt"].as_str().unwrap_or("");
    if at.chars().take(10).collect::<String>() == today || d.hour() < 7 {
        return false;
    }
    let wd = d.weekday().num_days_from_sunday();
    match sched {
        "First of the month" => d.day() == 1,
        "Every Monday" => wd == 1,
        "Every Tue + Thu" => wd == 2 || wd == 4,
        _ => false,
    }
}

fn rules_of(s: &Value) -> Value {
    if s["rules"].is_null() {
        default_rules()
    } else {
        s["rules"].clone()
    }
}

/// `runTick`: start runs for accounts the triggers bring in, then move every open run on. True when anything changed.
/// Schedules are read in UTC (Node read the server's local time).
pub fn run_tick(s: &mut Value, now_ms: i64, ids: Ids) -> bool {
    let now = now_ms as f64;
    let rules = rules_of(s);
    let mut changed = false;
    let n = arr(&s["plays"]).len();
    for pi in 0..n {
        {
            let p = &s["plays"][pi];
            if !truthy(&p["on"])
                || !truthy(&p["graph"])
                || !truthy(&p["version"])
                || start_of(&p["graph"]).is_none()
            {
                continue;
            }
        }
        ensure_arr(&mut s["plays"][pi], "runs");
        let skip = arr(&s["plays"][pi]["skip"]).to_vec();
        if !skip.is_empty() {
            let p = s["plays"][pi].clone();
            let in_now: Vec<Value> = in_play(s, &p, &p["graph"], &rules, now)
                .into_iter()
                .map(|i| s["accounts"][i]["id"].clone())
                .collect();
            let keep: Vec<Value> = skip
                .iter()
                .filter(|id| in_now.contains(id))
                .cloned()
                .collect();
            if keep.len() != skip.len() {
                s["plays"][pi]["skip"] = Value::Array(keep);
                changed = true;
            }
        }
        let p = s["plays"][pi].clone();
        let sched = start_of(&p["graph"])
            .map(|x| x["start"]["schedule"].clone())
            .unwrap_or(Value::Null);
        let go = if truthy(&sched) {
            schedule_due(&p, &js(&sched), now)
        } else {
            true
        };
        if go {
            // A paused account starts nothing new.
            let xs: Vec<usize> = entering(s, &p, now, &rules)
                .into_iter()
                .filter(|&i| !truthy(&s["accounts"][i]["paused"]))
                .collect();
            let by = if truthy(&sched) {
                "schedule"
            } else {
                "trigger"
            };
            for i in xs {
                let run = new_run(&p, &s["accounts"][i].clone(), now, by, ids);
                ensure_arr(&mut s["plays"][pi], "runs").insert(0, run);
                changed = true;
            }
            if truthy(&sched) {
                s["plays"][pi]["schedAt"] = json!(iso(now));
                changed = true;
            }
        }
        let runs_n = arr(&s["plays"][pi]["runs"]).len();
        for ri in 0..runs_n {
            let mut r = s["plays"][pi]["runs"][ri].clone();
            if !OPEN.contains(&st(&r["status"])) {
                continue;
            }
            let p = &s["plays"][pi];
            let g = if r["version"] == p["version"] {
                p["graph"].clone()
            } else {
                let x = &p["graphs"][js(&r["version"])];
                if x.is_null() {
                    p["graph"].clone()
                } else {
                    x.clone()
                }
            };
            if advance(s, pi, &g, &mut r, now, false, &rules, ids) {
                changed = true;
            }
            s["plays"][pi]["runs"][ri] = r;
        }
        if let Some(runs) = s["plays"][pi]["runs"].as_array_mut()
            && runs.len() > MAX_RUNS
        {
            runs.truncate(MAX_RUNS);
            changed = true;
        }
    }
    changed
}

/// `goLive`: the triggers go live; with `run_existing`, runs start for accounts already in, else they wait to re-enter.
pub fn go_live(s: &mut Value, pi: usize, run_existing: bool, now_ms: i64, ids: Ids) {
    let now = now_ms as f64;
    let rules = rules_of(s);
    {
        let p = &mut s["plays"][pi];
        p["on"] = json!(true);
        p["liveAt"] = json!(iso(now));
    }
    ensure_arr(&mut s["plays"][pi], "runs");
    let mut copy = s["plays"][pi].clone();
    copy["skip"] = json!([]);
    let xs = entering(s, &copy, now, &rules);
    if run_existing {
        for i in xs {
            let p = s["plays"][pi].clone();
            let run = new_run(&p, &s["accounts"][i].clone(), now, "publish", ids);
            ensure_arr(&mut s["plays"][pi], "runs").insert(0, run);
        }
        s["plays"][pi]["skip"] = json!([]);
    } else {
        let idsv: Vec<Value> = xs.iter().map(|&i| s["accounts"][i]["id"].clone()).collect();
        s["plays"][pi]["skip"] = Value::Array(idsv);
    }
}
