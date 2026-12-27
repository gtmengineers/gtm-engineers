//! Enrich selected rows (Node `pipeline/outbound/enrich.ts`): each enrichment is one column built from the same
//! operations the plays use, added to the table and run only on the rows picked; and suggestions for the picked rows.
//! Customers see what it finds, never who supplies it.

use super::tbl::{cols, cut, js_string, s, truthy};
use super::{Result, say};
use gtm_providers::Providers;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

/// What the panel shows before anything runs.
pub fn enrichments() -> Value {
    json!([
        { "kind": "decision_maker", "label": "Find the decision maker", "column": "Decision maker", "gives": "Name and title of the best match for your roles", "example": "Maya Lindqvist · Head of Operations" },
        { "kind": "email", "label": "Work email", "column": "Work email", "gives": "Their work email, verified where possible", "example": "maya@copperstudio.com · verified" },
        { "kind": "phone", "label": "Phone", "column": "Phone", "gives": "The company's main phone number, with where it was found", "example": "+1 415 555 0142" },
        { "kind": "news", "label": "Recent news", "column": "News", "gives": "Their latest notable news: headline and date", "example": "Opens a second office in Austin · Oct 12" },
        { "kind": "hiring", "label": "Hiring for…", "column": "Hiring", "gives": "Their most recent job post in growth, sales or ops", "example": "Head of RevOps · posted Oct 3" },
        { "kind": "tech", "label": "Tech stack", "column": "Tech stack", "gives": "Tools detected on their website", "example": "HubSpot, DocuSign, Slack" },
        { "kind": "funding", "label": "Funding", "column": "Funding", "gives": "Their latest round: stage, amount, date", "example": "Series A · June 2026" },
        { "kind": "linkedin", "label": "LinkedIn activity", "column": "LinkedIn activity", "gives": "What the company posted on LinkedIn lately, in one line", "example": "Three posts on hiring ops leads this month" },
        { "kind": "report", "label": "Research report", "column": "Research report", "gives": "The business, how they sell, signals and gaps, each with its source, and an angle from your Claude", "example": "140-person agency; hiring a contracts manager" },
        { "kind": "custom", "label": "Custom question", "column": "Your question", "gives": "A one-line answer from the web, with its source", "example": "Yes: they list 40+ vendors on their partners page" },
    ])
}

fn spec(kind: &str, keys: &[String], icp: &Value, question: &Value) -> Result<Option<Value>> {
    let has = |k: &str| keys.iter().any(|x| x == k);
    let dm = if has("contact") {
        Some("contact")
    } else if has("decision_maker") {
        Some("decision_maker")
    } else {
        None
    };
    Ok(Some(match kind {
        "decision_maker" => {
            let titles = super::tbl::strs(&icp["titles"]);
            json!({ "key": "decision_maker", "name": "Decision maker", "kind": "enrichment", "config": { "op": "decision_maker", "input": { "domain": "{{domain}}", "titles": if titles.is_empty() { json!(["Founder or CEO"]) } else { json!(icp["titles"]) } } } })
        }
        "email" => {
            let Some(dm) = dm else {
                return say("Find the decision maker first: a work email needs a name");
            };
            json!({ "key": "work_email", "name": "Work email", "kind": "waterfall", "config": { "steps": [{ "op": "email.find", "input": { "full_name": format!("{{{{{dm}.name}}}}"), "domain": "{{domain}}" } }], "verify": { "op": "email.verify", "input": { "email": "{{__value.email}}" }, "accept": ["valid", "catch_all"] } }, "run_condition": format!("!!{{{{{dm}.name}}}}") })
        }
        "phone" => {
            json!({ "key": "phone", "name": "Phone", "kind": "research", "config": { "question": "What is the main public phone number for {{company}} ({{domain}})? Reply with the number only." } })
        }
        "news" => {
            json!({ "key": "news", "name": "News", "kind": "enrichment", "config": { "op": "signal.news", "input": { "domain": "{{domain}}" } } })
        }
        "hiring" => {
            json!({ "key": "hiring", "name": "Hiring", "kind": "enrichment", "config": { "op": "hiring.signals", "input": { "domain": "{{domain}}", "roles": ["growth", "marketing", "sales", "operations"] } } })
        }
        "tech" => {
            json!({ "key": "tech", "name": "Tech stack", "kind": "enrichment", "config": { "op": "tech.stack", "input": { "domain": "{{domain}}" } } })
        }
        "funding" => {
            json!({ "key": "funding", "name": "Funding", "kind": "enrichment", "config": { "op": "signal.funding", "input": { "domain": "{{domain}}" } } })
        }
        "linkedin" => {
            json!({ "key": "linkedin_activity", "name": "LinkedIn activity", "kind": "research", "config": { "question": "What has {{company}} ({{domain}}) posted on LinkedIn in the last 30 days? One line." } })
        }
        "rescore" => {
            json!({ "key": "about", "name": "What they sell", "kind": "research", "config": { "question": "What does {{domain}} sell, and to whom? One sentence." } })
        }
        "custom" => {
            let qn = crate::toolkit::js::trim(&s(question)).to_string();
            if qn.is_empty() {
                return say("Type the question to ask about each company");
            }
            let mut slug = String::new();
            let mut gap = false;
            for c in qn.to_lowercase().chars() {
                if c.is_ascii_lowercase() || c.is_ascii_digit() {
                    if gap {
                        slug.push('_');
                        gap = false;
                    }
                    slug.push(c);
                } else {
                    gap = true;
                }
            }
            if gap {
                slug.push('_');
            }
            let slug = slug.strip_prefix('_').unwrap_or(&slug);
            let slug = slug.strip_suffix('_').unwrap_or(slug);
            let slug = cut(slug, 24);
            let slug = if slug.is_empty() {
                "question".into()
            } else {
                slug
            };
            let name = if qn.encode_utf16().count() > 40 {
                format!("{}…", cut(&qn, 38))
            } else {
                qn.clone()
            };
            json!({ "key": format!("q_{slug}"), "name": name, "kind": "research", "config": { "question": format!("{qn} About {{{{company}}}} ({{{{domain}}}}). One sentence.") } })
        }
        // Node's switch falls through for unknown kinds: nothing is added.
        _ => return Ok(None),
    }))
}

fn not_found() -> super::Error {
    super::Error::Say("Table not found in this workspace".into())
}
async fn own(db: &PgPool, ws: &str, table: &str) -> Result<()> {
    super::tbl::own(db, ws, table)
        .await
        .map(|_| ())
        .map_err(|_| not_found())
}
async fn add(db: &PgPool, table: &str, col: &Value) -> Result<()> {
    let spec: gtm_engine::tables::ColumnSpec = serde_json::from_value(col.clone())
        .map_err(|_| super::Error::Say("Missing or bad input: column".into()))?;
    gtm_engine::tables::add_column(db, table, &spec).await?;
    Ok(())
}

/// The table must be in the caller's workspace: never read or change another company's cells (Node `ownTable`).
async fn own_table(db: &PgPool, ws: &str, table: &str) -> Result<()> {
    let ok = uuid::Uuid::parse_str(table).is_ok() && table.len() == 36;
    let owner: Option<String> = if ok {
        sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?
    } else {
        None
    };
    if owner.as_deref() != Some(ws) {
        return say("Unknown table");
    }
    Ok(())
}

/// Node `enrichRows`: add each enrichment's column (or reuse it) and run it on the selected rows only.
pub async fn enrich_rows(
    db: &PgPool,
    ws: &str,
    table: &str,
    row_ids: &[String],
    kinds: &[String],
    question: &Value,
) -> Result<Value> {
    if row_ids.is_empty() {
        return say("Select at least one row");
    }
    if kinds.is_empty() {
        return say("Pick what to add");
    }
    own_table(db, ws, table).await?;
    // The table's own ICP (its brief's, or its play's), as the app reads it.
    let icp = super::icp_pick::table_icp(db, table)
        .await?
        .0
        .map(|r| r["fields"].clone())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let mut order: Vec<&str> = vec!["decision_maker"];
    order.extend(
        kinds
            .iter()
            .map(String::as_str)
            .filter(|k| *k != "decision_maker"),
    );
    let order: Vec<&str> = order
        .into_iter()
        .filter(|k| kinds.iter().any(|x| x == k))
        .collect();
    let mut ran: Vec<String> = vec![];
    for k in order {
        let keys: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
        let has = |x: &str| keys.iter().any(|y| y == x);
        let reuse = if k == "decision_maker" && has("contact") {
            Some("contact")
        } else if k == "email" && has("email") {
            Some("email")
        } else {
            None
        };
        if let Some(r) = reuse {
            ran.push(r.into());
            continue;
        }
        if k.starts_with("tool:") {
            // More-tools columns need the tool catalog, which isn't on this server yet.
            return say("That tool can't run on rows yet");
        }
        if k == "report" {
            for col in crate::plays::templates::report_steps(&json!({ "offer": icp["offer"] })) {
                let key = s(&col["key"]);
                if !has(&key) {
                    add(db, table, &col).await?;
                }
                ran.push(key);
            }
            continue;
        }
        let Some(col) = spec(k, &keys, &icp, question)? else {
            // Node pushes `undefined` and run_columns then fails on it.
            return say("Missing or bad input: column");
        };
        let key = s(&col["key"]);
        if !has(&key) {
            add(db, table, &col).await?;
        }
        ran.push(key);
        if k == "rescore" && has("fit") {
            ran.push("fit".into());
        }
    }
    let ids = super::tbl::uuids(row_ids);
    let r = gtm_engine::runs::create_run(db, table, &ran, "ui", Some(&ids), false).await?;
    Ok(json!({ "columns": ran, "run_id": r.run_id.to_string(), "cells": r.total }))
}

fn first_words(t: &str) -> String {
    let t = t.strip_suffix('.').unwrap_or(t);
    crate::toolkit::js::trim(t.split([';', ',', '.']).next().unwrap_or("")).to_lowercase()
}

/// Node `suggestEnrichment`: 2–4 next steps for the picked rows, each with its reason; nothing runs.
pub async fn suggest_enrichment(
    db: &PgPool,
    ws: &str,
    table: &str,
    row_ids: &[String],
) -> Result<Value> {
    if row_ids.is_empty() {
        return say("Select at least one row");
    }
    own_table(db, ws, table).await?;
    // The table's own ICP (its brief's, or its play's), as the app reads it.
    let icp = super::icp_pick::table_icp(db, table)
        .await?
        .0
        .map(|r| r["fields"].clone())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let keys: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
    let has = |x: &str| keys.iter().any(|y| y == x);
    let ids = super::tbl::uuids(row_ids);
    let cells: Vec<(uuid::Uuid, String, String, Option<Value>)> = sqlx::query_as("select c.row_id, col.key, c.status, c.value from cells c join columns col on col.id = c.column_id where c.table_id::text = $1 and c.row_id = any($2::uuid[])")
        .bind(table).bind(&ids).fetch_all(db).await?;
    let mut by: HashMap<String, serde_json::Map<String, Value>> = HashMap::new();
    for (r, k, st, v) in cells {
        by.entry(r.to_string())
            .or_default()
            .insert(k, json!({ "status": st, "value": v }));
    }
    let rows: Vec<Value> = row_ids
        .iter()
        .map(|id| Value::Object(by.get(id).cloned().unwrap_or_default()))
        .collect();
    let n = rows.len();
    let person = if has("contact") {
        Some("contact")
    } else if has("decision_maker") {
        Some("decision_maker")
    } else {
        None
    };
    let titles = super::tbl::strs(&icp["titles"]);
    let role = titles
        .first()
        .cloned()
        .unwrap_or_else(|| "decision maker".into());
    let done = |c: &Value| c["status"] == "done";

    let unsure: Vec<&Value> = rows
        .iter()
        .filter(|r| r["fit"]["value"]["data"]["verdict"] == "unsure")
        .collect();
    let mut counts: Vec<(String, usize)> = vec![];
    for r in &unsure {
        let reason = s(&r["fit"]["value"]["data"]["reason"]);
        if reason.is_empty() {
            continue;
        }
        let k = first_words(&reason);
        match counts.iter_mut().find(|c| c.0 == k) {
            Some(c) => c.1 += 1,
            None => counts.push((k, 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let top_reason = counts.first().map(|c| c.0.clone());
    let has_person =
        |r: &Value| person.is_some_and(|p| done(&r[p]) && truthy(&r[p]["value"]["data"]["name"]));
    let no_person = rows.iter().filter(|r| !has_person(r)).count();
    let with_person_no_email = if person.is_some() {
        rows.iter()
            .filter(|r| has_person(r) && !(done(&r["email"]) || done(&r["work_email"])))
            .count()
    } else {
        0
    };
    let hiring = rows.iter().filter(|r| done(&r["hiring"])).count();
    let no_signal = rows
        .iter()
        .filter(|r| !done(&r["hiring"]) && !done(&r["news"]) && !done(&r["funding"]))
        .count();
    let nf = n as f64;

    let mut out: Vec<Value> = vec![];
    if !unsure.is_empty() && unsure.len() as f64 / nf >= 0.3 {
        let tr = top_reason
            .map(|t| format!(", mostly “{t}”"))
            .unwrap_or_default();
        out.push(json!({ "id": "rescore", "title": "Check what each sells, then re-score fit", "reason": format!("{} of {n} are Unsure{tr}. Knowing what they sell settles most of them.", unsure.len()), "kinds": ["rescore"], "adds": "What they sell, then a fresh fit check" }));
    }
    if no_person > 0 {
        out.push(json!({ "id": "person", "title": format!("Find the {role}"), "reason": format!("{no_person} of {n} have no person to reach yet."), "kinds": ["decision_maker"], "adds": "Decision maker" }));
    }
    if with_person_no_email > 0 {
        out.push(json!({ "id": "email", "title": "Find their work emails", "reason": format!("{with_person_no_email} have a person but no email, so they can't go to a play yet."), "kinds": ["email"], "adds": "Work email" }));
    }
    if hiring > 0 && hiring as f64 / nf >= 0.5 {
        out.push(json!({ "id": "roles", "title": "Pull the open roles to use in the first line", "reason": format!("{hiring} of {n} are hiring. A specific role makes the first line land."), "kinds": ["custom"], "question": "Which open role on their careers page best shows they need help with contracts or operations? Name it.", "adds": "The open role to mention" }));
    } else if no_signal > 0 && no_signal as f64 / nf >= 0.5 {
        out.push(json!({ "id": "signal", "title": "Look for a reason to reach out now", "reason": format!("{no_signal} of {n} have no signal yet. News or a job post gives the message a why-now."), "kinds": ["news", "hiring"], "adds": "News and Hiring" }));
    }
    if out.len() < 2 {
        out.push(json!({ "id": "tech", "title": "See which tools they already use", "reason": "Shows who already pays for something like you, or who's using a tool you replace.", "kinds": ["tech"], "adds": "Tech stack" }));
    }
    let fit = rows
        .iter()
        .filter(|r| r["fit"]["value"]["data"]["verdict"] == "keep")
        .count();
    let with = if person.is_some() {
        format!(", {} with a person", n - no_person)
    } else {
        String::new()
    };
    let hir = if hiring > 0 {
        format!(", {hiring} hiring")
    } else {
        String::new()
    };
    let said = format!(
        "I looked at the {n} you picked: {fit} fit, {} unsure{with}{hir}. Here's what I'd do next.",
        unsure.len()
    );
    out.truncate(4);
    Ok(json!({ "said": said, "suggestions": out, "more": enrichments() }))
}

// ---- Route ------------------------------------------------------------------------------------------------------------
/// GET /api/outbound/enrich (guard: view).
pub async fn enrich_get(_db: &PgPool, _ws: &str, _q: &HashMap<String, String>) -> Result<Value> {
    Ok(json!({ "enrichments": enrichments() }))
}
/// POST /api/outbound/enrich (guard: view, as Node): `{ action: "suggest", table_id, row_ids }` or
/// `{ table_id, row_ids, kinds, question }`.
pub async fn enrich_post(
    db: &PgPool,
    _data: Option<&Providers>,
    ws: &str,
    b: &Value,
) -> Result<Value> {
    let table = js_string(&b["table_id"]);
    let rows: Vec<String> = b["row_ids"]
        .as_array()
        .map(|a| a.iter().map(js_string).collect())
        .unwrap_or_default();
    if b["action"] == "suggest" {
        if rows.is_empty() {
            return say("Select at least one row");
        }
        own(db, ws, &table).await?;
        return suggest_enrichment(db, ws, &table, &rows).await;
    }
    let kinds: Vec<String> = b["kinds"]
        .as_array()
        .map(|a| a.iter().map(js_string).collect())
        .unwrap_or_default();
    if rows.is_empty() {
        return say("Select at least one row");
    }
    if kinds.is_empty() {
        return say("Pick what to add");
    }
    own(db, ws, &table).await?;
    enrich_rows(db, ws, &table, &rows, &kinds, &b["question"]).await
}
