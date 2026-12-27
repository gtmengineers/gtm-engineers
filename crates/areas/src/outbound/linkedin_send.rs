//! Send to a LinkedIn tool (Node `outbound/linkedin-send.ts`): HeyReach by LinkedIn link, lemlist by email or LinkedIn
//! link, on the customer's own key, after the same human review as email. Each send is kept in `sends`, so nobody goes
//! to the same campaign twice.

use super::ownkeys::{Lead, send_to_campaign};
use super::{Result, s, say};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// How `Act::Uncertain` reads.
const CHECK: &str = "This may already have gone out";

static LI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)linkedin\.com/in/").expect("re"));

/// Rows ready for a LinkedIn tool: a person with a LinkedIn link (or an email, for lemlist), not sent there yet.
pub async fn review_linkedin(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    let cols = gtm_engine::tables::get_columns(db, table).await?;
    let line = cols.iter().find(|c| c.kind == "ai").map(|c| c.key.clone());
    let rows: Vec<String> = sqlx::query_scalar(
        "select r.id::text from rows r where r.table_id::text = $1 order by r.position",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    let cells: Vec<(String, String, String, Value)> = sqlx::query_as(
        "select c.row_id::text, col.key, col.kind, coalesce(c.value, 'null'::jsonb) from cells c join columns col on col.id = c.column_id where c.table_id::text = $1 and c.status = 'done'",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    let mut by: HashMap<String, Vec<(String, String, Value)>> = HashMap::new();
    for (r, k, kind, v) in cells {
        by.entry(r).or_default().push((k, kind, v));
    }
    let sent: HashSet<String> = sqlx::query_scalar(
        "select row_id::text from sends where table_id::text = $1 and app in ('heyreach', 'lemlist')",
    )
    .bind(table)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let empty = vec![];
    let mut out = vec![];
    for r in rows {
        if sent.contains(&r) {
            continue;
        }
        let mine = by.get(&r).unwrap_or(&empty);
        let get = |k: &str| mine.iter().find(|c| c.0 == k).map(|c| &c.2);
        let disp = |k: &str| get(k).map(|v| v["display"].clone()).unwrap_or(Value::Null);
        let person = mine.iter().map(|c| &c.2["data"]).find(|d| {
            js::truthy(&d["name"]) && (js::truthy(&d["title"]) || js::truthy(&d["linkedin_url"]))
        });
        let sv = |v: &Value| {
            if v.is_null() {
                String::new()
            } else {
                js::string(v)
            }
        };
        let li = match person.map(|p| &p["linkedin_url"]).filter(|v| !v.is_null()) {
            Some(v) => sv(v),
            None => mine
                .iter()
                .map(|c| {
                    let d = &c.2["data"];
                    if d["linkedin_url"].is_null() {
                        &d["profile_url"]
                    } else {
                        &d["linkedin_url"]
                    }
                })
                .find(|v| LI.is_match(&sv(v)))
                .or_else(|| {
                    mine.iter()
                        .map(|c| &c.2["display"])
                        .find(|v| LI.is_match(&sv(v)))
                })
                .map(sv)
                .unwrap_or_default(),
        };
        let email = mine
            .iter()
            .find(|c| c.1 == "waterfall" && js::truthy(&c.2["data"]["email"]))
            .map(|c| sv(&c.2["data"]["email"]))
            .unwrap_or_else(|| {
                let e = sv(&disp("email"));
                if e.contains('@') { e } else { String::new() }
            });
        if !LI.is_match(&li) && email.is_empty() {
            continue;
        }
        let first_of = |a: &Value, b: &Value| if a.is_null() { sv(b) } else { sv(a) };
        let name = match person.map(|p| &p["name"]) {
            Some(n) if !n.is_null() => sv(n),
            _ => first_of(&disp("full_name"), &disp("name")),
        };
        let title = match person.map(|p| &p["title"]) {
            Some(t) if !t.is_null() => sv(t),
            _ => sv(&disp("title")),
        };
        out.push(json!({
            "row_id": r, "name": name, "title": title, "company": sv(&disp("company")), "domain": sv(&disp("domain")),
            "linkedin_url": if LI.is_match(&li) { li } else { String::new() }, "email": email,
            "first_line": line.as_deref().map(|k| sv(&disp(k))).unwrap_or_default(),
        }));
    }
    Ok(out)
}

pub async fn send_linkedin(
    db: &PgPool,
    ws: &str,
    table: &str,
    app: &str,
    campaign: &Value,
    picked: &[Value],
) -> Result<Value> {
    if app != "heyreach" && app != "lemlist" {
        return say("Pick HeyReach or lemlist");
    }
    let ready: HashMap<String, Value> = review_linkedin(db, table)
        .await?
        .into_iter()
        .map(|r| (s(&r["row_id"]), r))
        .collect();
    let blocked = super::settings::excluded_domains(db, ws).await?;
    let mut sent = 0;
    let mut skipped: Map<String, Value> = Map::new();
    let mut skip = |k: &str| {
        let n = skipped.get(k).and_then(Value::as_i64).unwrap_or(0) + 1;
        skipped.insert(k.into(), json!(n));
    };
    let cid = s(&campaign["id"]);
    for p in picked {
        let Some(r) = ready.get(&s(&p["row_id"])) else {
            skip("not_ready");
            continue;
        };
        if app == "heyreach" && s(&r["linkedin_url"]).is_empty() {
            skip("no_linkedin");
            continue;
        }
        if blocked.contains(&s(&r["domain"]).to_lowercase())
            || blocked.contains(&s(&r["email"]).to_lowercase())
        {
            skip("never_contact");
            continue;
        }
        let fl = if p["first_line"].is_null() {
            s(&r["first_line"])
        } else {
            s(&p["first_line"])
        };
        let fl = js::trim(&fl).to_owned();
        let said = match send_to_campaign(
            db,
            ws,
            app,
            &cid,
            &Lead {
                full_name: s(&r["name"]),
                email: s(&r["email"]),
                company: s(&r["company"]),
                title: s(&r["title"]),
                domain: s(&r["domain"]),
                linkedin_url: s(&r["linkedin_url"]),
                first_line: fl.clone(),
            },
        )
        .await
        {
            Ok(x) => x,
            // It may have been added: Work asks the person to check that one; the rest go on.
            Err(e) if e.to_string().starts_with(CHECK) => {
                skip("to_check");
                continue;
            }
            Err(e) => return Err(e),
        };
        if said.starts_with("Skipped") {
            skip("skipped");
            continue;
        }
        let opt = |x: String| (!x.is_empty()).then_some(x);
        sqlx::query("insert into sends (table_id, row_id, app, campaign_id, campaign_name, email, linkedin_url, first_line, workspace_id) values ($1::uuid,$2::uuid,$3,$4,$5,$6,$7,$8,$9::uuid) on conflict (row_id, app, campaign_id) do nothing")
            .bind(table)
            .bind(s(&r["row_id"]))
            .bind(app)
            .bind(&cid)
            .bind(campaign["name"].as_str())
            .bind(opt(s(&r["email"])))
            .bind(opt(s(&r["linkedin_url"])))
            .bind(opt(fl))
            .bind(ws)
            .execute(db)
            .await?;
        sent += 1;
    }
    if sent == 0 {
        let why: Vec<String> = skipped
            .iter()
            .map(|(k, n)| format!("{} {}", n, k.replace('_', " ")))
            .collect();
        return say(format!(
            "Nothing sent{}",
            if why.is_empty() {
                String::new()
            } else {
                format!(": {}", why.join(", "))
            }
        ));
    }
    Ok(json!({ "sent": sent, "skipped": skipped }))
}
