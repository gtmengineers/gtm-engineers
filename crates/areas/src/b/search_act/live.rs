//! Live Search: each automatic step is a job on the server (lib/store/live-jobs.ts). The engine asks for a job once per
//! (kind, page); the server starts the jobs asked for before it saves; finished jobs land here (applyJob).
use super::kit::{
    add_stop, clear_stops, current_blocks, needs_meaning, notify, open_count, outline_check_on,
    page_kind, page_log, place_links_to, spent, toast, writer_notes,
};
use super::{
    Cx, R, arr, list, map_at, num, obj, page_at, page_mut, set, set_opt, spread, st, truthy, unset,
};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// A job the engine asked for in this run: started by the server before the state is saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    pub k: String,
    pub kind: String,
    pub r: String,
    pub input: Value,
}

pub fn job_key(kind: &str, r: &str) -> String {
    format!("{kind}:{r}")
}

/// `marketOf(s, p)`.
pub fn market_of(s: &Value, p: Option<&Value>) -> Value {
    if let Some(m) = p.map(|p| &p["market"]).filter(|m| !m.is_null()) {
        return m.clone();
    }
    let c = &s["context"];
    // Not set: left out, so the check uses the company's profile or asks (never the US by default).
    json!({ "country": c["country"].clone(), "language": c["language"].clone() })
}
fn or(v: &Value, d: Value) -> Value {
    if v.is_null() { d } else { v.clone() }
}
/// `planInput(s)`: what the keyword plan job reads.
pub fn plan_input(s: &Value) -> Value {
    let c = &s["context"];
    let lang = c["language"].clone();
    json!({
        "site": or(&c["site"], json!("")), "company": or(&c["company"], json!("")), "offerings": or(&c["offerings"], json!([])),
        "buyers": or(&c["buyers"], json!("")),
        "competitors": list(&s["competitors"]).iter().filter(|x| truthy(&x["on"])).map(|x| x["domain"].clone()).collect::<Vec<_>>(),
        "market": market_of(s, None), "rules": s["rules"].clone(),
        "pitch": or(&c["pitch"], json!("")),
        "markets": list(&c["markets"]).iter().map(|country| json!({ "country": country, "language": lang })).collect::<Vec<_>>(),
    })
}
/// `proofFor(s, keyword)`: proof items sharing a word with the keyword, else the newest few.
fn proof_for(s: &Value, keyword: &str) -> Vec<Value> {
    static W: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W+").expect("re"));
    let words: Vec<String> = W
        .split(&keyword.to_lowercase())
        .filter(|w| w.chars().count() > 3)
        .map(|w| w.strip_suffix('s').unwrap_or(w).to_owned())
        .collect();
    let all = list(&s["proof"]);
    let fits: Vec<Value> = all
        .iter()
        .filter(|x| {
            list(&x["topics"])
                .iter()
                .chain(std::iter::once(&x["fact"]))
                .any(|t| {
                    words
                        .iter()
                        .any(|w| js::string(t).to_lowercase().contains(w.as_str()))
                })
        })
        .cloned()
        .collect();
    let from = if fits.is_empty() { all.to_vec() } else { fits };
    from.into_iter().take(3).collect()
}
fn existing_pages(s: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = list(&s["audit"]["pages"])
        .iter()
        .map(|x| json!({ "url": x["url"], "keyword": x["keyword"] }))
        .collect();
    out.extend(
        list(&s["pages"])
            .iter()
            .filter(|x| truthy(&x["publish"]["liveUrl"]))
            .map(|x| json!({ "url": x["publish"]["liveUrl"], "keyword": x["keyword"] })),
    );
    out
}
fn with_links_to(pages: Vec<Value>, p: &Value) -> Vec<Value> {
    static HOST: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^https?://[^/]+").expect("re"));
    if truthy(&p["linksTo"])
        && !pages
            .iter()
            .any(|x| HOST.replace(&js::string(&x["url"]), "") == js::string(&p["linksTo"]))
    {
        let mut out = vec![json!({ "url": p["linksTo"], "keyword": p["keyword"] })];
        out.extend(pages);
        return out;
    }
    pages
}
fn link_note(p: &Value, notes: Option<String>) -> Option<String> {
    if !truthy(&p["linksTo"]) {
        return notes;
    }
    let line = format!(
        "This is a new article. The company's own page {} sells this service: link to it once where a reader would want the service (in linksOut). Don't rewrite or copy that page.",
        js::string(&p["linksTo"])
    );
    Some(match notes.filter(|n| !n.is_empty()) {
        Some(n) => format!("{n}\n\n{line}"),
        None => line,
    })
}
/// `aboutText(context)` (pipeline/search/meaning.ts): the company's own words.
fn about_text(c: &Value) -> String {
    if !truthy(c) {
        return String::new();
    }
    let names = |x: &Value| -> Vec<String> {
        list(x)
            .iter()
            .map(|o| match o {
                Value::String(s) => s.clone(),
                o => o["name"].as_str().map(str::to_owned).unwrap_or_default(),
            })
            .filter(|x| !x.is_empty())
            .collect()
    };
    let mut parts: Vec<String> = vec![];
    for v in [&c["company"], &c["pitch"]] {
        if truthy(v) {
            parts.push(js::string(v));
        }
    }
    parts.extend(names(&c["offerings"]));
    parts.extend(names(&c["productFacts"]));
    if truthy(&c["buyers"]) {
        parts.push(js::string(&c["buyers"]));
    }
    js::slice(&parts.join(". "), 4000)
}
fn on_domains(s: &Value) -> Value {
    Value::Array(
        list(&s["competitors"])
            .iter()
            .filter(|c| truthy(&c["on"]))
            .map(|c| c["domain"].clone())
            .collect(),
    )
}
fn proof_of(s: &Value, p: &Value) -> Value {
    let ids = list(&p["proofIds"]);
    Value::Array(
        list(&s["proof"])
            .iter()
            .filter(|x| ids.iter().any(|i| js::strict_eq(i, &x["id"])))
            .cloned()
            .collect(),
    )
}
fn opt_str(o: Option<String>) -> Value {
    o.map_or(Value::Null, Value::String)
}
/// Leave out keys whose value is undefined (here: Null stands in for an `undefined` the app would drop).
fn drop_nulls(v: Value, keys: &[&str]) -> Value {
    let mut v = v;
    for k in keys {
        if v[*k].is_null() {
            unset(&mut v, k);
        }
    }
    v
}

/// `ensureJob(s, kind, ref, input)`: ask for a job once per (kind, ref). True when it was asked now.
pub fn ensure_job(
    cx: &mut Cx,
    s: &mut Value,
    kind: &str,
    r: &str,
    input: impl FnOnce(&Value) -> Value,
) -> bool {
    let k = job_key(kind, r);
    if truthy(&map_at(s, "jobs").get(&k).cloned().unwrap_or(Value::Null)) {
        return false;
    }
    map_at(s, "jobs").insert(
        k.clone(),
        json!({ "id": "", "kind": kind, "ref": r, "at": cx.now }),
    );
    if kind == "outline" || kind == "draft" {
        clear_stops(s, |x| x == kind || x == "research", Some(r));
    } else {
        clear_stops(s, |x| x == kind, Some(r));
    }
    let body = input(s);
    cx.starts.push(Start {
        k,
        kind: kind.into(),
        r: r.into(),
        input: body,
    });
    true
}

pub const AUDIT_LIMIT: usize = 50;
/// `startLiveAudit(s)`: "Audit my pages" starts the content audit job.
/// `limit`: how many pages the person picked (none: 50).
pub fn start_live_audit(cx: &mut Cx, s: &mut Value, limit: Option<u64>) {
    let site = js::tpl(&or(&s["context"]["site"], json!("")));
    if site.is_empty() {
        return;
    }
    let mut a = json!({ "state": "running", "pages": or(&s["audit"]["pages"], json!([])) });
    if truthy(&s["audit"]["ranAt"]) {
        set(&mut a, "ranAt", s["audit"]["ranAt"].clone());
    }
    set(s, "audit", a);
    let targets: Vec<Value> = list(&s["candidates"])
        .iter()
        .filter(|c| c["section"] != "notfor")
        .take(150)
        .map(|c| {
            let url = [&c["url"], &c["linksTo"]]
                .into_iter()
                .find(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Null);
            json!({ "keyword": c["keyword"], "url": url, "stage": c["stage"], "volume": c["volume"], "position": c["ranks"]["you"] })
        })
        .map(|mut t| {
            // `undefined` keys drop out of the saved input; `?? null` ones stay as null.
            if t["volume"].is_null() {
                unset(&mut t, "volume");
            }
            t
        })
        .collect();
    let input = json!({
        "site": site, "market": market_of(s, None), "limit": limit.map_or(AUDIT_LIMIT, |n| n.max(1) as usize), "company": or(&s["context"]["company"], json!("")),
        "offerings": or(&s["context"]["offerings"], json!([])), "targets": targets,
    });
    ensure_job(cx, s, "audit", "audit", |_| input);
}

/// `jobFailed(s, kind, ref, error)`: every stop is said and kept in Work with its next step.
pub fn job_failed(cx: &mut Cx, s: &mut Value, kind: &str, r: &str, error: &str) {
    add_stop(cx, s, kind, r, error);
    match kind {
        "outreach" => {
            if let Some(o) = arr(s, "outreach").iter_mut().find(|x| x["domain"] == r) {
                set(o, "state", json!("draft"));
                set(o, "error", json!(error));
            }
            toast(cx, s, None, &format!("Outreach email: {error}"));
        }
        "audit" => {
            let a = &s["audit"];
            if !list(&a["pages"]).is_empty() {
                let mut n = json!({ "state": "done", "pages": a["pages"] });
                if truthy(&a["ranAt"]) {
                    set(&mut n, "ranAt", a["ranAt"].clone());
                }
                set(s, "audit", n);
            } else {
                unset(s, "audit");
            }
            static GSC: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)search console").expect("re"));
            static CONNECT: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)connect").expect("re"));
            let href = if GSC.is_match(error) && CONNECT.is_match(error) {
                "/connections#search-console"
            } else {
                "/audit"
            };
            toast(cx, s, Some(href), &format!("Content audit: {error}"));
        }
        "plan" => {
            set(s, "discovery", json!("idle"));
            set(s, "planError", json!(error));
            static MONEY: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)wallet|credit|not enough").expect("re"));
            let href = if MONEY.is_match(error) {
                "/settings/plan?add=1"
            } else {
                "/search"
            };
            toast(cx, s, Some(href), &format!("Keyword plan: {error}"));
        }
        "check_live" => {
            if let Some(i) = page_at(s, r)
                && truthy(&s["pages"][i]["publish"])
            {
                let p = page_mut(s, i);
                let mut pb = p["publish"].clone();
                unset(&mut pb, "checking");
                set(&mut pb, "checkError", json!(error));
                set(p, "publish", pb);
            }
        }
        "page_check" => {
            let keep: Vec<Value> = list(&s["pageChecks"])
                .iter()
                .filter(|c| c["id"] != r)
                .cloned()
                .collect();
            set(s, "pageChecks", Value::Array(keep));
            toast(cx, s, None, &format!("Page check: {error}"));
        }
        _ => {
            let Some(i) = page_at(s, r) else {
                return;
            };
            let p = page_mut(s, i);
            page_log(cx, p, error);
            let (id, kw) = (js::string(&p["id"]), js::string(&p["keyword"]));
            if kind == "research" && truthy(&p["imported"]) {
                unset(p, "checkingTop");
                toast(
                    cx,
                    s,
                    Some(&format!("/content/{id}")),
                    &format!("Check against the top 10: {error}"),
                );
                return;
            }
            if kind == "revise" {
                set(p, "state", json!("review"));
                for n in arr(p, "notes").iter_mut() {
                    if n["status"] == "sent" {
                        set(n, "status", json!("draft"));
                    }
                }
            } else {
                set(p, "state", json!("queued"));
                set(p, "go", json!(false));
                set(p, "startError", json!(error));
            }
            toast(
                cx,
                s,
                Some(&format!("/content/{id}")),
                &format!("“{kw}”: {error}"),
            );
        }
    }
}

/// What a page's research job is asked with.
pub(super) fn research_input(s: &Value, p: &Value) -> Value {
    json!({
        "keyword": if p["searchAs"].is_null() { p["keyword"].clone() } else { p["searchAs"].clone() },
        "market": market_of(s, Some(p)), "site": or(&s["context"]["site"], json!("")),
        "basisTop": or(&p["basisTop"], json!(10)), "company": or(&s["context"]["company"], json!("")),
        "offerings": or(&s["context"]["offerings"], json!([])),
        "about": about_text(&s["context"]), "meaningPicked": truthy(&p["meaning"]),
    })
}

/// `liveStep(s, p)`: one live step for a page that's researching, writing or working through notes.
pub fn live_step(cx: &mut Cx, s: &mut Value, i: usize) -> bool {
    // A job started from the chat is writing it: that job moves it on.
    if truthy(&s["pages"][i]["byJob"]) {
        return false;
    }
    let claude = truthy(&s["connections"]["claude"]);
    let p = s["pages"][i].clone();
    let id = js::string(&p["id"]);
    match st(&p["state"]) {
        "researching" => {
            if !truthy(&p["research"]) {
                let input = research_input(s, &p);
                return ensure_job(cx, s, "research", &id, |_| input);
            }
            if needs_meaning(&p) {
                return false;
            }
            if !truthy(&p["outline"]) {
                if !claude {
                    let q = page_mut(s, i);
                    set(q, "state", json!("waiting_claude"));
                    page_log(cx, q, "Brief ready · waiting for your Claude");
                    return true;
                }
                let kind = page_kind(st(&p["keyword"]), st(&p["action"]), p["url"].as_str());
                let kind = if p["kind"].is_null() {
                    json!(kind)
                } else {
                    p["kind"].clone()
                };
                let input = drop_nulls(
                    json!({
                        "keyword": p["keyword"], "research": p["research"], "context": s["context"], "proof": proof_of(s, &p),
                        "rules": s["rules"], "existingPages": with_links_to(existing_pages(s), &p), "kind": kind,
                        "instructions": opt_str(link_note(&p, writer_notes(&p))),
                    }),
                    &["instructions"],
                );
                return ensure_job(cx, s, "outline", &id, |_| input);
            }
            if outline_check_on(s) && !truthy(&p["briefOk"]) {
                return false;
            }
            let q = page_mut(s, i);
            set(
                q,
                "state",
                json!(if claude { "writing" } else { "waiting_claude" }),
            );
            set(q, "t", json!(cx.now));
            true
        }
        "writing" => {
            if !truthy(&p["outline"]) {
                set(page_mut(s, i), "state", json!("researching"));
                return true;
            }
            let input = drop_nulls(
                json!({
                    "keyword": p["keyword"], "outline": p["outline"], "research": p["research"], "context": s["context"], "proof": proof_of(s, &p),
                    "rules": s["rules"], "voice": s["context"]["voice"], "instructions": opt_str(link_note(&p, writer_notes(&p))),
                    "competitors": on_domains(s), "namesOk": p["competitorsOk"],
                }),
                &["research", "voice", "instructions", "namesOk"],
            );
            ensure_job(cx, s, "draft", &id, |_| input)
        }
        "changes" => {
            let notes: Vec<Value> = list(&p["notes"])
                .iter()
                .filter(|n| n["status"] == "sent")
                .cloned()
                .collect();
            if notes.is_empty() {
                set(page_mut(s, i), "state", json!("review"));
                return true;
            }
            let blocks = super::kit::current_blocks_ref(&p)
                .cloned()
                .map(Value::Array);
            let input = drop_nulls(
                json!({
                    "keyword": p["keyword"], "blocks": blocks.unwrap_or(Value::Null), "notes": notes, "proof": s["proof"], "rules": s["rules"],
                    "context": s["context"], "research": p["research"], "competitors": on_domains(s),
                    "instructions": opt_str(writer_notes(&p)), "namesOk": p["competitorsOk"],
                }),
                &["research", "instructions", "namesOk"],
            );
            ensure_job(cx, s, "revise", &id, |_| input)
        }
        _ => false,
    }
}

/// `outlineFromResearch(p)`: an outline from the headings the top pages share, for "write it yourself" pages.
fn outline_from_research(p: &Value) -> Value {
    let r = &p["research"];
    let title = super::kit::upper_first(st(&p["keyword"]));
    let sections: Vec<Value> = list(&r["headings"])
        .iter()
        .take(8)
        .map(|h| json!({ "h": h["h"], "tag": "everyone", "question": h["h"], "terms": [], "block": "paragraph" }))
        .collect();
    let range = list(&r["wordRange"]);
    let target =
        js::round((range.first().map_or(f64::NAN, num) + range.get(1).map_or(f64::NAN, num)) / 2.);
    json!({ "angle": "", "angles": [], "titles": [title], "title": title, "meta": "", "sections": sections, "linksOut": [], "linksIn": [], "schema": "Article", "target": js::jnum(target) })
}
fn serp_len(p: &Value) -> R<usize> {
    match p["research"]["serp"].as_array() {
        Some(a) => Ok(a.len()),
        None => super::crash("Cannot read properties of undefined (reading 'length')"),
    }
}

/// `applyJob(s, j)`: a finished job's result into the workspace.
pub fn apply_job(cx: &mut Cx, s: &mut Value, j: &Value) -> R<()> {
    let r = j["result"].clone();
    let (kind, rf) = (st(&j["kind"]).to_owned(), js::string(&j["ref"]));
    match kind.as_str() {
        "outreach" => {
            let Some(o) = arr(s, "outreach")
                .iter_mut()
                .find(|x| x["domain"] == rf.as_str())
            else {
                return Ok(());
            };
            let as_str = |v: &Value| {
                if v.is_null() {
                    String::new()
                } else {
                    js::string(v)
                }
            };
            set(o, "state", json!("draft"));
            set(o, "subject", json!(as_str(&r["subject"])));
            set(o, "body", json!(as_str(&r["body"])));
            set(o, "facts", or(&r["facts"], json!([])));
            unset(o, "error");
            notify(
                cx,
                s,
                &format!("Outreach email to {rf} is ready"),
                "/recommendations?tab=mentions",
            );
            return Ok(());
        }
        "plan" => {
            let rule_words: Vec<String> = list(&s["rules"])
                .iter()
                .map(|x| {
                    js::trim(
                        js::string(x)
                            .to_lowercase()
                            .split(':')
                            .next_back()
                            .unwrap_or(""),
                    )
                    .to_owned()
                })
                .filter(|w| !w.is_empty())
                .collect();
            let hid: Vec<String> = list(&s["candidates"])
                .iter()
                .filter(|c| c["notForReason"] == super::plan::NOT_RELEVANT)
                .flat_map(|c| {
                    std::iter::once(js::string(&c["keyword"]))
                        .chain(list(&c["related"]).iter().map(js::string))
                })
                .collect();
            let cands: Vec<Value> = list(&r["candidates"])
                .iter()
                .map(|c| {
                    let kw = js::string(&c["keyword"]);
                    let mut keys = vec![kw.clone()];
                    keys.extend(list(&c["related"]).iter().map(js::string));
                    if keys.iter().any(|k| hid.contains(k)) {
                        spread(c, &json!({ "section": "notfor", "was": c["section"], "ticked": false, "notForReason": super::plan::NOT_RELEVANT }))
                    } else if rule_words.iter().any(|w| kw.contains(w.as_str())) {
                        spread(c, &json!({ "section": "notfor", "ticked": false, "notForReason": "Matches one of your rules" }))
                    } else {
                        c.clone()
                    }
                })
                .collect();
            let open = cands.iter().filter(|c| c["section"] != "notfor").count();
            set(s, "candidates", Value::Array(cands));
            set(s, "topics", or(&r["topics"], json!([])));
            set(s, "kwStep", json!("map"));
            set(s, "discovery", json!("done"));
            unset(s, "planError");
            set(s, "planSources", or(&r["sources"], Value::Null));
            notify(
                cx,
                s,
                &format!("Your keyword plan is ready · {open} pages to pick from"),
                "/keywords",
            );
            return Ok(());
        }
        "check_live" => {
            let Some(i) = page_at(s, &rf) else {
                return Ok(());
            };
            let attempts = num(&s["pages"][i]["checkAttempts"]) + 1.;
            set(page_mut(s, i), "checkAttempts", js::jnum(attempts));
            if truthy(&r["ok"]) {
                let k = or(&s["pages"][i]["publish"]["kind"], json!("export"));
                super::page::publish_now(cx, s, i, "export");
                let p = page_mut(s, i);
                let pb = obj(p).entry("publish").or_insert_with(|| json!({}));
                set(pb, "kind", k);
                set(pb, "liveUrl", r["url"].clone());
                unset(pb, "checking");
            } else {
                let p = page_mut(s, i);
                let mut pb = p["publish"].clone();
                unset(&mut pb, "checking");
                set(
                    &mut pb,
                    "checkError",
                    or(
                        &r["reason"],
                        json!(
                            "We couldn't find the new page there yet. Check the link, then try again."
                        ),
                    ),
                );
                set(p, "publish", pb);
            }
            return Ok(());
        }
        "page_check" => {
            let at = cx.stamp();
            if let Some(c) = arr(s, "pageChecks")
                .iter_mut()
                .find(|x| x["id"] == rf.as_str())
            {
                let from = if r["check"].is_null() {
                    &r
                } else {
                    &r["check"]
                };
                if let Some(m) = from.as_object() {
                    for (k, v) in m {
                        set(c, k, v.clone());
                    }
                }
                set(c, "state", json!("done"));
                set(c, "ranAt", json!(at));
                if !list(&r["sources"]["steps"]).is_empty() {
                    set(c, "sources", r["sources"].clone());
                }
            }
            return Ok(());
        }
        "audit" => {
            let ran = if r["ranAt"].is_null() {
                json!(cx.stamp())
            } else {
                r["ranAt"].clone()
            };
            set(
                s,
                "audit",
                json!({ "state": "done", "ranAt": ran, "pages": or(&r["pages"], json!([])) }),
            );
            return Ok(());
        }
        _ => {}
    }
    let Some(i) = page_at(s, &rf) else {
        return Ok(());
    };
    let cost = j["costUsd"].clone();
    match kind.as_str() {
        "research" => {
            let research = if r["research"].is_null() {
                r.clone()
            } else {
                r["research"].clone()
            };
            set(page_mut(s, i), "research", research);
            if !list(&r["sources"]["steps"]).is_empty() {
                set(page_mut(s, i), "sources", r["sources"].clone());
            }
            let n = serp_len(&s["pages"][i])?;
            let kw = js::string(&s["pages"][i]["keyword"]);
            if truthy(&s["pages"][i]["imported"]) {
                let p = page_mut(s, i);
                unset(p, "checkingTop");
                page_log(
                    cx,
                    p,
                    &format!("Checked against the top {n} for “{kw}”{}", spent(&cost)),
                );
                return Ok(());
            }
            let ids: Vec<Value> = proof_for(s, &kw).iter().map(|x| x["id"].clone()).collect();
            let p = page_mut(s, i);
            set(p, "proofIds", Value::Array(ids));
            page_log(
                cx,
                p,
                &format!("Researched {n} ranking pages{}", spent(&cost)),
            );
            let self_write = truthy(&p["selfWrite"]);
            if needs_meaning(p) && !self_write {
                let m = p["research"]["meaning"].clone();
                let opts: Vec<String> = list(&m["options"])
                    .iter()
                    .map(|o| js::string(&o["label"]))
                    .collect();
                page_log(
                    cx,
                    p,
                    &format!(
                        "Brief paused · “{}” can mean {}",
                        js::string(&m["term"]),
                        opts.join(" or ")
                    ),
                );
                let id = js::string(&p["id"]);
                notify(
                    cx,
                    s,
                    &format!("Which {} do you mean in “{kw}”?", js::string(&m["term"])),
                    &format!("/content/{id}"),
                );
            }
            if self_write {
                let o = outline_from_research(&s["pages"][i]);
                let mut bl = vec![json!({ "id": cx.uid(), "kind": "h1", "text": o["title"] })];
                for x in list(&o["sections"]) {
                    bl.push(json!({ "id": cx.uid(), "kind": "h2", "text": x["h"] }));
                    bl.push(json!({ "id": cx.uid(), "kind": "p", "text": "" }));
                }
                let at = cx.stamp();
                let p = page_mut(s, i);
                set(p, "outline", o);
                set(
                    p,
                    "versions",
                    json!([{ "v": 1, "at": at, "blocks": bl, "by": "you" }]),
                );
                set(p, "flags", json!([]));
                set(p, "state", json!("review"));
                set(p, "round", json!(1));
                page_log(
                    cx,
                    p,
                    "Brief ready · an empty draft from the outline, for you to write",
                );
            }
        }
        "outline" => {
            let url = s["pages"][i]["url"].clone();
            let keep = |v: &Value| -> Value {
                Value::Array(
                    list(v)
                        .iter()
                        .filter(|l| !js::strict_eq(&l["url"], &url))
                        .cloned()
                        .collect(),
                )
            };
            let mut o = r.clone();
            let lo = keep(&o["linksOut"]);
            let li = keep(&o["linksIn"]);
            if o.is_object() {
                set(&mut o, "linksOut", lo);
                set(&mut o, "linksIn", li);
            }
            set(page_mut(s, i), "outline", o);
            let (id, kw) = (
                js::string(&s["pages"][i]["id"]),
                js::string(&s["pages"][i]["keyword"]),
            );
            if outline_check_on(s) && !truthy(&s["pages"][i]["briefOk"]) {
                page_log(cx, page_mut(s, i), "Outline ready · waiting for your OK");
                notify(
                    cx,
                    s,
                    &format!("The outline for “{kw}” is ready to approve"),
                    &format!("/content/{id}"),
                );
                return Ok(());
            }
            let claude = truthy(&s["connections"]["claude"]);
            let p = page_mut(s, i);
            set(
                p,
                "state",
                json!(if claude { "writing" } else { "waiting_claude" }),
            );
            set(p, "t", json!(cx.now));
            page_log(
                cx,
                p,
                if claude {
                    "Outline ready · writing"
                } else {
                    "Brief ready · waiting for your Claude"
                },
            );
        }
        "draft" => {
            let blocks: Vec<Value> = list(&r["blocks"]).to_vec();
            let flags: Vec<Value> = list(&r["flags"])
                .iter()
                .filter(|f| {
                    blocks
                        .iter()
                        .any(|b| js::strict_eq(&b["id"], &f["blockId"]))
                })
                .cloned()
                .collect();
            let at = cx.stamp();
            let p = page_mut(s, i);
            let nv = list(&p["versions"]).len();
            let facts = r["facts"].clone();
            let mut v = if nv > 0 {
                let bl: Vec<Value> = blocks
                    .iter()
                    .map(|b| spread(b, &json!({ "changed": true })))
                    .collect();
                json!({ "v": nv + 1, "at": at, "blocks": bl, "by": "claude" })
            } else {
                json!({ "v": 1, "at": at, "blocks": blocks, "by": "claude" })
            };
            set_opt(&mut v, "facts", (!facts.is_null()).then_some(facts));
            if nv > 0 {
                arr(p, "versions").push(v);
            } else {
                set(p, "versions", json!([v]));
            }
            set(p, "flags", Value::Array(flags));
            auto_fix(p)?;
            place_links_to(cx, p)?;
            let round = num(&p["round"]) + 1.;
            set(p, "round", js::jnum(round));
            set(p, "state", json!("review"));
            let line = format!(
                "Draft {} ready · {} must-fix, {} to consider",
                list(&p["versions"]).len(),
                open_count(p, "red"),
                open_count(p, "amber")
            );
            page_log(cx, p, &line);
            let (id, kw) = (js::string(&p["id"]), js::string(&p["keyword"]));
            notify(
                cx,
                s,
                &format!("Draft ready: “{kw}” · about 10 min to review"),
                &format!("/content/{id}"),
            );
        }
        "revise" => {
            let p = page_mut(s, i);
            // A competitor this round named without being asked waits for a yes, once per block.
            for f in list(&r["flags"]) {
                let same = |x: &Value| x["kind"] == f["kind"] && x["blockId"] == f["blockId"];
                if !list(&p["flags"]).iter().any(same) {
                    arr(p, "flags").push(f.clone());
                }
            }
            let sent = list(&p["notes"])
                .iter()
                .filter(|n| n["status"] == "sent")
                .count();
            if !list(&r["blocks"]).is_empty() {
                let nv = list(&p["versions"]).len() + 1;
                let mut v =
                    json!({ "v": nv, "at": cx.stamp(), "blocks": r["blocks"], "by": "claude" });
                set_opt(
                    &mut v,
                    "facts",
                    (!r["facts"].is_null()).then(|| r["facts"].clone()),
                );
                arr(p, "versions").push(v);
            }
            for x in list(&r["replies"]) {
                if let Some(n) = arr(p, "notes")
                    .iter_mut()
                    .find(|y| js::strict_eq(&y["id"], &x["id"]))
                {
                    set_opt(
                        n,
                        "status",
                        (!x["status"].is_null()).then(|| x["status"].clone()),
                    );
                    set_opt(
                        n,
                        "reply",
                        (!x["reply"].is_null()).then(|| x["reply"].clone()),
                    );
                    set(n, "ruleOffered", json!(truthy(&x["rule"])));
                }
            }
            for n in arr(p, "notes").iter_mut() {
                if n["status"] == "sent" {
                    set(n, "status", json!("nochange"));
                    if n["reply"].is_null() {
                        set(n, "reply", json!("No change needed."));
                    }
                }
            }
            let round = num(&p["round"]) + 1.;
            set(p, "round", js::jnum(round));
            set(p, "state", json!("review"));
            let nv = list(&p["versions"]).len();
            page_log(
                cx,
                p,
                &format!(
                    "Worked through {sent} note{} · version {nv}",
                    if sent == 1 { "" } else { "s" }
                ),
            );
            let (id, kw) = (js::string(&p["id"]), js::string(&p["keyword"]));
            notify(
                cx,
                s,
                &format!("Your notes on “{kw}” are done · version {nv}"),
                &format!("/content/{id}"),
            );
        }
        _ => {}
    }
    Ok(())
}
/// Mechanical must-fixes are applied for you (and can be undone); customer results always wait for you.
pub(super) fn auto_fix(p: &mut Value) -> R<()> {
    let flags = list(&p["flags"]).to_vec();
    // Each fix is the checked text without its own sentence. With two in one paragraph, putting in the second fix would
    // bring back what the first took out: from the second on, only its own sentence goes.
    let mut checked: std::collections::HashMap<String, String> = Default::default();
    for (fi, f) in flags.iter().enumerate() {
        if !(f["level"] == "red"
            && f["state"] == "open"
            && truthy(&f["fix"])
            && f["kind"] != "Customer result needed")
        {
            continue;
        }
        let blocks = current_blocks(p)?;
        let Some(b) = blocks
            .iter_mut()
            .find(|x| js::strict_eq(&x["id"], &f["blockId"]))
        else {
            continue;
        };
        let was = b["text"].clone();
        let fix = st(&f["fix"]).to_owned();
        let next = match checked.get(st(&f["blockId"])) {
            None => {
                checked.insert(st(&f["blockId"]).to_owned(), st(&was).to_owned());
                fix
            }
            Some(first) => {
                let mut t = st(&was).to_owned();
                for x in crate::search::write::sentences(first) {
                    if !fix.contains(&x) {
                        t = crate::search::write::without(&t, &x);
                    }
                }
                t
            }
        };
        // Nothing, or a question without its answer, would be left: the person decides.
        if next.is_empty() || (next.ends_with('?') && !st(&was).trim_end().ends_with('?')) {
            continue;
        }
        set(b, "text", json!(next));
        set(b, "changed", json!(true));
        let fl = &mut arr(p, "flags")[fi];
        set(fl, "was", was);
        set(fl, "state", json!("fixed"));
        set(fl, "auto", json!(true));
    }
    Ok(())
}

const AI_KINDS: &[&str] = &["outline", "draft", "revise"];
pub const AI_LIMIT_MS: i64 = 10 * 60_000;

/// `settleJobs(s, finished, stale, slow)`.
fn settle_jobs(
    cx: &mut Cx,
    s: &mut Value,
    finished: &[&Value],
    stale: &[String],
    slow: &[&Value],
) -> R<()> {
    map_at(s, "jobs");
    for k in stale {
        map_at(s, "jobs").shift_remove(k);
    }
    for j in finished {
        let k = job_key(st(&j["kind"]), &js::string(&j["ref"]));
        let mine = map_at(s, "jobs")
            .get(&k)
            .map(|x| x["id"].clone())
            .unwrap_or(Value::Null);
        if !js::strict_eq(&mine, &j["id"]) {
            continue;
        }
        map_at(s, "jobs").shift_remove(&k);
        let (kind, rf) = (st(&j["kind"]), js::string(&j["ref"]));
        let err = |d: &str| {
            if j["error"].is_null() {
                d.to_owned()
            } else {
                js::string(&j["error"])
            }
        };
        if j["status"] == "done" {
            apply_job(cx, s, j)?;
        } else if j["status"] == "waiting_ai" && kind == "outreach" {
            job_failed(
                cx,
                s,
                kind,
                &rf,
                &err("Waiting for your Claude or ChatGPT · reconnect it, then try again"),
            );
        } else if j["status"] == "waiting_ai" {
            if let Some(i) = page_at(s, &rf) {
                let p = page_mut(s, i);
                set(p, "state", json!("waiting_claude"));
                page_log(cx, p, &err("Waiting for your Claude"));
            }
        } else {
            job_failed(
                cx,
                s,
                kind,
                &rf,
                &err("That didn't work this time. Try again in a few minutes."),
            );
        }
    }
    for j in slow {
        let k = job_key(st(&j["kind"]), &js::string(&j["ref"]));
        let mine = map_at(s, "jobs")
            .get(&k)
            .map(|x| x["id"].clone())
            .unwrap_or(Value::Null);
        if !js::strict_eq(&mine, &j["id"]) {
            continue;
        }
        map_at(s, "jobs").shift_remove(&k);
        job_failed(
            cx,
            s,
            st(&j["kind"]),
            &js::string(&j["ref"]),
            "Your AI hasn't answered for 10 minutes. Nothing was lost",
        );
    }
    Ok(())
}
/// `serverSettle(s, res)`: which of these jobs finished, and which AI jobs have gone quiet.
pub fn server_settle(cx: &mut Cx, s: &mut Value, res: &[Value]) -> R<()> {
    let jobs: Map<String, Value> = s["jobs"].as_object().cloned().unwrap_or_default();
    let finished: Vec<&Value> = res
        .iter()
        .filter(|j| ["done", "failed", "waiting_ai"].contains(&st(&j["status"])))
        .collect();
    let slow: Vec<&Value> = res
        .iter()
        .filter(|j| {
            let at = jobs
                .get(&job_key(st(&j["kind"]), &js::string(&j["ref"])))
                .and_then(|x| x["at"].as_f64())
                .unwrap_or(cx.now as f64);
            AI_KINDS.contains(&st(&j["kind"]))
                && ["queued", "running"].contains(&st(&j["status"]))
                && cx.now as f64 - at > AI_LIMIT_MS as f64
        })
        .collect();
    let stale: Vec<String> = jobs
        .iter()
        .filter(|(_, j)| !truthy(&j["id"]) && cx.now as f64 - num(&j["at"]) > 60_000.)
        .map(|(k, _)| k.clone())
        .collect();
    if !finished.is_empty() || !slow.is_empty() || !stale.is_empty() {
        settle_jobs(cx, s, &finished, &stale, &slow)?;
    }
    Ok(())
}

/// `readCompetitorsLive(domains)`. The server asks for the read itself first (`cx.read`: the reply of
/// POST /api/search/competitors, whose job key makes it one read with the tab's own request) and the step lands the
/// answer. The app's server run sent that request to a relative address it can't reach: the step's answer said it
/// failed and nothing it changed was saved, so the tab lost "running" when the server's copy came back.
pub fn read_competitors_live(cx: &mut Cx, s: &mut Value, domains: &Value) -> Value {
    let (status, j) = cx.read.clone().unwrap_or((0, json!({})));
    if !(200..300).contains(&status) {
        let error = j["error"].as_str().map_or_else(
            || "Couldn't start that. Try again.".to_owned(),
            str::to_owned,
        );
        add_stop(cx, s, "competitors", "all", &error);
        return json!({ "ok": false, "error": error, "money": truthy(&j["out"]) || status == 402 });
    }
    clear_stops(s, |k| k == "competitors", None);
    set(
        s,
        "compRead",
        json!({ "at": cx.now, "domains": domains, "state": "running" }),
    );
    json!({ "ok": true })
}
