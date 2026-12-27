//! Setup steps (lib/store/actions-setup.ts): the site read, onboarding, connections, competitors, prompts, pace.
use super::kit::{redate, toast};
use super::{Args, Cx, R, arr, initial, list, map_at, obj, set, set_opt, spread, truthy, unset};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub use crate::b::search::{COMPETITOR_ASK, COMPETITOR_LIMIT};

fn initial_steps() -> Value {
    json!([
        { "key": "pages", "label": "Reading your pages", "state": "todo" },
        { "key": "brand", "label": "Brand", "state": "todo" },
        { "key": "sell", "label": "What you sell", "state": "todo" },
        { "key": "competitors", "label": "Competitors", "state": "todo" },
    ])
}
fn or(v: &Value, d: Value) -> Value {
    if v.is_null() { d } else { v.clone() }
}
/// `siteContext(domain, r)` live: missing parts stay empty and editable.
fn site_context(domain: &str, r: &Value) -> Value {
    let company = if r["company"].is_null() {
        json!(super::kit::upper_first(
            domain.split('.').next().unwrap_or("")
        ))
    } else {
        r["company"].clone()
    };
    let (country, language, guessed) = first_market(&r["market"]);
    let mut c = json!({
        "site": domain, "company": company, "pitch": or(&r["pitch"], json!("")),
        "offerings": list(&r["offerings"]).iter().map(|o| o["name"].clone()).collect::<Vec<_>>(),
        "buyers": or(&r["buyers"], json!("")), "country": country,
        "language": language, "sellerType": "product",
        "voice": or(&r["tone"], json!("")), "productFacts": list(&r["proof"]).iter().map(|p| p["text"].clone()).collect::<Vec<_>>(),
    });
    if guessed {
        c["countryGuessed"] = json!(true);
    }
    c
}
/// The country and language a new workspace starts with, and whether the country is only our guess. A
/// language nobody said is the country's main one.
fn first_market(m: &Value) -> (Value, Value, bool) {
    let guessed = !truthy(&m["country"]) || m["guessed"] == true;
    let country = if truthy(&m["country"]) {
        m["country"].clone()
    } else {
        json!(crate::market::GUESS)
    };
    let main = crate::market::main_language(&js::string(&country));
    let language = or(
        &m["language"],
        json!(main.unwrap_or_else(|| "English".into())),
    );
    (country, language, guessed)
}
fn owner() -> Value {
    json!([{ "email": "you", "role": "Owner", "state": "active" }])
}
fn comp_at(s: &Value, d: &str) -> Option<usize> {
    list(&s["competitors"])
        .iter()
        .position(|c| c["domain"] == d)
}

pub fn run(cx: &mut Cx, s: &mut Value, name: &str, a: &Args) -> Option<R> {
    Some(match name {
        "reset" => {
            *s = initial();
            Ok(Value::Null)
        }
        "startWithWebsite" => {
            let managed = if a.b(1) {
                a.v(1).clone()
            } else {
                s["onboard"]["managed"].clone()
            };
            set(s, "readingSite", json!(true));
            set(s, "context", Value::Null);
            set(s, "setup", json!(if a.b(1) { "review" } else { "agents" }));
            let mut ob = spread(&s["onboard"], &Value::Null);
            set_opt(&mut ob, "managed", (!managed.is_null()).then_some(managed));
            set(s, "onboard", ob);
            set(
                s,
                "siteRead",
                json!({ "domain": a.v(0), "steps": initial_steps(), "status": "running" }),
            );
            Ok(Value::Null)
        }
        "rereadSite" => {
            set(s, "readingSite", json!(true));
            set(
                s,
                "siteRead",
                json!({ "domain": a.v(0), "steps": initial_steps(), "status": "running" }),
            );
            Ok(Value::Null)
        }
        "siteReadOffline" => {
            unset(s, "siteRead");
            let due = cx.now + 2200;
            arr(s, "pending")
                .push(json!({ "kind": "readSite", "due": due, "data": { "url": a.v(0) } }));
            Ok(Value::Null)
        }
        "applySiteRead" => {
            let job = a.v(0).clone();
            let r = job["result"].clone();
            let step = |k: &str| {
                list(&job["steps"])
                    .iter()
                    .find(|x| x["key"] == k)
                    .map(|x| js::string(&x["state"]))
                    .unwrap_or_default()
            };
            let (sell, comp) = (step("sell"), step("competitors"));
            let running = job["status"] == "running";
            let market = if r["market"].is_null() {
                s["siteRead"]["market"].clone()
            } else {
                r["market"].clone()
            };
            let pages = r["pages"].as_array().map(|p| json!(p.len()));
            let mut sr = s["siteRead"].as_object().cloned().unwrap_or_default();
            for (k, v) in [
                ("id", job["id"].clone()),
                ("domain", job["domain"].clone()),
                ("steps", job["steps"].clone()),
                ("status", job["status"].clone()),
                ("error", job["error"].clone()),
                ("pages", pages.unwrap_or(Value::Null)),
                ("demo", r["demo"].clone()),
                ("market", market),
            ] {
                // `undefined` values leave the key out of the saved copy.
                if v.is_null() && !(k == "error" && job.get("error").is_some_and(Value::is_null)) {
                    sr.shift_remove(k);
                } else {
                    sr.insert(k.into(), v);
                }
            }
            set(s, "siteRead", Value::Object(sr));
            if !truthy(&s["context"]) && (sell == "done" || sell == "failed" || !running) {
                let ctx = site_context(&js::string(&job["domain"]), &r);
                set(s, "context", ctx);
                if s["setup"] == "website" {
                    set(s, "setup", json!("found"));
                }
            }
            if (comp == "done" || comp == "failed" || !running)
                && list(&s["competitors"]).is_empty()
            {
                let cs: Vec<Value> = list(&r["competitors"])
                    .iter()
                    .map(|c| json!({ "domain": c["domain"], "why": c["why"], "on": false }))
                    .collect();
                set(s, "competitors", Value::Array(cs));
            }
            if !running {
                set(s, "readingSite", json!(false));
            }
            if s["members"].is_null() {
                set(s, "members", owner());
            }
            Ok(Value::Null)
        }
        "setMarket" => {
            let (country, language) = (a.v(0).clone(), a.opt(1).filter(|v| !v.is_null()).cloned());
            if truthy(&s["siteRead"]) {
                let lang = language
                    .clone()
                    .unwrap_or_else(|| or(&s["siteRead"]["market"]["language"], json!("English")));
                let base = or(&s["siteRead"]["market"], json!({ "signals": [] }));
                let m = spread(
                    &base,
                    &json!({ "country": country, "language": lang, "confidence": "high", "signals": ["you chose it"] }),
                );
                let mut m = m;
                unset(&mut m, "guessed");
                set(&mut obj(s)["siteRead"], "market", m);
            }
            if truthy(&s["context"]) {
                let c = &mut obj(s)["context"];
                set(c, "country", country);
                unset(c, "countryGuessed");
                if let Some(l) = language.filter(truthy) {
                    set(c, "language", l);
                }
            }
            Ok(Value::Null)
        }
        "setCompetitorMarket" => {
            if truthy(&s["context"]) {
                // Empty when it's the company's own country, which is what they're read in anyway.
                let m = a.v(0).clone();
                let own = s["context"]["country"] == m;
                set_opt(
                    &mut obj(s)["context"],
                    "competitorMarket",
                    (!own).then_some(m),
                );
            }
            Ok(Value::Null)
        }
        "setMarkets" => {
            if truthy(&s["context"]) {
                let country = s["context"]["country"].clone();
                let all = list(a.v(0)).to_vec();
                let keep: Vec<Value> = all
                    .iter()
                    .enumerate()
                    .filter(|(i, m)| {
                        truthy(m)
                            && !js::strict_eq(m, &country)
                            && all.iter().position(|x| js::strict_eq(x, m)) == Some(*i)
                    })
                    .map(|(_, m)| m.clone())
                    .take(4)
                    .collect();
                set(&mut obj(s)["context"], "markets", Value::Array(keep));
            }
            Ok(Value::Null)
        }
        "setSiteCompetitors" => {
            let mine: Vec<Value> = list(&s["competitors"])
                .iter()
                .filter(|c| truthy(&c["mine"]))
                .cloned()
                .collect();
            let mut out: Vec<Value> = list(a.v(0))
                .iter()
                .filter(|c| {
                    !mine
                        .iter()
                        .any(|m| js::strict_eq(&m["domain"], &c["domain"]))
                })
                .map(|c| {
                    let on = list(&s["competitors"])
                        .iter()
                        .find(|x| js::strict_eq(&x["domain"], &c["domain"]))
                        .map_or(json!(false), |x| or(&x["on"], json!(false)));
                    json!({ "domain": c["domain"], "why": c["why"], "on": on })
                })
                .collect();
            out.extend(mine);
            set(s, "competitors", Value::Array(out));
            Ok(Value::Null)
        }
        "applySiteChange" => {
            let c = a.v(0).clone();
            if list(&s["siteChanges"])
                .iter()
                .any(|x| js::strict_eq(&x["id"], &c["id"]))
            {
                return Some(Ok(Value::Null));
            }
            let mut changes = vec![c.clone()];
            changes.extend(list(&s["siteChanges"]).iter().cloned());
            changes.truncate(10);
            set(s, "siteChanges", Value::Array(changes));
            if truthy(&s["siteRead"]) {
                set(&mut obj(s)["siteRead"], "lastRereadAt", c["at"].clone());
            }
            let day = js::slice(&js::string(&c["at"]), 10);
            let mut mems: Vec<Value> = list(&s["brain"]["mems"]).to_vec();
            static SCHEME: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
            for (i, f) in list(&c["facts"]).iter().enumerate() {
                let url = SCHEME.replace(&js::string(&f["url"]), "").into_owned();
                let old: Vec<usize> = mems
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m["origin"] == "website"
                            && m["status"] != "outdated"
                            && list(&m["evidence"])
                                .iter()
                                .any(|e| e["detail"] == url.as_str())
                    })
                    .map(|(k, _)| k)
                    .collect();
                if let Some(&o) = old
                    .iter()
                    .find(|&&k| truthy(&mems[k]["pinned"]) || truthy(&mems[k]["user_edited"]))
                {
                    set(
                        &mut mems[o],
                        "conflict",
                        json!(format!("Your site now says: {}", js::tpl(&f["text"]))),
                    );
                    continue;
                }
                let replaced = old.first().map(|&k| {
                    set(&mut mems[k], "status", json!("outdated"));
                    set(&mut mems[k], "valid_to", json!(day));
                    mems[k]["id"].clone()
                });
                let mut m = json!({ "id": format!("site-{}-{i}", js::tpl(&c["id"])), "type": "fact", "block": "company", "scope": "all", "text": f["text"],
                    "status": "active", "confidence": 0.8, "valid_from": day, "pinned": false, "user_edited": false, "origin": "website",
                    "evidence": [{ "source": "Your website", "count": 1, "detail": url }] });
                set_opt(&mut m, "supersedes", replaced.filter(|v| !v.is_null()));
                mems.insert(0, m);
            }
            let brain = spread(&s["brain"], &json!({ "mems": mems }));
            set(s, "brain", brain);
            Ok(Value::Null)
        }
        "dismissSiteChange" => {
            let id = a.v(0).clone();
            let keep: Vec<Value> = list(&s["siteChanges"])
                .iter()
                .filter(|c| !js::strict_eq(&c["id"], &id))
                .cloned()
                .collect();
            set(s, "siteChanges", Value::Array(keep));
            Ok(Value::Null)
        }
        "brainFromSite" => {
            let keep: Vec<Value> = list(&s["brain"]["mems"])
                .iter()
                .filter(|m| {
                    m["origin"] != "website" || truthy(&m["pinned"]) || truthy(&m["user_edited"])
                })
                .cloned()
                .collect();
            let mut mems = list(a.v(0)).to_vec();
            mems.extend(keep);
            let brain = spread(&s["brain"], &json!({ "mems": mems }));
            set(s, "brain", brain);
            Ok(Value::Null)
        }
        "setOnboard" => {
            let ob = spread(&s["onboard"], a.v(0));
            set(s, "onboard", ob);
            Ok(Value::Null)
        }
        "setOnboardAnswer" => {
            let mut answers = s["onboard"]["answers"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            answers.insert(a.s(0), a.v(1).clone());
            let ob = spread(&s["onboard"], &json!({ "answers": answers }));
            set(s, "onboard", ob);
            Ok(Value::Null)
        }
        "adoptCompany" => {
            let c = a.v(0).clone();
            if truthy(&s["context"]["site"]) || !truthy(&c["site"]) {
                return Some(Ok(Value::Null));
            }
            static SCHEME: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
            static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^www\.").expect("re"));
            static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*$").expect("re"));
            let site = js::string(&c["site"]);
            let site = SCHEME.replace(&site, "");
            let site = WWW.replace(&site, "");
            let site = PATH.replace(&site, "").into_owned();
            let company = if truthy(&c["name"]) {
                c["name"].clone()
            } else {
                json!(site)
            };
            // "Where you sell" from the company's own record when it names a country.
            let known = crate::market::country(&js::string(&c["market"]));
            let (country, language, guessed) =
                first_market(&json!({ "country": known.map(|p| p.name) }));
            set(
                s,
                "context",
                json!({ "site": site, "company": company, "pitch": c["pitch"], "offerings": [], "buyers": c["buyers"],
                "country": country, "language": language, "sellerType": "product", "voice": "", "productFacts": [] }),
            );
            if guessed {
                set(&mut obj(s)["context"], "countryGuessed", json!(true));
            }
            if c.get("pitch").is_none() {
                unset(&mut obj(s)["context"], "pitch");
            }
            if c.get("buyers").is_none() {
                unset(&mut obj(s)["context"], "buyers");
            }
            Ok(Value::Null)
        }
        "finishOnboarding" => (|| {
            let o = or(&s["onboard"], json!({}));
            let goal = or(&o["goalKind"], json!("pipeline"));
            let target = if o["target"].is_null() {
                json!(if o["goalKind"] == "meetings" {
                    40
                } else {
                    250000
                })
            } else {
                o["target"].clone()
            };
            let mut targets = s["home"]["targets"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            targets.insert(js::string(&goal), target);
            let home = spread(
                &s["home"],
                &json!({ "goal": goal, "targets": targets, "preview": "none" }),
            );
            set(s, "home", home);
            if truthy(&o["answers"]["search"]["pace"]) {
                set(s, "cadence", o["answers"]["search"]["pace"].clone());
                redate(cx, s)?;
            }
            if let (Some(rev), Some(members)) = (
                o["reviewers"].as_object(),
                s.get_mut("members").and_then(Value::as_array_mut),
            ) {
                for (agent, email) in rev {
                    if let Some(m) = members
                        .iter_mut()
                        .find(|x| js::strict_eq(&x["email"], email))
                        && m["role"] == "Member"
                    {
                        let mut acc = m["access"].as_object().cloned().unwrap_or_default();
                        acc.insert(agent.clone(), json!("approve"));
                        set(m, "access", Value::Object(acc));
                    }
                }
            }
            let ob = spread(&o, &json!({ "firstPlan": "open" }));
            set(s, "onboard", ob);
            set(s, "setup", json!("done"));
            Ok(Value::Null)
        })(),
        "editContext" => {
            if truthy(&s["context"])
                && let Some(m) = a.v(0).as_object()
            {
                let c = &mut obj(s)["context"];
                for (k, v) in m {
                    set(c, k, v.clone());
                }
                if m.contains_key("country") {
                    unset(c, "countryGuessed");
                }
            }
            Ok(Value::Null)
        }
        "goSetup" => {
            set(s, "setup", a.v(0).clone());
            Ok(Value::Null)
        }
        // Live: connecting is signing in on Connections (the tab goes there); switching off is a tick here.
        "connect" => {
            if !a.b(1) {
                map_at(s, "connections").insert(a.s(0), a.v(1).clone());
            }
            Ok(Value::Null)
        }
        "syncConnected" => {
            let what = a.s(0);
            map_at(s, "connections").insert(what, a.v(1).clone());
            Ok(Value::Null)
        }
        "setPublish" => {
            map_at(s, "connections").insert("publish".into(), a.v(0).clone());
            Ok(Value::Null)
        }
        "setPublishTarget" => {
            let t = a.v(0).clone();
            let cur = &s["connections"]["publish"];
            let mut p: Map<String, Value> = if js::strict_eq(&cur["kind"], &t["kind"]) {
                cur.as_object().cloned().unwrap_or_default()
            } else {
                Map::new()
            };
            p.insert("kind".into(), t["kind"].clone());
            p.insert("detected".into(), t.clone());
            let mut put = |k: &str, v: &Value| {
                if v.is_null() {
                    p.shift_remove(k);
                } else {
                    p.insert(k.into(), v.clone());
                }
            };
            if truthy(&t["found"]) {
                if t["kind"] == "github" {
                    put("repo", &t["repo"]);
                    put("folder", &t["folder"]);
                    put("branch", &t["branch"]);
                } else {
                    put("site", &t["siteName"]);
                    put("collection", &t["collectionName"]);
                }
            } else if t["kind"] == "github" && truthy(&t["repo"]) {
                put("repo", &t["repo"]);
                put("branch", &t["branch"]);
                put("folder", &Value::Null);
            }
            map_at(s, "connections").insert("publish".into(), Value::Object(p));
            Ok(Value::Null)
        }
        "setTool" => {
            let mut tools = a.v(2).as_object().cloned().unwrap_or_default();
            if let Some(m) = s["connections"]["tools"].as_object() {
                for (k, v) in m {
                    tools.insert(k.clone(), v.clone());
                }
            }
            tools.insert(a.s(0), a.v(1).clone());
            map_at(s, "connections").insert("tools".into(), Value::Object(tools));
            Ok(Value::Null)
        }
        "setPendingDisconnect" => {
            let mut p = s["connections"]["pending"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            if truthy(a.v(1)) {
                p.insert(a.s(0), a.v(1).clone());
            } else {
                p.shift_remove(&a.s(0));
            }
            map_at(s, "connections").insert("pending".into(), Value::Object(p));
            Ok(Value::Null)
        }
        "removeCompetitor" => {
            if let Some(i) = comp_at(s, &a.s(0)) {
                let c = arr(s, "competitors").remove(i);
                set(
                    s,
                    "removedCompetitor",
                    json!({ "c": c, "i": i, "at": cx.now }),
                );
            }
            Ok(Value::Null)
        }
        "undoRemoveCompetitor" => {
            let r = s["removedCompetitor"].clone();
            if truthy(&r) {
                let list = arr(s, "competitors");
                let i = (r["i"].as_f64().unwrap_or(0.).max(0.) as usize).min(list.len());
                list.insert(i, r["c"].clone());
                unset(s, "removedCompetitor");
            }
            Ok(Value::Null)
        }
        "markCompetitorsRead" => {
            let at = js::iso(cx.now as f64).unwrap_or_default();
            let ds = list(a.v(0)).to_vec();
            for c in arr(s, "competitors").iter_mut() {
                if ds.iter().any(|d| js::strict_eq(d, &c["domain"])) {
                    set(c, "readAt", json!(at));
                }
            }
            Ok(Value::Null)
        }
        "toggleCompetitor" => {
            if let Some(i) = comp_at(s, &a.s(0)) {
                let c = &mut arr(s, "competitors")[i];
                let on = !truthy(&c["on"]);
                set(c, "on", json!(on));
                if on {
                    set(c, "mine", json!(true));
                }
            }
            Ok(Value::Null)
        }
        "addCompetitor" => (|| {
            static SCHEME: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
            static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^www\.").expect("re"));
            static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*$").expect("re"));
            static OK: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^([a-z0-9-]+\.)+[a-z]{2,}$").expect("re"));
            let raw = a.text(0)?;
            let d = js::trim(&raw);
            let d = SCHEME.replace(d, "");
            let d = WWW.replace(&d, "");
            let d = PATH.replace(&d, "").to_lowercase();
            if !OK.is_match(&d) {
                return Ok(json!("That doesn't look like a website"));
            }
            let site = js::string(&or(&s["context"]["site"], json!("")));
            if d == WWW.replace(&site, "") {
                return Ok(json!("That's you"));
            }
            let have = comp_at(s, &d);
            if have.is_some_and(|i| truthy(&s["competitors"][i]["on"])) {
                return Ok(json!("Already on your list"));
            }
            let watched = list(&s["competitors"])
                .iter()
                .filter(|c| truthy(&c["on"]))
                .count();
            if watched >= COMPETITOR_LIMIT {
                return Ok(json!(format!(
                    "{COMPETITOR_LIMIT} of {COMPETITOR_LIMIT} tracked · remove one to add another"
                )));
            }
            if watched >= COMPETITOR_ASK && !a.v(1).is_number() {
                return Ok(json!(format!(
                    "You watch {COMPETITOR_ASK} already. Add it from Competitors: the new monthly cost shows there first"
                )));
            }
            if let Some(i) = have {
                let c = &mut arr(s, "competitors")[i];
                set(c, "on", json!(true));
                set(c, "mine", json!(true));
                return Ok(json!(""));
            }
            arr(s, "competitors")
                .push(json!({ "domain": d, "why": "You added this", "on": true, "mine": true }));
            Ok(json!(""))
        })(),
        "retryCompetitor" => {
            if let Some(i) = comp_at(s, &a.s(0)) {
                set(
                    &mut arr(s, "competitors")[i],
                    "reading",
                    json!({ "at": cx.now }),
                );
            }
            Ok(Value::Null)
        }
        "setPrompt" => {
            let id = a.v(0).clone();
            if let Some(p) = arr(s, "prompts")
                .iter_mut()
                .find(|p| js::strict_eq(&p["id"], &id))
            {
                set(p, "text", a.v(1).clone());
            }
            Ok(Value::Null)
        }
        "addPrompt" => (|| {
            let t = js::trim(&a.text(0)?).to_owned();
            let later = !list(&s["prompts"]).is_empty();
            if !t.is_empty()
                && !list(&s["prompts"])
                    .iter()
                    .any(|p| js::trim(&js::string(&p["text"])).to_lowercase() == t.to_lowercase())
            {
                let mut p = json!({ "id": cx.uid(), "text": t });
                if truthy(a.v(1)) {
                    set(&mut p, "source", a.v(1).clone());
                }
                if later {
                    set(&mut p, "waiting", json!(true));
                }
                arr(s, "prompts").push(p);
            }
            Ok(Value::Null)
        })(),
        "editPrompt" => (|| {
            let id = a.v(0).clone();
            let t = js::trim(&a.text(1)?).to_owned();
            if let Some(p) = arr(s, "prompts")
                .iter_mut()
                .find(|p| js::strict_eq(&p["id"], &id))
                && !t.is_empty()
                && p["text"] != t.as_str()
            {
                set(p, "text", json!(t));
                set(p, "waiting", json!(true));
            }
            Ok(Value::Null)
        })(),
        "trackKeyword" => (|| {
            let k = js::trim(&a.text(0)?).to_owned();
            if k.is_empty() {
                return Ok(Value::Null);
            }
            if list(&s["trackedKeywords"])
                .iter()
                .any(|t| js::string(&t["keyword"]).to_lowercase() == k.to_lowercase())
            {
                arr(s, "trackedKeywords");
                return Ok(Value::Null);
            }
            let mut t = json!({ "keyword": k });
            if truthy(a.v(1)) {
                set(&mut t, "volume", a.v(1).clone());
            }
            set(
                &mut t,
                "at",
                json!(js::iso(cx.now as f64).unwrap_or_default()),
            );
            arr(s, "trackedKeywords").push(t);
            toast(
                cx,
                s,
                Some("/tools/rank-tracker"),
                &format!("Tracking “{k}” · checked every Monday"),
            );
            Ok(Value::Null)
        })(),
        "setAiEngines" => {
            let want = list(a.v(0)).to_vec();
            let v: Vec<Value> = ["ChatGPT", "Gemini", "AI Overview", "Claude", "Perplexity"]
                .iter()
                .filter(|e| want.iter().any(|w| w == **e))
                .map(|e| json!(e))
                .collect();
            set_opt(s, "aiEngines", (!v.is_empty()).then_some(Value::Array(v)));
            Ok(Value::Null)
        }
        "untrackKeyword" => (|| {
            let k = a.text(0)?.to_lowercase();
            let keep: Vec<Value> = list(&s["trackedKeywords"])
                .iter()
                .filter(|t| js::string(&t["keyword"]).to_lowercase() != k)
                .cloned()
                .collect();
            set(s, "trackedKeywords", Value::Array(keep));
            Ok(Value::Null)
        })(),
        "removePrompt" => {
            let id = a.v(0).clone();
            arr(s, "prompts").retain(|p| !js::strict_eq(&p["id"], &id));
            Ok(Value::Null)
        }
        "setCadence" => (|| {
            set(s, "cadence", a.v(0).clone());
            redate(cx, s)?;
            Ok(Value::Null)
        })(),
        "finishSetup" => {
            set(s, "setup", json!("done"));
            Ok(Value::Null)
        }
        _ => return None,
    })
}
