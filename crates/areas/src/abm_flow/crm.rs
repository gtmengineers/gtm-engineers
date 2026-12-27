//! HubSpot and Slack for the ABM flow, through the company's own connections (Node `abm-flow/tools.ts`,
//! `hubspot.ts`, `slack.ts`). HubSpot both ways: owners → reps, our accounts' companies and their deals (an open deal
//! moves the account to Opportunity, a won one to Won, never back), a sales activity after a hand-off counts as
//! accepted; the ABM card (four company properties) written only when it changed. Slack: hand-offs to the account
//! owner (by their HubSpot email, else the team channel), "Tell the rep" messages, the weekday rep email.
//! `Memo` keeps what one worker run already did, so a run retried after a clashing save sends nothing twice.

use super::engine::{default_rules, heat};
use super::graph::{STAGES, stage_ix, stage_label};
use super::js::{arr, iso, num, parse_date, s as js_s, st, truthy};
use crate::sent::{Ask, CRM_RULE, on_tool, once_rule};
use chrono::{Datelike, Local, TimeZone, Timelike};
use gtm_db::effects::{self, Act, Fail, Key, Who};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

pub const ROLES: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical",
    "User",
    "Procurement",
];

/// The company's connected tools (Node `execFor`): each action through Composio as that company.
pub struct Tools<'a> {
    pub db: &'a PgPool,
    pub base: &'a str,
    pub company: &'a str,
}
impl<'a> Tools<'a> {
    pub fn conn(&self, tool: &'a str) -> gtm_connections::actions::Conn<'a> {
        gtm_connections::actions::Conn {
            db: self.db,
            base: self.base,
            company: self.company,
            tool,
        }
    }
    /// A read. Anything that changes something goes through `sent::on_tool` or `post_once`.
    pub async fn ex(&self, slug: &str, tool: &'a str, args: Value) -> Result<Value, String> {
        self.conn(tool).run(slug, &args).await
    }
}

/// Replies differ per action: the first list found (results, items, owners…) or empty (Node `tools.ts` `list`).
pub fn list(x: &Value) -> Vec<Value> {
    if let Some(a) = x.as_array() {
        return a.clone();
    }
    if !x.is_object() {
        return vec![];
    }
    for k in [
        "results",
        "items",
        "owners",
        "members",
        "data",
        "response_data",
    ] {
        let v = &x[k];
        if let Some(a) = v.as_array() {
            return a.clone();
        }
        if v.is_object() {
            let r = list(v);
            if !r.is_empty() {
                return r;
            }
        }
    }
    vec![]
}

/// What one worker run already did.
#[derive(Default)]
pub struct Memo {
    pub users: HashMap<String, Option<String>>,
    /// HubSpot writes waiting for a yes (their content hashes), while one card is put together.
    pub asked: Vec<String>,
}

/// Log lines of one run, oldest first: (ok, text).
pub type Logs = Vec<(bool, String)>;

fn prop<'a>(o: &'a Value, k: &str) -> &'a Value {
    let p = &o["properties"][k];
    if p.is_null() { &o[k] } else { p }
}
fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}
fn string_or(v: &Value, d: &str) -> String {
    if v.is_null() { d.into() } else { js_s(v) }
}
fn bare_domain(v: &Value) -> String {
    let d = string_or(v, "").to_lowercase();
    d.strip_prefix("www.").map(str::to_owned).unwrap_or(d)
}

pub fn short_name(first: &Value, last: &Value, email: &Value) -> String {
    let f = string_or(first, "").trim().to_owned();
    let l = string_or(last, "").trim().to_owned();
    if !f.is_empty() {
        let initial = l
            .chars()
            .next()
            .map(|c| format!(" {}.", c.to_uppercase()))
            .unwrap_or_default();
        return format!("{f}{initial}");
    }
    let e = string_or(email, "");
    let u = e.split('@').next().unwrap_or("");
    if u.is_empty() {
        "Owner".into()
    } else {
        u.into()
    }
}
fn money(n: f64) -> String {
    if n >= 1000.0 {
        format!("${}k", num((n / 1000.0).round()))
    } else {
        format!("${}", num(n))
    }
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Moves an account forward (never back) with the reason, as the engine's own moves do.
pub fn move_forward(a: &mut Value, to: &str, why: &str, by: &str, at: &str) -> bool {
    if stage_ix(to) <= stage_ix(st(&a["stage"])) {
        return false;
    }
    super::js::ensure_arr(a, "history").push(json!({ "to": to, "at": at, "why": why, "by": by }));
    a["stage"] = json!(to);
    a["latest"] = json!(why);
    true
}

fn after_of(r: &Value) -> Option<String> {
    let a = or(
        &r["paging"]["next"]["after"],
        &r["data"]["paging"]["next"]["after"],
    );
    if a.is_null() { None } else { Some(js_s(a)) }
}

pub const H_OWNERS: &str = "HUBSPOT_RETRIEVE_OWNERS";
pub const H_SEARCH_COMPANIES: &str = "HUBSPOT_HUBSPOT_SEARCH_COMPANIES";
pub const H_LIST_COMPANIES: &str = "HUBSPOT_HUBSPOT_LIST_COMPANIES";
pub const H_LIST_DEALS: &str = "HUBSPOT_HUBSPOT_LIST_DEALS";
pub const H_CREATE_PROPS: &str = "HUBSPOT_CREATE_BATCH_OF_PROPERTIES";
pub const H_UPDATE_COMPANIES: &str = "HUBSPOT_HUBSPOT_UPDATE_COMPANIES";

/// HubSpot read: owners, our accounts' companies, their deals (and, before setup is done, their companies as finds).
pub async fn pull(
    doc: &mut Value,
    t: &Tools<'_>,
    logs: &mut Logs,
    now_iso: &str,
) -> Result<(), String> {
    let owners: Vec<Value> = list(&t.ex(H_OWNERS, "hubspot", json!({})).await?)
        .iter()
        .map(|o| {
            json!({
                "id": string_or(or(&o["id"], &o["ownerId"]), ""),
                "email": string_or(&o["email"], ""),
                "name": short_name(or(&o["firstName"], &o["first_name"]), or(&o["lastName"], &o["last_name"]), &o["email"]),
            })
        })
        .filter(|o| !st(&o["id"]).is_empty())
        .collect();
    doc["sync"]["owners"] = json!(owners);
    if !owners.is_empty() {
        let (lead, sales) = (js_s(&doc["plan"]["lead"]), js_s(&doc["plan"]["salesLead"]));
        doc["plan"]["reps"] = json!(
            owners
                .iter()
                .map(|o| st(&o["name"]).to_owned())
                .filter(|n| *n != lead && *n != sales)
                .collect::<Vec<_>>()
        );
        let team = super::js::ensure_arr(doc, "team");
        for o in &owners {
            let have = team.iter().any(|m| {
                (truthy(&m["email"]) && m["email"] == o["email"]) || m["name"] == o["name"]
            });
            if !have {
                team.push(json!({ "id": format!("hs-{}", st(&o["id"])), "name": o["name"], "title": "From HubSpot owners", "role": "Rep", "email": o["email"] }));
            }
        }
    }
    let owner_name = |id: &Option<String>| {
        id.as_ref().and_then(|id| {
            owners
                .iter()
                .find(|o| st(&o["id"]) == id)
                .map(|o| st(&o["name"]).to_owned())
        })
    };

    // Before ABM starts: the customer's HubSpot companies as suggestions in Setup › Find accounts › From HubSpot.
    if !truthy(&doc["setup"]["done"]) {
        let mut after: Option<String> = None;
        let mut added = 0;
        for _ in 0..2 {
            let mut args = json!({ "limit": 100, "properties": ["name", "domain", "numberofemployees", "industry"] });
            if let Some(a) = &after {
                args["after"] = json!(a);
            }
            let r = t.ex(H_LIST_COMPANIES, "hubspot", args).await?;
            for c in list(&r) {
                let d = bare_domain(prop(&c, "domain"));
                let finds = super::js::ensure_arr(doc, "finds");
                if d.is_empty() || finds.iter().any(|f| st(&f["domain"]) == d) {
                    continue;
                }
                let ind = string_or(prop(&c, "industry"), "")
                    .to_lowercase()
                    .replace('_', " ");
                let emp = js_s(prop(&c, "numberofemployees"))
                    .parse::<f64>()
                    .unwrap_or(0.0);
                let name = prop(&c, "name");
                finds.push(json!({ "id": format!("hs-{}", js_s(&c["id"])), "name": if name.is_null() { json!(d) } else { json!(js_s(name)) }, "domain": d, "employees": emp, "industry": capital(&ind), "fit": 0.7, "why": "In your HubSpot", "signal": "–", "tab": "hubspot" }));
                added += 1;
            }
            after = after_of(&r);
            if after.is_none() {
                break;
            }
        }
        if added > 0 {
            logs.push((
                true,
                format!(
                    "HubSpot: {added} {} added to Setup › Find accounts",
                    if added == 1 { "company" } else { "companies" }
                ),
            ));
        }
    }

    // Our accounts' companies, by domain.
    let mut domains: Vec<String> = vec![];
    for a in arr(&doc["accounts"]) {
        let d = st(&a["domain"]).to_owned();
        if !d.is_empty() && !domains.contains(&d) {
            domains.push(d);
        }
    }
    let mut by_domain: HashMap<String, Value> = HashMap::new();
    for part in domains.chunks(100) {
        let r = t
            .ex(H_SEARCH_COMPANIES, "hubspot", json!({ "filterGroups": [{ "filters": [{ "propertyName": "domain", "operator": "IN", "values": part }] }], "properties": ["domain", "name", "hubspot_owner_id", "hs_last_sales_activity_timestamp", "notes_last_contacted"], "limit": 100 }))
            .await?;
        for c in list(&r) {
            let d = bare_domain(prop(&c, "domain"));
            if !d.is_empty() {
                by_domain.insert(d, c);
            }
        }
    }
    let n_accounts = arr(&doc["accounts"]).len();
    let mut matched = 0;
    for a in doc["accounts"].as_array_mut().into_iter().flatten() {
        let Some(c) = by_domain.get(&st(&a["domain"]).to_lowercase()) else {
            continue;
        };
        matched += 1;
        let oid = prop(c, "hubspot_owner_id");
        let owner_id = if truthy(oid) { Some(js_s(oid)) } else { None };
        let mut crm = if a["crm"].is_object() {
            a["crm"].clone()
        } else {
            json!({})
        };
        crm["id"] = json!(js_s(or(&c["id"], prop(c, "hs_object_id"))));
        match &owner_id {
            Some(o) => crm["ownerId"] = json!(o),
            None => {
                if let Some(m) = crm.as_object_mut() {
                    m.remove("ownerId");
                }
            }
        }
        a["crm"] = crm;
        let on = owner_name(&owner_id);
        if let Some(on) = &on {
            a["owner"] = json!(on);
        }
        // The latest sales activity HubSpot knows about; after a hand-off it means the rep took it.
        let last = or(
            prop(c, "hs_last_sales_activity_timestamp"),
            prop(c, "notes_last_contacted"),
        );
        let tm = if truthy(last) {
            let x = js_s(last);
            let ms = x.trim().parse::<f64>().unwrap_or_else(|_| parse_date(&x));
            if ms.is_nan() { None } else { Some(iso(ms)) }
        } else {
            None
        };
        if let Some(tm) = &tm {
            let sales = super::js::ensure_arr(a, "sales");
            if !sales.iter().any(|x| st(&x["at"]) == tm) {
                let who = on.as_ref().map(|o| format!(" · {o}")).unwrap_or_default();
                sales.insert(
                    0,
                    json!({ "at": tm, "text": format!("Sales activity in HubSpot{who}") }),
                );
            }
            let h = &mut a["handoff"];
            if h.is_object()
                && !truthy(&h["accepted"])
                && !truthy(&h["notNow"])
                && tm.as_str() > st(&h["at"])
            {
                h["accepted"] = json!(tm);
            }
        }
    }

    // Their deals (every deal with its companies, 100 a page, up to 2,000): open → Opportunity, won → Won.
    let ours: Vec<String> = arr(&doc["accounts"])
        .iter()
        .filter(|a| truthy(&a["crm"]["id"]))
        .map(|a| js_s(&a["crm"]["id"]))
        .collect();
    let mut deals: HashMap<String, Value> = HashMap::new();
    let mut deals_of: HashMap<String, Vec<String>> = HashMap::new();
    let mut after: Option<String> = None;
    for _ in 0..20 {
        if ours.is_empty() {
            break;
        }
        let mut args = json!({ "limit": 100, "properties": ["dealname", "amount", "dealstage", "hs_is_closed", "hs_is_closed_won", "createdate"], "associations": ["companies"] });
        if let Some(a) = &after {
            args["after"] = json!(a);
        }
        let r = t.ex(H_LIST_DEALS, "hubspot", args).await?;
        for d in list(&r) {
            let id = string_or(or(&d["id"], prop(&d, "hs_object_id")), "");
            if id.is_empty() {
                continue;
            }
            let assoc = &d["associations"]["companies"];
            let cos = if assoc["results"].is_null() {
                arr(assoc)
            } else {
                arr(&assoc["results"])
            };
            for c in cos {
                let cid = string_or(or(&c["id"], &c["toObjectId"]), "");
                if !ours.contains(&cid) {
                    continue;
                }
                deals.insert(id.clone(), d.clone());
                deals_of.entry(cid).or_default().push(id.clone());
            }
        }
        after = after_of(&r);
        if after.is_none() {
            break;
        }
    }
    let yes = |v: &Value| v == &json!(true) || v == &json!("true");
    let mut moved = 0;
    for a in doc["accounts"].as_array_mut().into_iter().flatten() {
        if !truthy(&a["crm"]["id"]) {
            continue;
        }
        let ds: Vec<&Value> = deals_of
            .get(&js_s(&a["crm"]["id"]))
            .into_iter()
            .flatten()
            .filter_map(|id| deals.get(id))
            .collect();
        let won = ds
            .iter()
            .find(|d| yes(prop(d, "hs_is_closed_won")))
            .copied();
        let mut open: Vec<&Value> = ds
            .iter()
            .filter(|d| !yes(prop(d, "hs_is_closed")))
            .copied()
            .collect();
        open.sort_by_key(|d| std::cmp::Reverse(js_s(prop(d, "createdate"))));
        let Some(d) = won.or(open.first().copied()) else {
            continue;
        };
        let amount = js_s(prop(d, "amount")).parse::<f64>().unwrap_or(0.0);
        let cd = prop(d, "createdate");
        a["deal"] = json!({ "amount": amount, "opened": if cd.is_null() { now_iso.to_owned() } else { js_s(cd) } });
        let amt = if amount > 0.0 {
            format!(" · {}", money(amount))
        } else {
            String::new()
        };
        let did = if won.is_some() {
            move_forward(
                a,
                "won",
                &format!("Deal won in HubSpot{amt}"),
                "HubSpot",
                now_iso,
            )
        } else {
            move_forward(
                a,
                "opportunity",
                &format!("Deal opened in HubSpot{amt}"),
                "HubSpot",
                now_iso,
            )
        };
        if did {
            moved += 1;
        }
    }
    logs.push((
        true,
        format!(
            "HubSpot read: {} owners · {matched} of {n_accounts} accounts found · {} deals{}",
            owners.len(),
            deals.len(),
            if moved > 0 {
                format!(" · {moved} moved")
            } else {
                String::new()
            }
        ),
    ));
    Ok(())
}

/// The ABM card's four properties.
pub fn card_props() -> Value {
    let stages: Vec<Value> = STAGES
        .iter()
        .enumerate()
        .map(|(i, s)| json!({ "label": stage_label(s), "value": s, "displayOrder": i, "hidden": false }))
        .collect();
    let pr: Vec<Value> = ["1:1", "1:few", "1:many"]
        .iter()
        .enumerate()
        .map(|(i, p)| json!({ "label": p, "value": p.replace(':', "_"), "displayOrder": i, "hidden": false }))
        .collect();
    json!([
        { "name": "abm_stage", "label": "ABM stage", "type": "enumeration", "fieldType": "select", "options": stages },
        { "name": "abm_priority", "label": "ABM priority", "type": "enumeration", "fieldType": "select", "options": pr },
        { "name": "abm_why", "label": "ABM: why here", "type": "string", "fieldType": "textarea" },
        { "name": "abm_next", "label": "ABM: next step", "type": "string", "fieldType": "text" },
    ])
}
/// The card for one account, as Node's `JSON.stringify(cardFor(a))` (same key order, so cards Node wrote still match).
pub fn card_for(a: &Value) -> String {
    let pr = if a["priority"].is_null() {
        "1:many".into()
    } else {
        js_s(&a["priority"])
    };
    let why = arr(&a["history"])
        .last()
        .map(|h| string_or(&h["why"], ""))
        .unwrap_or_default();
    let who = if a["next"]["who"] == "sales" {
        "Sales"
    } else {
        "Marketing"
    };
    super::js::stringify(&json!({
        "abm_stage": a["stage"],
        "abm_priority": pr.replacen(':', "_", 1),
        "abm_why": why,
        "abm_next": format!("{who}: {}", js_s(&a["next"]["text"])),
    }))
}

const CARD_ASK: &str = "crm.write:abm";

/// HubSpot write: the card properties (created once) and each company's card when it changed. Reading HubSpot is no yes
/// to writing it: nothing is written until a person allows this update in Work, or switches the standing
/// rule on. Each write is claimed first and never repeated when its answer was lost.
pub async fn push(
    doc: &mut Value,
    t: &Tools<'_>,
    logs: &mut Logs,
    memo: &mut Memo,
    now_iso: &str,
) -> Result<(), String> {
    let mut changed: Vec<(usize, String, String)> = vec![];
    for (i, a) in doc["accounts"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if !truthy(&a["crm"]["id"]) {
            continue;
        }
        let id = js_s(&a["crm"]["id"]);
        let card = card_for(a);
        if st(&a["crm"]["pushed"]) != card {
            changed.push((i, id, card));
        }
    }
    // Changed with every completed read, so the same card may be written again later (A, B, back to A) while a run
    // repeated after a clashing save finds its own claim.
    let round = js_s(&doc["sync"]["hubspotAt"]);
    let standing = effects::rule_on(t.db, t.company, CRM_RULE)
        .await
        .map_err(|e| e.to_string())?;
    if !standing {
        let mut yes = vec![];
        let mut asked: Vec<String> = vec![];
        for c in changed {
            let h = Key::content_revision(&json!([c.1, c.2]));
            if effects::rule_on(t.db, t.company, &once_rule(&h))
                .await
                .map_err(|e| e.to_string())?
            {
                yes.push(c);
            } else {
                asked.push(js_s(&doc["accounts"][c.0]["name"]));
                memo.asked.push(h);
            }
        }
        changed = yes;
        if !asked.is_empty() {
            let n = asked.len();
            let names = asked.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
            let title = format!(
                "Update {n} {} in HubSpot?",
                if n == 1 { "company" } else { "companies" }
            );
            let sub = format!(
                "ABM stage, priority, why and next step on {names}{}. Nothing is written until you say so.",
                if n > 5 {
                    format!(" and {} more", n - 5)
                } else {
                    String::new()
                }
            );
            crate::sent::ask(
                t.db,
                t.company,
                &Ask {
                    id: CARD_ASK,
                    agent: "abm",
                    title: &title,
                    sub: &sub,
                    yes: (
                        "Update now",
                        "effects.allowCrm",
                        json!({ "writes": memo.asked, "run": { "kind": "abm" } }),
                        "Allowed: HubSpot updates with the next sync",
                    ),
                    other: (
                        "Always update",
                        "effects.setRule",
                        json!({ "rule": CRM_RULE, "on": true }),
                        "On: ABM keeps HubSpot updated",
                    ),
                },
            )
            .await
            .map_err(|e| e.to_string())?;
        }
        memo.asked.clear();
    }
    if changed.is_empty() {
        return Ok(());
    }
    let who = Who::rule(CRM_RULE);
    let hub = t.conn("hubspot");
    if !truthy(&doc["sync"]["propsAt"]) {
        let inputs: Vec<Value> = arr(&card_props())
            .iter()
            .map(|p| {
                let mut p = p.clone();
                p["groupName"] = json!("companyinformation");
                p
            })
            .collect();
        match on_tool(
            &hub,
            H_CREATE_PROPS,
            &json!({ "objectType": "companies", "inputs": inputs }),
            "hubspot.properties",
            "abm-card",
            "1",
            &who,
            "Add the ABM fields to HubSpot companies",
        )
        .await
        .map_err(|e| e.to_string())?
        {
            Act::Did(..) | Act::Already(_) => {}
            Act::Refused(e) if e.to_lowercase().contains("exist") => {}
            Act::Busy => return Ok(()),
            a => return Err(a.why()),
        }
        doc["sync"]["propsAt"] = json!(now_iso);
    }
    let mut wrote = 0;
    for (n, part) in changed.chunks(100).enumerate() {
        let inputs: Vec<Value> = part
            .iter()
            .map(|(_, id, card)| json!({ "id": id, "properties": serde_json::from_str::<Value>(card).unwrap_or(Value::Null) }))
            .collect();
        let args = json!({ "inputs": inputs });
        let act = on_tool(
            &hub,
            H_UPDATE_COMPANIES,
            &args,
            "hubspot.companies",
            &format!("abm-cards:{n}"),
            &Key::content_revision(&json!([round, args])),
            &who,
            &format!("ABM card on {} HubSpot companies", part.len()),
        )
        .await
        .map_err(|e| e.to_string())?;
        if act.out().is_none() {
            if !matches!(act, Act::Busy) {
                logs.push((false, format!("HubSpot: {}", cut(&act.why(), 160))));
            }
            continue;
        }
        wrote += part.len();
        for (i, _, card) in part {
            doc["accounts"][*i]["crm"]["pushed"] = json!(card);
        }
    }
    if wrote > 0 {
        let n = wrote;
        logs.push((
            true,
            format!(
                "HubSpot: ABM card updated on {n} {}",
                if n == 1 { "company" } else { "companies" }
            ),
        ));
    }
    Ok(())
}

// ---- Slack ------------------------------------------------------------------------------------------------------

pub const S_SEND: &str = "SLACK_SEND_MESSAGE";
pub const S_USER_BY_EMAIL: &str = "SLACK_FIND_USER_BY_EMAIL_ADDRESS";

/// One Slack message to one place, posted at most once: claimed outside the ABM document (which a person can save over
/// at any moment), so a clashing save, a restart or a second sync finds it posted. `line` is what the log says.
struct Post<'a> {
    kind: &'a str,
    target: &'a str,
    revision: &'a str,
    what: &'a str,
    channel: &'a str,
    text: &'a str,
    saved: Value,
}
async fn post_once(t: &Tools<'_>, p: Post<'_>) -> Act {
    let slack = t.conn("slack");
    let args = json!({ "channel": p.channel, "markdown_text": p.text });
    let r = effects::act(
        t.db,
        &Key::new(t.company, p.kind, p.target, p.revision),
        &Who::approval(None, format!("{}:{}", p.kind, p.target)),
        p.what,
        &args,
        |_| async {
            let v = slack.run(S_SEND, &args).await.map_err(Fail::from_text)?;
            let ts = v["ts"].as_str().map(str::to_owned);
            Ok((ts, p.saved.clone()))
        },
    )
    .await;
    // The ledger couldn't be reached: nothing was posted.
    r.unwrap_or_else(|e| Act::Refused(e.to_string()))
}
/// What a post saved, or the words to use when a person said "it went out" (nothing saved then).
fn saved_or(act: &Act, k: &str, d: &str) -> String {
    act.out()
        .and_then(|(_, v)| v[k].as_str())
        .unwrap_or(d)
        .to_owned()
}
async fn user_id(t: &Tools<'_>, memo: &mut Memo, email: Option<String>) -> Option<String> {
    let email = email.filter(|e| !e.is_empty())?;
    if let Some(u) = memo.users.get(&email) {
        return u.clone();
    }
    let id = match t
        .ex(S_USER_BY_EMAIL, "slack", json!({ "email": email }))
        .await
    {
        Ok(r) => {
            let first = list(&r)
                .first()
                .map(|x| x["id"].clone())
                .unwrap_or(Value::Null);
            let v = string_or(or(or(&r["user"]["id"], &r["id"]), &first), "");
            if v.is_empty() { None } else { Some(v) }
        }
        Err(_) => None,
    };
    memo.users.insert(email, id.clone());
    id
}
fn email_of(doc: &Value, name: &str) -> Option<String> {
    let t = arr(&doc["team"])
        .iter()
        .find(|m| st(&m["name"]) == name)
        .map(|m| &m["email"])
        .filter(|e| !e.is_null());
    let o = || {
        arr(&doc["sync"]["owners"])
            .iter()
            .find(|o| st(&o["name"]) == name)
            .map(|o| &o["email"])
            .filter(|e| !e.is_null())
    };
    t.or_else(o).map(js_s)
}
fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

pub fn brief_text(a: &Value, dm: bool) -> String {
    // The brief as the marketer checked and edited it, when there is one (the app's handoffBrief).
    let edited = st(&a["handoff"]["brief"]);
    if !edited.trim().is_empty() {
        return edited.trim().to_owned();
    }
    let owner = js_s(&a["owner"]);
    let first = owner.split(' ').next().unwrap_or("");
    let people = arr(&a["people"]);
    let who = people
        .iter()
        .filter(|p| truthy(&p["role"]))
        .map(|p| format!("{} ({})", js_s(&p["name"]), js_s(&p["role"])))
        .collect::<Vec<_>>()
        .join(", ");
    let who = if who.is_empty() {
        "No buying group yet".into()
    } else {
        who
    };
    let miss: Vec<&str> = ROLES
        .iter()
        .filter(|r| !people.iter().any(|p| st(&p["role"]) == **r))
        .copied()
        .collect();
    let why = arr(&a["history"])
        .last()
        .map(|h| &h["why"])
        .filter(|w| !w.is_null())
        .unwrap_or(&a["latest"]);
    let mut lines = vec![
        format!(
            "*{}* is ready for sales{} · {}",
            js_s(&a["name"]),
            if dm {
                String::new()
            } else {
                format!(", {first}")
            },
            stage_label(st(&a["stage"]))
        ),
        format!("*Why now:* {}", js_s(why)),
    ];
    if truthy(&a["report"]["angle"]["text"]) {
        lines.push(format!("*Angle:* {}", js_s(&a["report"]["angle"]["text"])));
    }
    lines.push(format!(
        "*Buying group:* {who}{}",
        if !miss.is_empty() && miss.len() < ROLES.len() {
            format!(" · missing {}", miss.join(", ").to_lowercase())
        } else {
            String::new()
        }
    ));
    lines.push(format!("*Next:* {}", js_s(&a["next"]["text"])));
    lines.push("Agreed: you take it within 1 working day. Log your first touch in HubSpot and we'll count it as accepted.".into());
    lines.join("\n")
}

fn channel_of(doc: &Value) -> String {
    let c = st(&doc["handoffSet"]["channel"]);
    if c.is_empty() {
        "#abm".into()
    } else {
        c.into()
    }
}

pub async fn send_handoffs(
    doc: &mut Value,
    t: &Tools<'_>,
    memo: &mut Memo,
    logs: &mut Logs,
    now_ms: f64,
) {
    let channel = channel_of(doc);
    let n = arr(&doc["accounts"]).len();
    for i in 0..n {
        let a = doc["accounts"][i].clone();
        let h = &a["handoff"];
        if !h.is_object() || truthy(&h["sent"]) || truthy(&h["accepted"]) || truthy(&h["notNow"]) {
            continue;
        }
        if truthy(&h["holdUntil"]) && parse_date(st(&h["holdUntil"])) > now_ms {
            continue; // marketing is still checking the brief
        }
        let owner = js_s(&a["owner"]);
        let uid = user_id(t, memo, email_of(doc, &owner)).await;
        let target = uid.clone().unwrap_or_else(|| channel.clone());
        let name = js_s(&a["name"]);
        let line = format!(
            "Slack: {name} handed off to {owner}{}",
            if uid.is_some() {
                String::new()
            } else {
                format!(" (in {channel}: not found in Slack by email)")
            }
        );
        let via = if uid.is_some() {
            owner.clone()
        } else {
            channel.clone()
        };
        let at = iso(now_ms);
        let act = post_once(
            t,
            Post {
                kind: "abm.slack.handoff",
                target: &js_s(&a["id"]),
                revision: &js_s(&h["at"]),
                what: &format!("Hand-off of {name} to {owner} in Slack"),
                channel: &target,
                text: &brief_text(&a, uid.is_some()),
                saved: json!({ "at": at, "line": line, "via": via }),
            },
        )
        .await;
        let hm = &mut doc["accounts"][i]["handoff"];
        if act.out().is_some() {
            hm["sent"] = json!(saved_or(&act, "at", &at));
            if let Some(m) = hm.as_object_mut() {
                m.remove("sendError");
            }
            hm["via"] = json!(saved_or(&act, "via", &via));
            logs.push((true, saved_or(&act, "line", &line)));
        } else if !matches!(act, Act::Busy) {
            let e = cut(&act.why(), 160);
            // Said once: an unsure one is looked at every run until someone says what happened.
            if hm["sendError"] != json!(e) {
                logs.push((false, format!("Slack: couldn't hand off {name}: {e}")));
            }
            hm["sendError"] = json!(e);
        }
    }
}

/// Each waiting "Tell the rep" message to the account's owner directly, else the team channel.
pub async fn send_tells(
    doc: &mut Value,
    t: &Tools<'_>,
    memo: &mut Memo,
    logs: &mut Logs,
    now_ms: f64,
) {
    let channel = channel_of(doc);
    let todo: Vec<usize> = arr(&doc["tells"])
        .iter()
        .enumerate()
        .filter(|(_, x)| !truthy(&x["sent"]))
        .map(|(i, _)| i)
        .take(20)
        .collect();
    for i in todo {
        let tl = doc["tells"][i].clone();
        let owner = js_s(&tl["owner"]);
        let uid = user_id(t, memo, email_of(doc, &owner)).await;
        let text = js_s(&tl["text"]);
        let (to, body) = match uid {
            Some(u) => (u, text),
            None => (
                channel.clone(),
                if owner != "–" {
                    format!("For {owner}: {text}")
                } else {
                    text
                },
            ),
        };
        let acc = arr(&doc["accounts"])
            .iter()
            .find(|a| a["id"] == tl["accountId"])
            .map(|a| js_s(&a["name"]))
            .unwrap_or_else(|| "an account".into());
        let whom = if owner == "–" {
            "the team".to_owned()
        } else {
            owner.clone()
        };
        let line = format!("Slack: told {whom} about {acc}");
        let at = iso(now_ms);
        let act = post_once(
            t,
            Post {
                kind: "abm.slack.tell",
                target: &js_s(&tl["id"]),
                revision: "",
                what: &format!("Tell {whom} about {acc} in Slack"),
                channel: &to,
                text: &body,
                saved: json!({ "at": at, "line": line }),
            },
        )
        .await;
        let tm = &mut doc["tells"][i];
        if act.out().is_some() {
            tm["sent"] = json!(saved_or(&act, "at", &at));
            if let Some(m) = tm.as_object_mut() {
                m.remove("error");
            }
            logs.push((true, line));
        } else if !matches!(act, Act::Busy) {
            let e = cut(&act.why(), 160);
            if tm["error"] != json!(e) {
                logs.push((false, format!("Slack: couldn't tell {owner}: {e}")));
            }
            tm["error"] = json!(e);
        }
    }
    if let Some(t) = doc["tells"].as_array_mut() {
        t.truncate(200);
    }
}

fn heat_word(people: usize, times: f64, usual: f64) -> String {
    format!(
        "{people} {} this week · {}",
        if people == 1 { "person" } else { "people" },
        if times >= 99.0 || usual == 0.0 {
            "nothing the weeks before".to_owned()
        } else {
            format!("{}× a usual week", num(times))
        }
    )
}

/// Weekdays at the set time (the worker's clock), each rep's hot accounts; nothing on a day with nothing hot unless
/// asked.
pub async fn send_digest(
    doc: &mut Value,
    t: &Tools<'_>,
    memo: &mut Memo,
    logs: &mut Logs,
    now_ms: f64,
) {
    let mut d = json!({ "on": true, "zero": false, "time": "08:30" });
    for (k, v) in doc["digest"].as_object().into_iter().flatten() {
        d[k] = v.clone();
    }
    let Some(local) = Local.timestamp_millis_opt(now_ms as i64).single() else {
        return;
    };
    let wd = local.weekday().num_days_from_sunday();
    if !truthy(&d["on"]) || wd == 0 || wd == 6 {
        return;
    }
    let tm = js_s(&d["time"]);
    let mut hm = tm.split(':').map(|x| x.parse::<u32>().ok());
    let (hh, mm) = (
        hm.next().flatten().unwrap_or(8),
        hm.next().flatten().unwrap_or(30),
    );
    if local.hour() * 60 + local.minute() < hh * 60 + mm {
        return;
    }
    let day = cut(&iso(now_ms), 10);
    let rules = if doc["rules"].is_null() {
        default_rules()
    } else {
        doc["rules"].clone()
    };
    super::js::ensure(&mut doc["sync"], "digestSent", json!({}));
    let real_now = crate::abm_linkedin::util::now_ms() as f64;
    let reps: Vec<String> = arr(&doc["plan"]["reps"]).iter().map(js_s).collect();
    for rep in reps {
        if st(&doc["sync"]["digestSent"][&rep]) == day {
            continue;
        }
        let hot: Vec<&Value> = arr(&doc["accounts"])
            .iter()
            .filter(|a| st(&a["owner"]) == rep && heat(&rules, a, real_now).hot)
            .collect();
        if hot.is_empty() && !truthy(&d["zero"]) {
            doc["sync"]["digestSent"][&rep] = json!(day);
            continue;
        }
        let Some(uid) = user_id(t, memo, email_of(doc, &rep)).await else {
            doc["sync"]["digestSent"][&rep] = json!(day);
            logs.push((
                false,
                format!("Slack: no daily email for {rep}: not found in Slack by email"),
            ));
            continue;
        };
        let first = rep.split(' ').next().unwrap_or("");
        let n = hot.len();
        let mut lines = vec![format!(
            "Good morning, {first}. {}",
            if n > 0 {
                format!(
                    "{n} of your accounts {} hot this week.",
                    if n == 1 { "is" } else { "are" }
                )
            } else {
                "Nothing is hot today.".into()
            }
        )];
        for a in &hot {
            let h = heat(&rules, a, real_now);
            let next = js_s(&a["next"]["text"]);
            lines.push(format!(
                "• *{}* · {} · {} · {}",
                js_s(&a["name"]),
                stage_label(st(&a["stage"])),
                heat_word(h.people, h.times, h.usual),
                if a["next"]["who"] == "sales" {
                    next
                } else {
                    format!("marketing: {}", next.to_lowercase())
                }
            ));
        }
        let line = format!("Slack: daily email to {rep} ({n} hot)");
        let act = post_once(
            t,
            Post {
                kind: "abm.slack.digest",
                target: &rep,
                revision: &day,
                what: &format!("Daily ABM message to {rep} in Slack"),
                channel: &uid,
                text: &lines.join("\n"),
                saved: json!({ "line": line }),
            },
        )
        .await;
        match act {
            Act::Did(..) | Act::Already(_) => {
                doc["sync"]["digestSent"][&rep] = json!(day);
                logs.push((true, saved_or(&act, "line", &line)));
            }
            Act::Busy => {}
            Act::Refused(e) => logs.push((
                false,
                format!("Slack: daily email to {rep} failed: {}", cut(&e, 120)),
            )),
            // It may be in Slack already: today's is over either way.
            Act::Uncertain(_) => {
                doc["sync"]["digestSent"][&rep] = json!(day);
                logs.push((
                    false,
                    format!("Slack: daily email to {rep} may have gone out"),
                ));
            }
        }
    }
}

#[cfg(test)]
mod brief_tests {
    use super::brief_text;
    use serde_json::json;
    #[test]
    fn the_marketers_edit_wins() {
        let a = json!({ "name": "Beta", "owner": "Dana O.", "stage": "sales", "people": [], "history": [], "latest": "x", "next": { "text": "Call" },
            "handoff": { "at": "t", "to": "Dana O.", "brief": "  Call Ryan about renewals.  " } });
        assert_eq!(brief_text(&a, true), "Call Ryan about renewals.");
    }
}
