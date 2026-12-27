//! The engine's clock (lib/store/engine.ts runPending + engineTick, live paths; pipeline/b/search-engine.ts nextDue):
//! due pending jobs, the keyword plan asked for, pages started at the person's pace and moved along by their jobs.
use super::kit::{self, page_log, toast};
use super::live::{ensure_job, live_step, plan_input, server_settle};
use super::{Cx, R, arr, list, num, page_mut, set, st, truthy, unset};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub use kit::needs_upgrade;

const MAX_IN_FLIGHT: i64 = 2;
const IN_FLIGHT: &[&str] = &["researching", "writing", "changes"];

/// `store.maybe(fn)`: the change is kept only when it says something changed.
fn maybe(cx: &mut Cx, s: &mut Value, f: impl FnOnce(&mut Cx, &mut Value) -> R<bool>) -> R<()> {
    let mut next = s.clone();
    let starts = cx.starts.len();
    if f(cx, &mut next)? {
        *s = next;
    } else {
        cx.starts.truncate(starts);
    }
    Ok(())
}

/// `runPending(s)` live. "Your AI is connected" is set from `cx.ai` only when the server knows it; the server's clock
/// passes None and keeps the flag the screens set (syncConnected). The app's server run reads the browser's status
/// cache, which is always empty there, so it switched the flag off on every tick and its pages never got written.
fn run_pending(cx: &mut Cx, s: &mut Value) -> R<bool> {
    let mut changed = false;
    if let Some(on) = cx.ai
        && s["connections"]["claude"] != on
    {
        super::map_at(s, "connections").insert("claude".into(), json!(on));
        changed = true;
    }
    arr(s, "pending");
    let now = cx.now as f64;
    let due: Vec<Value> = list(&s["pending"])
        .iter()
        .filter(|j| num(&j["due"]) <= now)
        .cloned()
        .collect();
    for j in &due {
        changed = true;
        match st(&j["kind"]) {
            "readSite" => {
                static SCHEME: LazyLock<Regex> =
                    LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
                static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*$").expect("re"));
                let url = js::string(&j["data"]["url"]);
                let d = SCHEME.replace(&url, "");
                let domain = PATH.replace(&d, "").into_owned();
                set(s, "readingSite", json!(false));
                set(
                    s,
                    "siteRead",
                    json!({ "domain": domain, "status": "failed", "steps": [], "error": format!("We couldn't read {domain}.") }),
                );
                let company = kit::upper_first(domain.split('.').next().unwrap_or(""));
                set(
                    s,
                    "context",
                    json!({ "site": domain, "company": company, "offerings": [], "buyers": "", "country": crate::market::GUESS, "countryGuessed": true, "language": "English", "sellerType": "product", "voice": "", "productFacts": [] }),
                );
                if s["setup"] == "website" {
                    set(s, "setup", json!("found"));
                }
                if s["members"].is_null() {
                    set(
                        s,
                        "members",
                        json!([{ "email": "you", "role": "Owner", "state": "active" }]),
                    );
                }
            }
            "proofSource" => {
                let id = j["data"]["id"].clone();
                if let Some(src) = arr(s, "proofSources")
                    .iter_mut()
                    .find(|x| js::strict_eq(&x["id"], &id))
                {
                    set(src, "status", json!("error"));
                    set(
                        src,
                        "error",
                        json!("Reading files and links isn't connected yet."),
                    );
                }
            }
            "audit" => {
                let at = cx.stamp();
                set(
                    s,
                    "audit",
                    json!({ "state": "done", "ranAt": at, "pages": [] }),
                );
            }
            "toolRun" => {
                let id = j["data"]["id"].clone();
                let at = js::iso(now).unwrap_or_default();
                if let Some(r) = arr(s, "toolRuns")
                    .iter_mut()
                    .find(|x| js::strict_eq(&x["id"], &id))
                {
                    set(r, "state", json!("done"));
                    set(r, "doneAt", json!(at));
                }
            }
            "keywordNotes" => keyword_notes(s),
            // The demo's own stand-ins (pageCheck, checkTop, checkLive, demoProof): never asked for in live mode.
            _ => {}
        }
    }
    if !due.is_empty() {
        arr(s, "pending").retain(|j| !due.contains(j));
    }
    if s["discovery"] == "running" && truthy(&s["discoveryAt"]) {
        let step = ((now - num(&s["discoveryAt"])) / 900.).floor().min(6.);
        if !js::strict_eq(&js::jnum(step), &s["discoveryStep"]) {
            set(s, "discoveryStep", js::jnum(step));
            changed = true;
        }
        let input = plan_input(s);
        if ensure_job(cx, s, "plan", "plan", |_| input) {
            changed = true;
        }
    }
    Ok(changed)
}

/// The demo writer's replies to keyword notes (sent with "Send notes" on the plan).
fn keyword_notes(s: &mut Value) {
    static NOT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(not us|don'?t|isn'?t|never|not for)").expect("re"));
    static DROP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"redlin|we don'?t do|not us|no ").expect("re"));
    static W: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W+").expect("re"));
    let notes = list(&s["keywordNotes"]).to_vec();
    for (ni, n) in notes.iter().enumerate() {
        if n["status"] != "sent" {
            continue;
        }
        let text = js::string(&n["text"]);
        let t = text.to_lowercase();
        let c = if truthy(&n["blockId"]) {
            list(&s["candidates"])
                .iter()
                .position(|x| js::strict_eq(&x["id"], &n["blockId"]))
        } else {
            None
        };
        let (status, reply, rule) = if let Some(ci) = c.filter(|_| NOT.is_match(&t)) {
            let c = &mut arr(s, "candidates")[ci];
            set(c, "section", json!("notfor"));
            set(c, "ticked", json!(false));
            set(c, "notForReason", json!(text));
            (
                "changed",
                format!("Moved “{}” to Not a fit.", js::tpl(&c["keyword"])),
                true,
            )
        } else if t.contains('?') {
            (
                "needs",
                "Do you want me to add more comparison pages (“X vs Y”), or keep to guides?"
                    .to_owned(),
                false,
            )
        } else if DROP.is_match(&t) {
            let words: Vec<&str> = W.split(&t).filter(|w| w.chars().count() > 4).collect();
            let mut hit = vec![];
            for c in arr(s, "candidates").iter_mut() {
                let kw = js::string(&c["keyword"]);
                if c["section"] != "notfor" && words.iter().any(|w| kw.contains(w)) {
                    set(c, "section", json!("notfor"));
                    set(c, "ticked", json!(false));
                    set(c, "notForReason", json!(text));
                    hit.push(format!("“{kw}”"));
                }
            }
            let reply = if hit.is_empty() {
                "Noted. Nothing in the current list matched; future suggestions will leave it out."
                    .to_owned()
            } else {
                format!("Moved {} to Not a fit.", hit.join(", "))
            };
            ("changed", reply, true)
        } else {
            (
                "changed",
                "Updated the list as you asked.".to_owned(),
                false,
            )
        };
        let n = &mut arr(s, "keywordNotes")[ni];
        set(n, "status", json!(status));
        set(n, "reply", json!(reply));
        if rule {
            set(n, "ruleOffered", json!(true));
        }
    }
    let r = num(&s["keywordRound"]) + 1.;
    set(s, "keywordRound", js::jnum(r));
}

/// `engineTick()` live: pending jobs, old work upgraded, competitor reads finished, pages started and moved along.
fn engine_tick(cx: &mut Cx, s: &mut Value) -> R<()> {
    maybe(cx, s, run_pending)?;
    if kit::needs_upgrade(s) {
        maybe(cx, s, |cx, s| Ok(kit::upgrade_articles(cx, s)))?;
    }
    if s["setup"] != "done" || truthy(&s["paused"]) {
        return Ok(());
    }
    maybe(cx, s, |cx, s| {
        let mut changed = false;
        let now = cx.now as f64;
        let n = list(&s["competitors"]).len();
        for ci in 0..n {
            let c = &s["competitors"][ci];
            if !truthy(&c["reading"]) || truthy(&c["reading"]["failed"]) {
                continue;
            }
            let step = ((now - num(&c["reading"]["at"])) / 3500.).floor().min(4.);
            let domain = js::string(&c["domain"]);
            if domain.contains("fail") && step >= 2. {
                let r = super::spread(&c["reading"], &json!({ "failed": true }));
                set(&mut arr(s, "competitors")[ci], "reading", r);
                changed = true;
                continue;
            }
            if step >= 4. {
                unset(&mut arr(s, "competitors")[ci], "reading");
                toast(
                    cx,
                    s,
                    Some(&format!("/competitors/{domain}")),
                    &format!("{domain} added"),
                );
                changed = true;
            }
        }
        let in_flight = list(&s["pages"])
            .iter()
            .filter(|p| IN_FLIGHT.contains(&st(&p["state"])) && !truthy(&p["byJob"]))
            .count() as i64;
        let mut slots = MAX_IN_FLIGHT - in_flight;
        let today = cx.today();
        let mut ready: Vec<usize> = list(&s["pages"])
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p["state"] == "queued"
                    && (truthy(&p["go"])
                        || (truthy(&p["startOn"]) && js::string(&p["startOn"]) <= today))
            })
            .map(|(i, _)| i)
            .collect();
        ready.sort_by(|a, b| {
            let (pa, pb) = (&s["pages"][*a], &s["pages"][*b]);
            let go = i32::from(truthy(&pb["go"])) - i32::from(truthy(&pa["go"]));
            go.cmp(&0).then(
                num(&pa["order"])
                    .partial_cmp(&num(&pb["order"]))
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
        });
        for i in ready {
            if slots <= 0 {
                break;
            }
            let p = page_mut(s, i);
            let due = js::string(&p["due"]);
            set(p, "state", json!("researching"));
            set(p, "t", json!(cx.now));
            set(p, "startedOn", json!(today));
            if due > today {
                set(p, "plannedFor", json!(due));
            }
            let line = if due > today {
                format!("Started early (planned {due}): a slot was free")
            } else {
                "Research started".into()
            };
            page_log(cx, p, &line);
            slots -= 1;
            changed = true;
        }
        let n = list(&s["pages"]).len();
        for i in 0..n {
            if truthy(&s["pages"][i]["byJob"]) {
                continue;
            }
            let claude = truthy(&s["connections"]["claude"]);
            let state = st(&s["pages"][i]["state"]).to_owned();
            if state == "writing" && !claude {
                set(page_mut(s, i), "state", json!("waiting_claude"));
                changed = true;
                continue;
            }
            if IN_FLIGHT.contains(&state.as_str()) {
                if live_step(cx, s, i) {
                    changed = true;
                }
                continue;
            }
            if state == "waiting_claude" && claude {
                let p = page_mut(s, i);
                set(p, "state", json!("writing"));
                set(p, "t", json!(cx.now));
                changed = true;
            }
        }
        Ok(changed)
    })
}

/// One turn of the clock: the finished jobs (`res`, as the job poll answers) land first, then the engine moves.
pub fn tick(cx: &mut Cx, s: &mut Value, res: &[Value]) -> R<()> {
    cx.day_offset = s["dayOffset"].as_f64().unwrap_or(0.) as i64;
    server_settle(cx, s, res)?;
    engine_tick(cx, s)
}
/// Only the finished jobs, without moving the clock.
pub fn settle(cx: &mut Cx, s: &mut Value, res: &[Value]) -> R<()> {
    server_settle(cx, s, res)
}

/// `nextDue(s)`: when the engine next has something to do (ms), or None when it's idle.
pub fn next_due(s: &Value, now: i64) -> Option<i64> {
    let busy = s["setup"] == "done"
        && !truthy(&s["paused"])
        && (s["jobs"].as_object().is_some_and(|j| !j.is_empty())
            || list(&s["pages"]).iter().any(|p| {
                (IN_FLIGHT.contains(&st(&p["state"])) && !truthy(&p["byJob"]))
                    || (p["state"] == "queued" && (truthy(&p["go"]) || truthy(&p["startOn"])))
            })
            || list(&s["competitors"])
                .iter()
                .any(|c| truthy(&c["reading"]) && !truthy(&c["reading"]["failed"])));
    let mut due: Vec<f64> = list(&s["pending"])
        .iter()
        .map(|j| js::to_number(&j["due"]))
        .collect();
    if busy {
        due.push((now + 1000) as f64);
    }
    due.into_iter()
        .filter(|x| !x.is_nan())
        .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x))))
        .map(|x| x as i64)
}
