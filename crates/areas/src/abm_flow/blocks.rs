//! What ABM play blocks do for real (Node `abm-flow/blocks.ts`). The interpreter only writes requests into the
//! document; this does the work outside the document save (so a clash never pays twice) and writes results back:
//! - Find people: for each missing buying role, one people search (cost held first, settled at the real cost,
//!   refunded on failure); new people join the account's buying group.
//! - Emails, rep posts and briefs: written by the company's AI (emails only after their two checks ran), then they
//!   wait for a person's yes.
//! - Pages: the account's version of the customer's live page is started, then its approval and own link picked up.
//! - Approved emails go out through the customer's own Instantly or Smartlead, into the campaign picked in Settings.
use super::graph::stage_label;
use super::js::{arr, ensure, ensure_arr, iso, s, st, truthy};
use super::store::{load, mutate};
use crate::abm_linkedin::R;
use crate::write::BoxFut;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::LazyLock;

/// A push into the customer's sending tool: (added, skipped reasons with counts); None when the tool isn't connected.
pub type Pushed = Option<(usize, Vec<(String, usize)>)>;

pub trait Blocks: Send + Sync {
    /// A people search at a domain for a title, in a country when the ICP names one: (people, usd).
    fn search<'a>(
        &'a self,
        company: &'a str,
        domain: &'a str,
        title: &'a str,
        key: &'a str,
        country: Option<&'a str>,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>>;
    /// The account's ICPs' fields ("Job titles to reach", countries): two for a company in two ICPs.
    fn icps<'a>(
        &'a self,
        _company: &'a str,
        _doc: &'a Value,
        _account: &'a Value,
    ) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async { vec![] })
    }
    fn hold<'a>(
        &'a self,
        company: &'a str,
        reference: &'a str,
    ) -> BoxFut<'a, Result<String, String>>;
    fn settle<'a>(&'a self, hold: &'a str, usd: f64) -> BoxFut<'a, ()>;
    fn refund<'a>(&'a self, hold: &'a str) -> BoxFut<'a, ()>;
    fn writer_ready<'a>(&'a self, company: &'a str) -> BoxFut<'a, bool>;
    /// A post or brief, with the company's Knowledge in the prompt.
    fn write<'a>(
        &'a self,
        company: &'a str,
        prompt: &'a str,
        ctx: Value,
    ) -> BoxFut<'a, Result<String, String>>;
    /// An email: (subject, body), with the company's Knowledge in the prompt.
    fn write_email<'a>(
        &'a self,
        company: &'a str,
        prompt: &'a str,
        ctx: Value,
    ) -> BoxFut<'a, Result<(String, String), String>>;
    fn push<'a>(
        &'a self,
        company: &'a str,
        app: &'a str,
        campaign: &'a str,
        leads: Vec<Value>,
    ) -> BoxFut<'a, Result<Pushed, String>>;
    /// The company's ABM pages.
    fn pages<'a>(&'a self, company: &'a str) -> BoxFut<'a, Vec<Value>>;
    fn start_page<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
        account: &'a str,
    ) -> BoxFut<'a, Result<(), String>>;
    fn versions<'a>(&'a self, company: &'a str, page: &'a str) -> BoxFut<'a, Vec<Value>>;
    /// The account's own link to an approved page.
    fn link<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
        account: &'a str,
    ) -> BoxFut<'a, Option<String>>;
}

/// Titles to search when the ICP names none for a role.
fn fallback(role: &str) -> &'static [&'static str] {
    match role {
        "Champion" => &["Head of Operations", "Director of Operations"],
        "Economic buyer" => &["CFO", "COO", "CEO"],
        "Technical" => &["CTO", "Head of IT"],
        "User" => &["Operations Manager", "Contracts Manager"],
        "Procurement" => &["Procurement Manager", "Head of Procurement"],
        _ => &[],
    }
}
static TECH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(cto|cio|it|technology|engineering|systems|security)\b").expect("re")
});
static PROC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(procurement|purchasing|sourcing|vendor)\b").expect("re"));
static SENIOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(chief|c[a-z]o|vp|svp|evp|vice president|president|general counsel|head)\b")
        .expect("re")
});
static CHIEF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(chief|c[a-z]o)\b").expect("re"));
/// People who left the job aren't a buying group.
static GONE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(retired|former|ex-|previously|formerly)\b").expect("re"));

/// The ICP's own titles for a role (none when it names none), the app's `ownTitles`.
fn own_titles(role: &str, icp_titles: &[String]) -> Vec<String> {
    let t: Vec<String> = icp_titles
        .iter()
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    let biz: Vec<String> = t
        .iter()
        .filter(|x| !TECH.is_match(x) && !PROC.is_match(x))
        .cloned()
        .collect();
    let got: Vec<String> = match role {
        "Technical" => t.iter().filter(|x| TECH.is_match(x)).cloned().collect(),
        "Procurement" => t.iter().filter(|x| PROC.is_match(x)).cloned().collect(),
        "Economic buyer" => biz.iter().filter(|x| SENIOR.is_match(x)).cloned().collect(),
        "User" => biz
            .iter()
            .filter(|x| !SENIOR.is_match(x))
            .cloned()
            .collect(),
        // Champion: the ICP's people, hands-on first.
        _ => biz
            .iter()
            .filter(|x| !CHIEF.is_match(x))
            .chain(biz.iter().filter(|x| CHIEF.is_match(x)))
            .cloned()
            .collect(),
    };
    let got = if got.is_empty() && role == "User" {
        biz
    } else {
        got
    };
    got.into_iter().take(3).collect()
}
/// A country as the people search's two-letter code (the app's `ISO`).
fn iso_country(c: Option<&str>) -> Option<String> {
    static US: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)united states|usa|^us$|america").expect("re"));
    static GB: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)united kingdom|^uk$|britain|england").expect("re"));
    static CA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)canada").expect("re"));
    let x = c?.trim();
    if x.is_empty() {
        None
    } else if let Some(c) = gtm_core::countries::resolve(x) {
        Some(c.to_owned())
    } else if US.is_match(x) {
        Some("US".into())
    } else if GB.is_match(x) {
        Some("GB".into())
    } else if CA.is_match(x) {
        Some("CA".into())
    } else {
        None
    }
}
/// Titles to search for a role across an account's ICPs, each in its own ICP's country (the app's `searchesFor`): the
/// ICPs' own titles taken in turn (a company in two ICPs searches both), the fallback only when none names one. Up to
/// 3, or 4 for two ICPs. (title, country).
pub fn searches_for(role: &str, icps: &[Value]) -> Vec<(String, Option<String>)> {
    let empty = [json!({})];
    let icps = if icps.is_empty() { &empty[..] } else { icps };
    let all: Vec<(Vec<String>, Option<String>)> = icps
        .iter()
        .map(|i| {
            let titles: Vec<String> = arr(&i["titles"]).iter().map(s).collect();
            let country = arr(&i["countries"]).first().map(s);
            (own_titles(role, &titles), iso_country(country.as_deref()))
        })
        .collect();
    let own: Vec<&(Vec<String>, Option<String>)> = all.iter().filter(|l| !l.0.is_empty()).collect();
    let fb = (
        fallback(role)
            .iter()
            .take(3)
            .map(|x| (*x).to_owned())
            .collect::<Vec<_>>(),
        all[0].1.clone(),
    );
    let used: Vec<&(Vec<String>, Option<String>)> = if own.is_empty() { vec![&fb] } else { own };
    let mut out: Vec<(String, Option<String>)> = vec![];
    for k in 0..3 {
        for l in &used {
            if let Some(t) = l.0.get(k)
                && !out.iter().any(|o| o.0.to_lowercase() == t.to_lowercase())
            {
                out.push((t.clone(), l.1.clone()));
            }
        }
    }
    out.truncate(if used.len() > 1 { 4 } else { 3 });
    out
}
fn cut(x: &str, n: usize) -> String {
    x.chars().take(n).collect()
}
fn first_of<'a>(x: &'a Value, ks: &[&str]) -> &'a Value {
    ks.iter()
        .map(|k| &x[*k])
        .find(|v| !v.is_null())
        .unwrap_or(&Value::Null)
}
/// One search row as a person: (name, title, linkedin, email).
fn pick(x: &Value) -> Option<(String, String, Value, Value)> {
    let n = first_of(x, &["name", "full_name"]);
    let name = if n.is_null() {
        [&x["first_name"], &x["last_name"]]
            .iter()
            .filter(|v| truthy(v))
            .map(|v| s(v))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        s(n)
    };
    let name = name.trim().to_owned();
    if name.is_empty() {
        return None;
    }
    let t = first_of(x, &["title", "job_title", "headline"]);
    let email = if truthy(&x["email"]) {
        json!(s(&x["email"]).to_lowercase())
    } else {
        Value::Null
    };
    Some((
        name,
        if t.is_null() { String::new() } else { s(t) },
        first_of(x, &["linkedin_url", "linkedin", "profile_url"]).clone(),
        email,
    ))
}
fn strip_nulls(v: Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.into_iter().filter(|(_, v)| !v.is_null()).collect()),
        x => x,
    }
}
fn set_cell(d: &mut Value, play: &Value, account: &str, step: &str, cell: Value) {
    if let Some(pl) = d["plays"]
        .as_array_mut()
        .and_then(|x| x.iter_mut().find(|p| p["id"] == *play))
    {
        let cells = ensure(pl, "cells", json!({}));
        ensure(cells, account, json!({}))[step] = cell;
    }
}

/// Find people the plays asked for. Returns how many people were added.
pub async fn find_asked_people(db: &PgPool, b: &dyn Blocks, company: &str, now: f64) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    if version == 0 {
        return Ok(0);
    }
    let asked: Vec<&Value> = arr(&doc["accounts"])
        .iter()
        .filter(|a| truthy(&a["peopleAsked"]))
        .take(5)
        .collect();
    if asked.is_empty() {
        return Ok(0);
    }
    let day = cut(&iso(now), 10);
    let t = now as i64;
    let mut found: HashMap<String, (Vec<Value>, Vec<String>)> = HashMap::new();
    for a in asked {
        let aid = s(&a["id"]);
        let icps = b.icps(company, &doc, a).await;
        let (mut out, mut missing): (Vec<Value>, Vec<String>) = (vec![], vec![]);
        // A country that can't be read is asked about before anything is paid for.
        let odd = icps.iter().find_map(|i| {
            let c = arr(&i["countries"]).first().map(s)?;
            if iso_country(Some(&c)).is_some() {
                return None;
            }
            gtm_engine::live::place_iso(&c).err()
        });
        for role in arr(&a["peopleAsked"]["roles"]).iter().take(3).map(s) {
            if let Some(ask) = &odd {
                missing.push(format!("No {} found: {ask}", role.to_lowercase()));
                continue;
            }
            let tries = searches_for(&role, &icps);
            let titles: Vec<&str> = tries.iter().map(|x| x.0.as_str()).collect();
            let mut where_: Vec<&str> = vec![];
            for c in tries.iter().filter_map(|x| x.1.as_deref()) {
                if !where_.contains(&c) {
                    where_.push(c);
                }
            }
            let hold = match b
                .hold(company, &format!("play-find:{aid}:{role}:{day}"))
                .await
            {
                Ok(h) => h,
                Err(e) => {
                    missing.push(format!(
                        "No {} found: {}",
                        role.to_lowercase(),
                        cut(&e, 120)
                    ));
                    continue;
                }
            };
            let before = out.len();
            let (mut cost, mut why, mut failed) = (0.0, "", None);
            // Up to 3 titles (4 for two ICPs), each in its ICP's country; each title its own idempotency key.
            for (title, country) in &tries {
                match b
                    .search(
                        company,
                        st(&a["domain"]),
                        title,
                        &format!("abm-play-find:{aid}:{role}:{day}:{title}"),
                        country.as_deref(),
                    )
                    .await
                {
                    Ok((people, usd)) => {
                        cost += usd;
                        let people: Vec<_> = people.iter().filter_map(pick).collect();
                        let live: Vec<_> = people.iter().filter(|x| !GONE.is_match(&x.1)).collect();
                        let fresh = live.iter().find(|x| {
                            !out.iter()
                                .any(|o| s(&o["name"]).to_lowercase() == x.0.to_lowercase())
                        });
                        if let Some((name, title, linkedin, email)) = fresh {
                            out.push(strip_nulls(json!({ "id": format!("pp-{aid}-{}-{t}", out.len()), "name": cut(name, 120), "title": cut(title, 120), "role": role,
                                "source": "Search", "email": email, "linkedin": linkedin, "engagement": "none" })));
                            break;
                        }
                        if people.len() > live.len() {
                            why = "only people who have left";
                        }
                    }
                    Err(e) => {
                        failed = Some(cut(&e, 120));
                        break;
                    }
                }
            }
            match failed {
                Some(e) => {
                    b.refund(&hold).await;
                    missing.push(format!("No {} found: {e}", role.to_lowercase()));
                }
                None => {
                    b.settle(&hold, cost).await;
                    if out.len() == before {
                        missing.push(format!(
                            "No {} found: {} with {}{}",
                            role.to_lowercase(),
                            if why.is_empty() { "nobody" } else { why },
                            titles.join(", "),
                            if where_.is_empty() {
                                String::new()
                            } else {
                                format!(" in {}", where_.join(" or "))
                            }
                        ));
                    }
                }
            }
        }
        found.insert(aid, (out, missing));
    }
    let at = iso(now);
    let added = mutate(db, company, |d| {
        let mut added = 0;
        for a in d["accounts"].as_array_mut().into_iter().flatten() {
            let Some((people, missing)) = found.get(&s(&a["id"])) else {
                continue;
            };
            let have: Vec<String> = arr(&a["people"]).iter().map(|x| s(&x["name"]).to_lowercase()).collect();
            let fresh: Vec<Value> = people.iter().filter(|x| !have.contains(&s(&x["name"]).to_lowercase())).cloned().collect();
            added += fresh.len();
            // Every role gets its line: who was found, and why no one was for the rest.
            let mut lines: Vec<String> = vec![];
            if !fresh.is_empty() {
                lines.push(format!("Found {}", fresh.iter().map(|x| format!("{} ({})", s(&x["name"]), s(&x["role"]))).collect::<Vec<_>>().join(", ")));
            }
            lines.extend(missing.iter().cloned());
            let detail = if truthy(&a["peopleAsked"]["play"]) { format!("From “{}”", s(&a["peopleAsked"]["play"])) } else { String::new() };
            let aid = s(&a["id"]);
            ensure_arr(a, "people").extend(fresh);
            for (j, title) in lines.iter().enumerate() {
                ensure_arr(a, "findings").insert(0, json!({ "id": format!("pf-{}-{aid}-{j}", now as i64), "at": at, "source": "person", "title": title, "detail": detail, "why": "" }));
            }
            if let Some(m) = a.as_object_mut() {
                m.remove("peopleAsked");
            }
        }
        added
    })
    .await?
    .unwrap_or(0);
    Ok(added)
}

fn findings(a: &Value) -> Vec<String> {
    arr(&a["findings"])
        .iter()
        .take(6)
        .map(|f| s(&f["title"]))
        .collect()
}

/// Write the emails, posts and briefs plays asked for, on the AI. Waits (no error) until it's connected.
pub async fn write_asks(db: &PgPool, b: &dyn Blocks, company: &str) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    // Emails and posts go to the company's buyers: in its "Write in" language.
    let write_in = crate::b::write_in::line_for(db, company).await;
    if version == 0 {
        return Ok(0);
    }
    // An email is written only after its two checks ran (signals.rs check_asks), so nobody writes to someone who left.
    let todo: Vec<&Value> = arr(&doc["asks"])
        .iter()
        .filter(|k| {
            k["status"] == "writing"
                && k["kind"] != "page"
                && (k["kind"] != "email" || truthy(&k["checked"]))
        })
        .take(8)
        .collect();
    if todo.is_empty() || !b.writer_ready(company).await {
        return Ok(0);
    }
    let mut done: HashMap<String, String> = HashMap::new();
    let mut emails: HashMap<String, (String, String)> = HashMap::new();
    for k in todo {
        let Some(a) = arr(&doc["accounts"])
            .iter()
            .find(|a| a["id"] == k["accountId"])
        else {
            continue;
        };
        let name = s(&a["name"]);
        let angle = if truthy(&a["report"]["angle"]["text"]) {
            s(&a["report"]["angle"]["text"])
        } else {
            String::new()
        };
        let uses = if k["uses"].is_array() {
            k["uses"].clone()
        } else {
            json!([])
        };
        let id = s(&k["id"]);
        if k["kind"] == "email" && truthy(&k["to"]) {
            let to = &k["to"];
            let or = |v: &Value| if v.is_null() { String::new() } else { s(v) };
            let who = if to["title"].is_null() {
                or(&to["role"])
            } else {
                s(&to["title"])
            };
            let prompt = format!(
                "Write a short first email to {} ({who}) at {name}. Open with what changed for them (from the findings), one line on how teams like theirs handle it, then one easy question. No greeting fluff, no links, no \"I hope this finds you well\". Never invent numbers. {write_in}",
                s(&to["name"])
            );
            let ctx = json!({ "company": name, "person": to["name"], "title": or(&to["title"]), "role": or(&to["role"]), "findings": findings(a), "angle": angle, "uses": uses });
            match b.write_email(company, &prompt, ctx).await {
                Ok((subject, text)) => {
                    if !text.is_empty() && !subject.is_empty() && !gtm_ai::writer::unfilled(&text) {
                        emails.insert(id, (subject, text));
                    }
                }
                Err(e) => eprintln!("abm ask email {company} {e}"),
            }
            continue;
        }
        let owner = s(&a["owner"]);
        let stage = stage_label(st(&a["stage"]));
        let prompt = match st(&k["kind"]) {
            "brief" => format!(
                "Write a short brief for {}, who owns {name} (now in {stage}). Four lines: why now (from the findings), who to talk to (from the buying group), what to open with, and one thing not to say. Plain words, no greetings.",
                if owner == "–" {
                    "the account's rep".to_owned()
                } else {
                    owner.clone()
                }
            ),
            "post" => format!(
                "Write a LinkedIn post for {} to share from their own profile, about a problem companies like {name} have right now (from the findings). Under 90 words, first person, no hashtags, never name {name} or any person. {write_in}",
                if owner == "–" {
                    "the rep".to_owned()
                } else {
                    owner.clone()
                }
            ),
            _ => continue,
        };
        let people: Vec<String> = arr(&a["people"])
            .iter()
            .take(5)
            .map(|p| {
                format!(
                    "{}, {}{}",
                    s(&p["name"]),
                    s(&p["title"]),
                    if truthy(&p["role"]) {
                        format!(" ({})", s(&p["role"]))
                    } else {
                        String::new()
                    }
                )
            })
            .collect();
        let ctx = json!({ "company": name, "stage": stage, "findings": findings(a), "people": people, "angle": angle, "uses": uses });
        match b.write(company, &prompt, ctx).await {
            Ok(text) => {
                if !text.is_empty() && !gtm_ai::writer::unfilled(&text) {
                    done.insert(id, text);
                }
            }
            Err(e) => eprintln!("abm ask write {company} {e}"),
        }
    }
    if done.is_empty() && emails.is_empty() {
        return Ok(0);
    }
    let n = done.len() + emails.len();
    mutate(db, company, |d| {
        let len = arr(&d["asks"]).len();
        for i in 0..len {
            let k = d["asks"][i].clone();
            if k["status"] != "writing" {
                continue;
            }
            let id = s(&k["id"]);
            let cell = if let Some((subject, text)) = emails.get(&id) {
                d["asks"][i]["subject"] = json!(subject);
                d["asks"][i]["text"] = json!(text);
                json!({ "state": "wait", "v": "Waiting for you", "s": "Emails to review" })
            } else if let Some(text) = done.get(&id) {
                d["asks"][i]["text"] = json!(text);
                json!({ "state": "wait", "v": "Waiting for the rep", "s": "Your Claude wrote it" })
            } else {
                continue;
            };
            d["asks"][i]["status"] = json!("waiting");
            set_cell(
                d,
                &k["playId"],
                &s(&k["accountId"]),
                &s(&k["stepKey"]),
                cell,
            );
        }
    })
    .await?;
    Ok(n)
}

/// Pages for plays: start the account's version of the customer's live page (the AI writes it, it waits for approval
/// in Pages), then pick up the approval and the account's own link.
pub async fn page_asks(db: &PgPool, b: &dyn Blocks, company: &str) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    if version == 0 {
        return Ok(0);
    }
    let asks: Vec<&Value> = arr(&doc["asks"])
        .iter()
        .filter(|k| k["kind"] == "page" && (k["status"] == "writing" || k["status"] == "waiting"))
        .collect();
    if asks.is_empty() {
        return Ok(0);
    }
    let pages = b.pages(company).await;
    let page = pages
        .iter()
        .find(|x| x["status"] == "live")
        .or_else(|| pages.first());
    let mut out: HashMap<String, Value> = HashMap::new();
    for k in asks {
        let (id, acc) = (s(&k["id"]), s(&k["accountId"]));
        if k["status"] == "writing" {
            let Some(page) = page else {
                out.insert(id, json!({ "note": "Make a page in ABM › Pages first; then each account's version is written here" }));
                continue;
            };
            let pid = s(&page["id"]);
            if let Err(e) = b.start_page(company, &pid, &acc).await {
                eprintln!("abm play page {e}");
            }
            let pname = if truthy(&page["name"]) {
                s(&page["name"])
            } else {
                "your page".into()
            };
            out.insert(id, json!({ "status": "waiting", "pageId": pid, "note": format!("Approve it in Pages › {pname}") }));
        } else if truthy(&k["pageId"]) {
            let pid = s(&k["pageId"]);
            let vs = b.versions(company, &pid).await;
            if vs
                .iter()
                .find(|v| st(&v["accountId"]) == acc)
                .is_some_and(|v| v["status"] == "approved")
            {
                let link = b.link(company, &pid, &acc).await;
                out.insert(
                    id,
                    json!({ "status": "approved", "link": link, "note": null }),
                );
            }
        }
    }
    if out.is_empty() {
        return Ok(0);
    }
    let n = out.len();
    mutate(db, company, |d| {
        let len = arr(&d["asks"]).len();
        for i in 0..len {
            let Some(o) = out.get(&s(&d["asks"][i]["id"])) else {
                continue;
            };
            for (key, v) in o.as_object().into_iter().flatten() {
                if v.is_null() {
                    if let Some(m) = d["asks"][i].as_object_mut() {
                        m.remove(key);
                    }
                } else {
                    d["asks"][i][key] = v.clone();
                }
            }
            let k = d["asks"][i].clone();
            let cell = if k["status"] == "approved" {
                json!({ "state": "ok", "v": "Live", "s": if truthy(&k["link"]) { "Its own link" } else { "Approved" } })
            } else {
                strip_nulls(json!({ "state": "wait", "v": if k["status"] == "waiting" { "Waiting for you" } else { "Needs a page" }, "s": k["note"] }))
            };
            set_cell(d, &k["playId"], &s(&k["accountId"]), &s(&k["stepKey"]), cell);
        }
    })
    .await?;
    Ok(n)
}

/// Approved ABM emails go out through the customer's own Instantly or Smartlead, into the campaign picked in
/// Settings; subject and body travel as custom variables.
pub async fn send_emails(
    db: &PgPool,
    b: &dyn Blocks,
    io: &dyn super::signals::Io,
    company: &str,
    now: f64,
) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    if version == 0 {
        return Ok(0);
    }
    let todo: Vec<&Value> = arr(&doc["asks"])
        .iter()
        .filter(|k| {
            k["kind"] == "email"
                && k["status"] == "approved"
                && !truthy(&k["sentAt"])
                && !truthy(&k["sendError"])
                && truthy(&k["to"]["email"])
        })
        .collect();
    if todo.is_empty() {
        return Ok(0);
    }
    let camp = &doc["setup"]["emailCampaign"];
    let app = if truthy(&camp["app"]) {
        s(&camp["app"])
    } else {
        "instantly".into()
    };
    let tool = if app == "smartlead" {
        "Smartlead"
    } else {
        "Instantly"
    };
    let mut out: HashMap<String, Value> = HashMap::new();
    for k in &todo {
        let id = s(&k["id"]);
        // Not set up yet: say so and try again on every run (not a failure).
        if !truthy(camp) {
            out.insert(id, json!({ "note": "Waiting: pick the campaign for ABM emails in ABM › Settings › Connections" }));
            continue;
        }
        let to = &k["to"];
        // A reply or a deal may have come since the draft was approved: don't send into a live conversation.
        if let Some(t) =
            super::signals::talking_now(io, company, &doc, st(&k["accountId"]), st(&to["email"]))
                .await
        {
            out.insert(id, json!({ "sendError": t }));
            continue;
        }
        let a = arr(&doc["accounts"])
            .iter()
            .find(|a| a["id"] == k["accountId"]);
        let name = s(&to["name"]);
        let mut parts = name.split(' ');
        let first = parts.next().unwrap_or("").to_owned();
        let rest = parts.collect::<Vec<_>>().join(" ");
        let or = |v: &Value| if v.is_null() { String::new() } else { s(v) };
        let lead = strip_nulls(
            json!({ "email": to["email"], "first_name": first, "last_name": if rest.is_empty() { Value::Null } else { json!(rest) },
            "company_name": a.map(|a| a["name"].clone()), "website": a.map(|a| a["domain"].clone()), "job_title": to["title"],
            "custom": { "subject": or(&k["subject"]), "body": or(&k["text"]), "send_id": id } }),
        );
        let r = match b.push(company, &app, st(&camp["id"]), vec![lead]).await {
            Err(e) => json!({ "sendError": cut(&e, 140) }),
            Ok(None) => json!({ "note": format!("Waiting: connect {tool} in Outbound › Sending") }),
            Ok(Some((added, skipped))) => {
                if added > 0 {
                    json!({ "sentAt": iso(now), "note": null })
                } else {
                    let why: Vec<String> = skipped
                        .iter()
                        .filter(|(_, n)| *n > 0)
                        .map(|(w, _)| {
                            if w == "already" {
                                "already in a campaign".to_owned()
                            } else {
                                w.clone()
                            }
                        })
                        .collect();
                    json!({ "sendError": if why.is_empty() { "Not added".to_owned() } else { why.join(", ") } })
                }
            }
        };
        out.insert(id, r);
    }
    let camp_name = s(&camp["name"]);
    mutate(db, company, |d| {
        let len = arr(&d["asks"]).len();
        for i in 0..len {
            let kid = s(&d["asks"][i]["id"]);
            let Some(o) = out.get(&kid) else {
                continue;
            };
            for (key, v) in o.as_object().into_iter().flatten() {
                if v.is_null() {
                    if let Some(m) = d["asks"][i].as_object_mut() {
                        m.remove(key);
                    }
                } else {
                    d["asks"][i][key] = v.clone();
                }
            }
            if truthy(&o["sentAt"]) {
                let k = d["asks"][i].clone();
                if let Some(a) = d["accounts"].as_array_mut().and_then(|x| x.iter_mut().find(|a| a["id"] == k["accountId"])) {
                    let tail: String = kid.chars().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect();
                    let nid = format!("{}-n{}{tail}", s(&a["id"]), radix36(now as u64));
                    ensure_arr(a, "notes").insert(0, json!({ "id": nid, "at": iso(now), "by": "Agent", "kind": "agent",
                        "text": format!("Email to {} added to “{camp_name}” in {tool}", s(&k["to"]["name"])) }));
                }
            }
        }
    })
    .await?;
    Ok(todo.len())
}
fn radix36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

// ---- the real outside ------------------------------------------------------------------------------------------------
pub struct LiveBlocks {
    pub db: PgPool,
    pub providers: Option<gtm_providers::Providers>,
    pub lp: crate::abm_lp::Lp,
    pub tag: crate::abm::tag::TagIo,
}
impl LiveBlocks {
    pub fn from_env(db: PgPool) -> Self {
        Self {
            providers: crate::outbound::providers_from_env(),
            lp: crate::abm_lp::Lp::from_env(db.clone()),
            tag: crate::abm::tag::TagIo::from_env(db.clone()),
            db,
        }
    }
}
impl Blocks for LiveBlocks {
    fn icps<'a>(
        &'a self,
        company: &'a str,
        doc: &'a Value,
        account: &'a Value,
    ) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async move {
            super::icps::account_icps(&self.db, company, doc, Some(account))
                .await
                .into_iter()
                .map(|r| {
                    if r["fields"].is_object() {
                        r["fields"].clone()
                    } else {
                        json!({})
                    }
                })
                .collect()
        })
    }
    fn search<'a>(
        &'a self,
        company: &'a str,
        domain: &'a str,
        title: &'a str,
        key: &'a str,
        country: Option<&'a str>,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            let fail = || "The people search didn't work this time".to_owned();
            let p = self.providers.as_ref().ok_or_else(fail)?;
            let mut o = gtm_providers::CallOptions::new(company, key);
            o.max_cost_usd = Some(0.01);
            let mut attempts = gtm_providers::Attempts::default();
            let r = p
                .call(
                    "treg.people.search",
                    &match country {
                        Some(c) => json!({ "company_domain": domain, "title": title, "country": c, "limit": 3 }),
                        None => json!({ "company_domain": domain, "title": title, "limit": 3 }),
                    },
                    &o,
                    &mut attempts,
                    chrono::Utc::now().timestamp_millis(),
                )
                .await
                .map_err(|_| fail())?;
            if r.status >= 400 || r.treg_error {
                return Err(fail());
            }
            let people = r
                .body
                .pointer("/output/people")
                .or_else(|| r.body.get("people"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            Ok((people, r.cost_usd))
        })
    }
    fn hold<'a>(
        &'a self,
        company: &'a str,
        reference: &'a str,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            gtm_engine::ledger::reserve(
                &self.db,
                gtm_engine::ledger::Reserve {
                    company,
                    user: "abm-play",
                    agent: "abm",
                    action_key: "abm.find_people",
                    units: 1.0,
                    reference,
                    credits: None,
                    why: "",
                },
                crate::abm::credits(),
            )
            .await
            .map(|r| r.id.to_string())
            .map_err(|e| e.to_string())
        })
    }
    fn settle<'a>(&'a self, hold: &'a str, usd: f64) -> BoxFut<'a, ()> {
        Box::pin(async move {
            let _ = gtm_engine::ledger::settle(
                &self.db,
                hold,
                usd,
                None,
                None,
                None,
                crate::abm::credits(),
            )
            .await;
        })
    }
    fn refund<'a>(&'a self, hold: &'a str) -> BoxFut<'a, ()> {
        Box::pin(async move {
            let _ = gtm_engine::ledger::refund(&self.db, hold).await;
        })
    }
    fn writer_ready<'a>(&'a self, company: &'a str) -> BoxFut<'a, bool> {
        Box::pin(async move {
            !crate::outbound::writer_mock()
                || crate::outbound::settings::writer_connected(&self.db, company)
                    .await
                    .unwrap_or(false)
        })
    }
    fn write<'a>(
        &'a self,
        company: &'a str,
        prompt: &'a str,
        ctx: Value,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let kb = crate::write::knowledge::knowledge_for(&self.db, company, "outbound").await;
            let p = crate::write::knowledge::with_knowledge(prompt, &kb);
            let w = crate::outbound::write_or_extract(&p, None, &ctx)
                .await
                .map_err(|e| e.to_string())?;
            Ok(if w["text"].is_null() {
                String::new()
            } else {
                s(&w["text"]).trim().to_owned()
            })
        })
    }
    fn write_email<'a>(
        &'a self,
        company: &'a str,
        prompt: &'a str,
        ctx: Value,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async move {
            let kb = crate::write::knowledge::knowledge_for(&self.db, company, "outbound").await;
            let p = crate::write::knowledge::with_knowledge(prompt, &kb);
            let schema = json!({ "type": "object", "properties": { "subject": { "type": "string", "description": "Under 7 words, no clickbait" }, "body": { "type": "string", "description": "Under 90 words, plain text" } }, "required": ["subject", "body"] });
            let o = crate::outbound::write_or_extract(&p, Some(&schema), &ctx)
                .await
                .map_err(|e| e.to_string())?;
            let body = if o["body"].is_null() {
                &o["text"]
            } else {
                &o["body"]
            };
            let or = |v: &Value| {
                if v.is_null() {
                    String::new()
                } else {
                    s(v).trim().to_owned()
                }
            };
            Ok((or(&o["subject"]), or(body)))
        })
    }
    fn push<'a>(
        &'a self,
        company: &'a str,
        app: &'a str,
        campaign: &'a str,
        leads: Vec<Value>,
    ) -> BoxFut<'a, Result<Pushed, String>> {
        Box::pin(async move {
            let ds = crate::plays::destinations::list_destinations(&self.db, company).await;
            let Some(d) = ds.iter().find(|x| x.app == app) else {
                return Ok(None);
            };
            let id = leads
                .first()
                .map(|l| s(&l["custom"]["send_id"]))
                .unwrap_or_default();
            let who = leads.first().map(|l| s(&l["email"])).unwrap_or_default();
            let r = crate::outbound::goes::push(
                &self.db,
                d,
                campaign,
                &leads,
                &format!("abm:{id}"),
                &gtm_db::effects::Who::approval(None, format!("abm:{id}")),
                &format!("Email to {who}"),
            )
            .await
            .map_err(|e| e.to_string())?;
            let names = ["blocklist", "already", "invalid", "duplicate"];
            let skipped = r
                .skipped
                .map(|x| {
                    names
                        .iter()
                        .zip(x)
                        .map(|(n, c)| ((*n).to_owned(), c))
                        .collect()
                })
                .unwrap_or_default();
            Ok(Some((r.added, skipped)))
        })
    }
    fn pages<'a>(&'a self, company: &'a str) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async move {
            crate::abm_lp::pages::list_pages(&self.lp, company)
                .await
                .unwrap_or_default()
        })
    }
    fn start_page<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
        account: &'a str,
    ) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async move {
            crate::abm_lp::pages::start_writing(
                &self.lp,
                company,
                page,
                (false, false),
                Some(vec![account.to_owned()]),
            )
            .await
            .map(|_| ())
            .map_err(|e| e.message)
        })
    }
    fn versions<'a>(&'a self, company: &'a str, page: &'a str) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async move {
            crate::abm_lp::pages::list_versions(&self.lp, company, page)
                .await
                .unwrap_or_default()
        })
    }
    fn link<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
        account: &'a str,
    ) -> BoxFut<'a, Option<String>> {
        Box::pin(async move {
            let p = crate::abm_lp::pages::get_page(&self.lp, company, page)
                .await
                .ok()?;
            let base = crate::abm_lp::serve::base_url(&self.lp, company, &p)
                .await
                .ok()?;
            let token = crate::abm::tag::token_for(&self.tag, company, account)
                .await
                .ok()?;
            Some(format!("{base}?a={token}"))
        })
    }
}

#[cfg(test)]
mod searches_tests {
    use super::*;
    fn titles(v: Vec<(String, Option<String>)>) -> Vec<String> {
        v.into_iter()
            .map(|(t, c)| match c {
                Some(c) => format!("{t}@{c}"),
                None => t,
            })
            .collect()
    }
    #[test]
    fn icp_titles_then_fallback() {
        assert_eq!(
            titles(searches_for("Technical", &[])),
            ["CTO", "Head of IT"]
        );
        let one = [
            json!({ "titles": ["COO", "Head of Operations", "IT Director", "Procurement Lead", "Ops Manager"], "countries": ["United States"] }),
        ];
        assert_eq!(
            titles(searches_for("Champion", &one)),
            ["Head of Operations@US", "Ops Manager@US", "COO@US"]
        );
        assert_eq!(
            titles(searches_for("Economic buyer", &one)),
            ["COO@US", "Head of Operations@US"]
        );
        assert_eq!(titles(searches_for("User", &one)), ["Ops Manager@US"]);
        assert_eq!(titles(searches_for("Technical", &one)), ["IT Director@US"]);
        assert_eq!(
            titles(searches_for("Procurement", &one)),
            ["Procurement Lead@US"]
        );
        let two = [
            json!({ "titles": ["CFO", "VP Finance"], "countries": ["UK"] }),
            json!({ "titles": ["COO", "cfo"], "countries": ["DE"] }),
        ];
        assert_eq!(
            titles(searches_for("Economic buyer", &two)),
            ["CFO@GB", "COO@DE", "VP Finance@GB"]
        );
        assert!(
            GONE.is_match("Former CFO") && GONE.is_match("ex-COO") && !GONE.is_match("Executive")
        );
    }
}
