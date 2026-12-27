//! ABM plays as a graph (`lib/abm-graph.ts`): who is in a play, the conditions, the ready-made plays, a graph's
//! shape and who may change it.

use super::engine::{heat, roles_engaged};
use super::js::{DAY, arr, num, st, stringify, time, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const STAGES: [&str; 6] = [
    "target",
    "aware",
    "interested",
    "sales",
    "opportunity",
    "won",
];
pub fn stage_ix(s: &str) -> i64 {
    STAGES.iter().position(|x| *x == s).map_or(-1, |i| i as i64)
}
pub fn stage_label(s: &str) -> String {
    match s {
        "target" => "Target",
        "aware" => "Aware",
        "interested" => "Interested",
        "sales" => "Sales working",
        "opportunity" => "Opportunity",
        "won" => "Won",
        _ => "undefined",
    }
    .into()
}
pub const SIGNALS: [&str; 4] = [
    "A buying role visits pricing",
    "A job change in the buying group",
    "Hiring for the role",
    "Downloads the report",
];
pub const NOT_BUILDER_ABM: &str = "Plays are built by your GTM Engineers team · Ask for a play";

pub fn cond_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "roles" => "Buying roles engaged",
        "demo" => "A demo request or a reply",
        "pricing" => "Pricing visits by a known person",
        "noEb" => "No economic buyer yet",
        "prio" => "Priority is 1:1 or 1:few",
        "nopage" => "No page of its own yet",
        _ => return None,
    })
}
/// `condText`.
pub fn cond_text(x: &Value) -> String {
    let c = &x["cond"];
    match c.as_str() {
        Some(k @ ("roles" | "pricing")) => format!(
            "{}: at least {}",
            cond_label(k).unwrap_or("undefined"),
            x["n"].as_f64().map_or("2".into(), num)
        ),
        _ if truthy(c) => cond_label(st(c)).unwrap_or("undefined").into(),
        _ => "Pick a check".into(),
    }
}

/// The Start block's index.
pub fn start_of(g: &Value) -> Option<&Value> {
    arr(&g["nodes"]).iter().find(|x| x["kind"] == "start")
}

fn recent(a: &Value, days: f64, now: f64) -> impl Iterator<Item = &Value> {
    arr(&a["signals"])
        .iter()
        .filter(move |x| !truthy(&x["ignored"]) && now - time(&x["at"]) < days * DAY)
}
fn known(x: &Value) -> bool {
    truthy(&x["role"]) && !matches!(st(&x["role"]), "none" | "anonymous")
}
static COMPARE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bvs\b|compare|alternative").expect("re"));
static NEWS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)fund|raise|series|hiring|hires").expect("re"));
fn what(x: &Value) -> String {
    super::js::s(&x["what"])
}

/// `TRIGGERS.find(t => t.key === k)?.test(r, a)` (None: no such trigger).
pub fn trigger(k: &str, r: &Value, a: &Value, now: f64) -> Option<bool> {
    let people = arr(&a["people"]);
    Some(match k {
        "pricing" => recent(a, 14.0, now).any(|x| x["kind"] == "pricing" && known(x)),
        "ads" => recent(a, 14.0, now).any(|x| x["kind"] == "ad"),
        "people2" => {
            recent(a, 7.0, now)
                .filter(|x| known(x) && x["kind"] != "seen" && x["kind"] != "found")
                .map(|x| {
                    if x["personId"].is_null() {
                        x["who"].to_string()
                    } else {
                        x["personId"].to_string()
                    }
                })
                .collect::<HashSet<_>>()
                .len()
                >= 2
        }
        "champion" => people.iter().any(|x| truthy(&x["joined"]["usedUs"])),
        "newhire" => people.iter().any(|x| {
            truthy(&x["joined"])
                && !truthy(&x["joined"]["usedUs"])
                && now - time(&x["joined"]["at"]) < 30.0 * DAY
        }),
        "competitor" => recent(a, 14.0, now).any(|x| COMPARE.is_match(&what(x))),
        "news" => recent(a, 14.0, now)
            .any(|x| x["kind"] == "hiring" || (x["kind"] == "found" && NEWS.is_match(&what(x)))),
        "quiet" => {
            !arr(&a["signals"]).is_empty()
                && !recent(a, 21.0, now).any(|x| x["kind"] != "seen" && x["kind"] != "found")
        }
        "hot" => heat(r, a, now).hot,
        "form" => recent(a, 7.0, now).any(|x| x["kind"] == "demo"),
        "hiring" => recent(a, 30.0, now).any(|x| x["kind"] == "hiring"),
        "engaged_post" => recent(a, 14.0, now).any(|x| x["tag"] == "engaged_post"),
        "new_team" => recent(a, 30.0, now).any(|x| x["tag"] == "new_team"),
        "g2" => recent(a, 14.0, now).any(|x| x["tag"] == "g2"),
        "event" => arr(&a["signals"]).iter().any(|x| {
            let d = time(&x["eventAt"]) - now;
            !truthy(&x["ignored"])
                && x["tag"] == "event"
                && truthy(&x["eventAt"])
                && (-DAY..=30.0 * DAY).contains(&d)
        }),
        _ => return None,
    })
}

/// `meets`: does an account meet a condition (`n` defaults to 2).
pub fn meets(r: &Value, s: &Value, a: &Value, k: &str, n: Option<f64>, now: f64) -> bool {
    let n = n.unwrap_or(2.0);
    let sig: Vec<&Value> = arr(&a["signals"])
        .iter()
        .filter(|x| !truthy(&x["ignored"]) && now - time(&x["at"]) < 30.0 * DAY)
        .collect();
    match k {
        "roles" => roles_engaged(r, a, now) as f64 >= n,
        "demo" => sig.iter().any(|x| x["kind"] == "demo"),
        "pricing" => {
            sig.iter()
                .filter(|x| x["kind"] == "pricing" && truthy(&x["personId"]))
                .count() as f64
                >= n
        }
        "noEb" => !arr(&a["people"])
            .iter()
            .any(|p| p["role"] == "Economic buyer"),
        "prio" => a["priority"] == "1:1" || a["priority"] == "1:few",
        "nopage" => !arr(&s["pages"]).iter().any(|p| p["accountId"] == a["id"]),
        _ => false,
    }
}

/// `inPlay`: indexes of the accounts in the play.
pub fn in_play(s: &Value, p: &Value, g: &Value, rules: &Value, now: f64) -> Vec<usize> {
    let accounts = arr(&s["accounts"]);
    let Some(st0) = start_of(g).map(|x| &x["start"]).filter(|x| truthy(x)) else {
        return (0..accounts.len())
            .filter(|&i| accounts[i]["stage"] == p["stage"])
            .collect();
    };
    let ps = stage_ix(st(&p["stage"]));
    let before = |a: &Value| stage_ix(st(&a["stage"])) <= ps;
    let picked = arr(&st0["picked"]);
    let signal = &st0["signal"];
    let signals = arr(&st0["signals"]);
    let only = &st0["only"];
    let ok = |pr: &Value| {
        if only == "all" {
            true
        } else if only == "1:1" {
            pr == "1:1"
        } else {
            pr == "1:1" || pr == "1:few"
        }
    };
    (0..accounts.len())
        .filter(|&i| {
            let a = &accounts[i];
            let inn = (truthy(&st0["stage"]) && a["stage"] == p["stage"])
                || picked.contains(&a["id"])
                || (signal == SIGNALS[0]
                    && before(a)
                    && arr(&a["signals"]).iter().any(|x| {
                        x["kind"] == "pricing" && known(x) && now - time(&x["at"]) < 14.0 * DAY
                    }))
                || (signal == SIGNALS[1]
                    && before(a)
                    && arr(&a["people"]).iter().any(|x| truthy(&x["joined"])))
                || (before(a)
                    && signals
                        .iter()
                        .any(|k| trigger(st(k), rules, a, now).unwrap_or(false)));
            inn && ok(&a["priority"])
        })
        .collect()
}

// ---- Ready-made plays ------------------------------------------------------------------------------------------
fn start(o: Value) -> Value {
    let mut m = json!({ "stage": false, "picked": [], "only": "all", "leaveDays": 45 });
    for (k, v) in o.as_object().cloned().unwrap_or_default() {
        m[k] = v;
    }
    m
}
fn em(roles: &[&str], angle: &str) -> Value {
    json!({ "kind": "do", "tpl": "email", "who": "Your Claude", "email": { "roles": roles, "angle": angle } })
}
fn do_s(tpl: &str, o: Value) -> Value {
    let mut m = json!({ "kind": "do", "tpl": tpl });
    for (k, v) in o.as_object().cloned().unwrap_or_default() {
        m[k] = v;
    }
    m
}

/// `PLAY_TEMPLATES` (key, name, description, stage, start, steps).
pub fn play_templates() -> Vec<Value> {
    let e = json!({});
    let t = |key: &str, name: &str, d: &str, stage: &str, start: Value, steps: Vec<Value>| json!({ "key": key, "name": name, "description": d, "stage": stage, "start": start, "steps": steps });
    let engaged = {
        let angle =
            "the post they engaged with: add one useful point to it, then one easy question";
        let mut x = em(&[], angle);
        x["email"] = json!({ "roles": [], "angle": angle, "who": "signal" });
        x
    };
    vec![
        t(
            "tier1_pricing",
            "Tier 1 visits pricing",
            "Tell the owner and email the buyer with a customer result",
            "interested",
            start(json!({ "signals": ["pricing"], "only": "1:1" })),
            vec![
                do_s("tell", e.clone()),
                em(&["Economic buyer"], "a customer result like theirs"),
            ],
        ),
        t(
            "champion_moved",
            "Champion changed jobs",
            "A personal note to a past champion at their new company",
            "target",
            start(json!({ "signals": ["champion"] })),
            vec![em(
                &["Champion"],
                "a personal note: congratulations, and how we helped before",
            )],
        ),
        t(
            "buying_group",
            "Buying group forming",
            "Two or more people this week: one email per person",
            "aware",
            start(json!({ "signals": ["people2"] })),
            vec![em(
                &["Champion", "Economic buyer", "Technical"],
                "what each role cares about",
            )],
        ),
        t(
            "ads_engaged",
            "Engaged on ads",
            "A Connect on LinkedIn task for the owner",
            "aware",
            start(json!({ "signals": ["ads"] })),
            vec![do_s("linkedin", json!({ "task": "connect" }))],
        ),
        t(
            "score_crossed",
            "Engagement doubled",
            "Tell the owner, email, then a LinkedIn message if no reply",
            "interested",
            start(json!({ "signals": ["hot"] })),
            vec![
                do_s("tell", e.clone()),
                em(&["Champion"], "what they've been reading"),
                json!({ "kind": "wait", "until": "reply", "days": 3 }),
                do_s("linkedin", json!({ "task": "message" })),
            ],
        ),
        t(
            "gone_quiet",
            "Gone quiet",
            "A useful resource with no ask, then back into ads",
            "aware",
            start(json!({ "signals": ["quiet"] })),
            vec![
                em(&["Champion"], "a useful resource, no ask"),
                do_s("aud", e.clone()),
            ],
        ),
        t(
            "new_hire",
            "New hire in the buying group",
            "Connect, then a welcome note two days later",
            "aware",
            start(json!({ "signals": ["newhire"] })),
            vec![
                do_s("linkedin", json!({ "task": "connect" })),
                json!({ "kind": "wait", "until": "days", "days": 2 }),
                em(&["User", "Champion"], "a short welcome note"),
            ],
        ),
        t(
            "competitor_visit",
            "Comparison page visit",
            "They compare you: tell the owner and email how you differ",
            "interested",
            start(json!({ "signals": ["competitor"] })),
            vec![
                do_s("tell", e.clone()),
                em(&["Champion"], "how we differ, without naming anyone"),
            ],
        ),
        t(
            "news",
            "Funding or hiring news",
            "A timely note on their news, then LinkedIn",
            "target",
            start(json!({ "signals": ["news"] })),
            vec![
                em(
                    &["Economic buyer"],
                    "their news and what usually comes next",
                ),
                json!({ "kind": "wait", "until": "reply", "days": 3 }),
                do_s("linkedin", json!({ "task": "connect" })),
            ],
        ),
        t(
            "open_deal",
            "Open deal support",
            "Ads, their page and a note to the owner while the deal is worked",
            "opportunity",
            start(json!({ "stage": true })),
            vec![
                do_s("aud", e.clone()),
                do_s("case", json!({ "who": "Your Claude" })),
                do_s("tell", e.clone()),
            ],
        ),
        t(
            "one_to_one",
            "1:1 program",
            "Pick accounts by hand: they move to 1:1 with their own page and ads",
            "target",
            start(json!({})),
            vec![
                do_s("program", e.clone()),
                do_s("page", json!({ "who": "Your Claude" })),
            ],
        ),
        t(
            "closed_lost",
            "Closed-lost, back again",
            "Add closed-lost accounts by hand: what changed since, then an email",
            "target",
            start(json!({})),
            vec![
                do_s("research", e.clone()),
                em(&["Champion"], "what changed since we last spoke"),
            ],
        ),
        t(
            "engaged_post",
            "Engaged with us or a competitor",
            "Someone at an account comments on or reacts to your posts or a competitor's: an email that picks up the post",
            "aware",
            start(json!({ "signals": ["engaged_post"] })),
            vec![engaged],
        ),
        t(
            "new_team",
            "Building a new team",
            "A job post reads as a new team, names a tool you replace, or pays well: find who it reports to and email them",
            "target",
            start(json!({ "signals": ["new_team"] })),
            vec![
                do_s("people", e.clone()),
                json!({ "kind": "wait", "until": "days", "days": 1 }),
                em(
                    &["Economic buyer", "Champion"],
                    "the new team in their job post: what teams like it set up first",
                ),
            ],
        ),
        t(
            "g2_intent",
            "G2 buyer intent",
            "They research your category on G2 (your own G2 key): tell the owner, then email the buyer",
            "aware",
            start(json!({ "signals": ["g2"] })),
            vec![
                do_s("tell", e.clone()),
                em(
                    &["Economic buyer", "Champion"],
                    "what buyers in their spot compare, and the one thing that decides it",
                ),
            ],
        ),
        t(
            "before_event",
            "Before the event",
            "Accounts on an event's exhibitor or speaker list: emails that book a meeting for event week",
            "target",
            start(json!({ "signals": ["event"] })),
            vec![
                em(
                    &["Champion", "Economic buyer"],
                    "meeting at the event: a 20-minute slot during event week",
                ),
                json!({ "kind": "wait", "until": "reply", "days": 4 }),
                do_s("linkedin", json!({ "task": "connect" })),
            ],
        ),
    ]
}

/// `nid()`: 7 characters of a JS `Math.random().toString(36)` string.
pub fn nid(ids: &mut dyn FnMut() -> String) -> String {
    ids().chars().skip(2).take(7).collect()
}

/// `graphFromTemplate`: Start, then the template's steps in a line, tidied.
pub fn graph_from_template(t: &Value, ids: &mut dyn FnMut() -> String) -> Value {
    let mut start = t["start"].clone();
    start["picked"] = Value::Array(arr(&t["start"]["picked"]).to_vec());
    let mut nodes =
        vec![json!({ "id": "start", "kind": "start", "x": 40, "y": 260, "start": start })];
    let mut edges = vec![];
    let mut prev = "start".to_owned();
    for x in arr(&t["steps"]) {
        let id = nid(ids);
        let mut n = json!({ "x": 0, "y": 0, "onlyIf": [] });
        for (k, v) in x.as_object().cloned().unwrap_or_default() {
            n[k] = v;
        }
        n["id"] = json!(id);
        nodes.push(n);
        edges.push(json!({ "id": nid(ids), "from": prev, "to": id }));
        prev = id;
    }
    tidy(&json!({ "nodes": nodes, "edges": edges }))
}

/// `tidy`: columns by distance from Start, rows in order.
pub fn tidy(g: &Value) -> Value {
    let Some(st0) = start_of(g) else {
        return g.clone();
    };
    let mut depth: HashMap<String, i64> = HashMap::new();
    depth.insert(super::js::s(&st0["id"]), 0);
    let mut changed = true;
    let mut guard = 0;
    while changed && guard < 50 {
        guard += 1;
        changed = false;
        for e in arr(&g["edges"]) {
            let (from, to) = (super::js::s(&e["from"]), super::js::s(&e["to"]));
            if let Some(&df) = depth.get(&from) {
                let dt = depth.get(&to).copied().unwrap_or(-1);
                if dt < df + 1 && df < 20 {
                    depth.insert(to, df + 1);
                    changed = true;
                }
            }
        }
    }
    let mut cols: std::collections::BTreeMap<i64, Vec<String>> = Default::default();
    for x in arr(&g["nodes"]) {
        let id = super::js::s(&x["id"]);
        cols.entry(*depth.get(&id).unwrap_or(&0))
            .or_default()
            .push(id);
    }
    let mut pos: HashMap<String, (i64, i64)> = HashMap::new();
    for (d, ids) in &cols {
        let h = ids.len() as i64 * 122;
        for (i, id) in ids.iter().enumerate() {
            pos.insert(
                id.clone(),
                (40 + d * 320, (320 - h / 2 + i as i64 * 122).max(30)),
            );
        }
    }
    let mut out = g.clone();
    if let Some(ns) = out["nodes"].as_array_mut() {
        for x in ns {
            let (px, py) = pos[&super::js::s(&x["id"])];
            x["x"] = json!(px);
            x["y"] = json!(py);
        }
    }
    out
}

// ---- Who changes a play's shape ---------------------------------------------------------------------------------
fn sort_keys(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(sort_keys).collect()),
        Value::Object(m) => {
            let mut ks: Vec<&String> = m.keys().collect();
            ks.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let mut o = Map::new();
            for k in ks {
                o.insert(k.clone(), sort_keys(&m[k]));
            }
            Value::Object(o)
        }
        x => x.clone(),
    }
}
fn node_sig(n: &Value) -> String {
    let mut rest = n.clone();
    if let Some(m) = rest.as_object_mut() {
        for k in ["id", "x", "y", "start"] {
            m.shift_remove(k);
        }
    }
    stringify(&sort_keys(&rest))
}

/// `graphShape`: blocks and connections, whatever the ids or layout ("" for no graph). Sibling order uses a plain
/// string compare where Node used `localeCompare`, so the string can differ from Node's for some graphs; two graphs
/// compare equal here exactly when they compare equal in Node, barring ties.
pub fn graph_shape(g: &Value) -> String {
    let nodes = arr(&g["nodes"]);
    if nodes.is_empty() {
        return String::new();
    }
    let edges = arr(&g["edges"]);
    let id = |n: &Value| super::js::s(&n["id"]);
    let mut by: HashMap<String, usize> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        by.insert(id(n), i);
    }
    let sigs: Vec<String> = nodes.iter().map(node_sig).collect();
    let mut order: Vec<usize> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: std::collections::VecDeque<usize> = {
        let mut q: Vec<usize> = (0..nodes.len())
            .filter(|&i| nodes[i]["kind"] == "start")
            .collect();
        q.sort_by(|a, b| sigs[*a].cmp(&sigs[*b]));
        q.into()
    };
    while let Some(i) = queue.pop_front() {
        let nid = id(&nodes[i]);
        if seen.contains(&nid) {
            continue;
        }
        seen.insert(nid.clone());
        order.push(i);
        let mut next: Vec<(String, usize)> = edges
            .iter()
            .filter(|e| super::js::s(&e["from"]) == nid)
            .filter_map(|e| {
                let t = *by.get(&super::js::s(&e["to"]))?;
                (!seen.contains(&id(&nodes[t])))
                    .then(|| (e["label"].as_str().unwrap_or("").to_owned(), t))
            })
            .collect();
        next.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| sigs[a.1].cmp(&sigs[b.1])));
        queue.extend(next.into_iter().map(|x| x.1));
    }
    let mut rest: Vec<usize> = (0..nodes.len())
        .filter(|&i| !seen.contains(&id(&nodes[i])))
        .collect();
    rest.sort_by(|a, b| sigs[*a].cmp(&sigs[*b]));
    order.extend(rest);
    let mut ix: HashMap<String, usize> = HashMap::new();
    for (k, &i) in order.iter().enumerate() {
        ix.insert(id(&nodes[i]), k);
    }
    let mut es: Vec<String> = edges
        .iter()
        .filter_map(|e| {
            let f = ix.get(&super::js::s(&e["from"]))?;
            let t = ix.get(&super::js::s(&e["to"]))?;
            let l = e["label"].as_str().filter(|l| !l.is_empty());
            Some(format!(
                "{f}>{t}{}",
                l.map(|l| format!(":{l}")).unwrap_or_default()
            ))
        })
        .collect();
    es.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let n: Vec<Value> = order.iter().map(|&i| json!(sigs[i])).collect();
    stringify(&json!({ "n": n, "e": es }))
}

/// `customerPlayChange`: why a member's save may not change the plays (None = fine).
pub fn customer_play_change(before: Option<&Value>, after: &Value) -> Option<String> {
    let mut old: Vec<(String, &Value)> = vec![];
    for p in arr(before.map_or(&Value::Null, |b| &b["plays"])) {
        let k = super::js::s(&p["id"]);
        if let Some(e) = old.iter_mut().find(|x| x.0 == k) {
            e.1 = p;
        } else {
            old.push((k, p));
        }
    }
    let get = |k: &str| old.iter().find(|x| x.0 == k).map(|x| x.1);
    let next = arr(&after["plays"]);
    if old.is_empty() || !next.iter().any(|p| get(&super::js::s(&p["id"])).is_some()) {
        return None;
    }
    let mut c = 0u32;
    let mut ids = || {
        c += 1;
        format!("0.{c:07}x")
    };
    let ready: HashSet<String> = play_templates()
        .iter()
        .map(|t| graph_shape(&graph_from_template(t, &mut ids)))
        .collect();
    let no = || Some(NOT_BUILDER_ABM.to_owned());
    for p in next {
        let now: Vec<String> = [graph_shape(&p["gdraft"]), graph_shape(&p["graph"])]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let Some(o) = get(&super::js::s(&p["id"])) else {
            if now.iter().all(|s| ready.contains(s)) {
                continue;
            }
            return no();
        };
        if arr(&o["graph"]["nodes"]).is_empty() && o["gdraft"].is_null() {
            continue;
        }
        let was: HashSet<String> = [graph_shape(&o["gdraft"]), graph_shape(&o["graph"])].into();
        if now.iter().any(|s| !was.contains(s)) {
            return no();
        }
    }
    for (k, _) in &old {
        if !next.iter().any(|p| &super::js::s(&p["id"]) == k) {
            return no();
        }
    }
    None
}
