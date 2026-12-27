//! Outbound setup for one company (Node `outbound/settings.ts`): who they sell to, which of their tools are ticked as
//! connected, their lists (customers, do-not-contact). Every play reads the ICP from here.
//! Not ported: `testCustomers` / `seedTestLists` (setup's "demo_lists" answers "Not available" in Node too).

use super::{Result, s};
use crate::plays::audiences::{create_segment, upsert_record};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

pub const APPS: [&str; 7] = [
    "claude",
    "chatgpt",
    "smartlead",
    "instantly",
    "hubspot",
    "salesforce",
    "slack",
];
/// The name a customer sees for each of their tools.
pub fn app_label(app: &str) -> Option<&'static str> {
    Some(match app {
        "claude" | "chatgpt" => "AI writer",
        "smartlead" => "Smartlead",
        "instantly" => "Instantly",
        "hubspot" => "HubSpot",
        "salesforce" => "Salesforce",
        "slack" => "Slack",
        _ => return None,
    })
}

/// `{icp, connections, setup}` (empty objects when nothing is saved).
pub async fn get_settings(db: &PgPool, ws: &str) -> Result<Value> {
    let v: Option<Value> = sqlx::query_scalar(
        "select jsonb_build_object('icp', icp, 'connections', connections, 'setup', setup) from outbound_settings where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?;
    Ok(v.unwrap_or_else(|| json!({ "icp": {}, "connections": {}, "setup": {} })))
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

async fn save(
    db: &PgPool,
    ws: &str,
    icp: Option<Value>,
    connections: Option<Map<String, Value>>,
    setup: Option<Map<String, Value>>,
) -> Result<Value> {
    let cur = get_settings(db, ws).await?;
    let mut c = obj(&cur["connections"]);
    c.extend(connections.unwrap_or_default());
    let mut st = obj(&cur["setup"]);
    st.extend(setup.unwrap_or_default());
    let next =
        json!({ "icp": icp.unwrap_or_else(|| cur["icp"].clone()), "connections": c, "setup": st });
    sqlx::query(
        "insert into outbound_settings (workspace_id, icp, connections, setup) values ($1::uuid, $2, $3, $4)
         on conflict (workspace_id) do update set icp = excluded.icp, connections = excluded.connections, setup = excluded.setup, updated_at = now()",
    )
    .bind(ws)
    .bind(&next["icp"])
    .bind(&next["connections"])
    .bind(&next["setup"])
    .execute(db)
    .await?;
    Ok(next)
}
pub async fn save_icp(db: &PgPool, ws: &str, icp: &Value) -> Result<Value> {
    // Node stores whatever was posted (undefined keeps the old ICP).
    save(db, ws, (!icp.is_null()).then(|| icp.clone()), None, None).await
}
pub async fn save_setup(db: &PgPool, ws: &str, setup: Map<String, Value>) -> Result<Value> {
    save(db, ws, None, None, Some(setup)).await
}

/// Ticked as connected in setup (Node's `connectedSource` is never wired, so this is the only answer).
pub async fn is_connected(db: &PgPool, ws: &str, app: &str) -> Result<bool> {
    Ok(crate::toolkit::js::truthy(
        &get_settings(db, ws).await?["connections"][app],
    ))
}
/// Claude or ChatGPT ticked, or someone in the company added their own API key that still works (a key marked
/// "Stopped working", e.g. out of credit, doesn't count).
pub async fn writer_connected(db: &PgPool, ws: &str) -> Result<bool> {
    Ok(is_connected(db, ws, "claude").await?
        || is_connected(db, ws, "chatgpt").await?
        || crate::b::ai::company_has_key(db, ws).await)
}

/// Connecting a tool puts back to work everything that was on hold for it.
pub async fn set_connection(db: &PgPool, ws: &str, app: &str, on: bool) -> Result<Value> {
    let mut c = Map::new();
    c.insert(app.into(), json!(on));
    save(db, ws, None, Some(c), None).await?;
    if !on {
        return Ok(json!({ "resumed": 0 }));
    }
    let tables: Vec<String> = sqlx::query_scalar(
        "select distinct c.table_id::text from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'on_hold'",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let mut resumed = 0;
    for t in tables {
        if gtm_engine::report::perform_action(db, &t, "resume", "ui")
            .await
            .is_ok()
        {
            resumed += 1;
        }
    }
    Ok(json!({ "resumed": resumed }))
}

// ---- Lists: customers and do-not-contact. Cold plays never reach either. ------------------------------------------
pub async fn excluded_domains(db: &PgPool, ws: &str) -> Result<HashSet<String>> {
    Ok(crate::plays::engine::excluded(db, ws).await?)
}

pub async fn add_do_not_contact(db: &PgPool, ws: &str, entries: &[Value]) -> Result<i64> {
    let mut n = 0;
    for e in entries {
        let raw = crate::toolkit::js::trim(&s(e)).to_lowercase();
        if raw.is_empty() {
            continue;
        }
        if raw.contains('@') {
            let f = json!({ "email": raw, "dnc": "yes" });
            upsert_record(db, ws, "person", &raw, None, &obj(&f)).await?;
        } else {
            let f = json!({ "domain": raw, "dnc": "yes" });
            upsert_record(db, ws, "company", &raw, None, &obj(&f)).await?;
        }
        n += 1;
    }
    Ok(n)
}

/// Column names as Node reads an upload: trimmed, lower case, runs of other characters as `_`.
pub(crate) fn norm_keys(r: &Value) -> Map<String, Value> {
    let re = regex::Regex::new("[^a-z0-9]+").expect("re");
    obj(r)
        .into_iter()
        .map(|(k, v)| {
            (
                re.replace_all(&crate::toolkit::js::trim(&k).to_lowercase(), "_")
                    .into_owned(),
                v,
            )
        })
        .collect()
}
/// `a ?? b ?? …`: the first that isn't missing or null.
pub(crate) fn first<'a>(r: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|k| r.get(*k).filter(|v| !v.is_null()))
}
/// "https://www.acme.com/x" → "acme.com".
pub(crate) fn bare_domain(d: &str) -> String {
    let d = d
        .strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(d);
    let d = d.strip_prefix("www.").unwrap_or(d);
    d.split('/').next().unwrap_or("").to_lowercase()
}

/// Customers (and their contacts) from an upload or the CRM; excluded from cold plays, watched by champion plays.
pub async fn import_customers(db: &PgPool, ws: &str, rows: &[Value]) -> Result<Value> {
    let (mut companies, mut people) = (0, 0);
    for r0 in rows {
        let r = norm_keys(r0);
        let email = s(r.get("email").unwrap_or(&Value::Null));
        let domain_src = first(&r, &["domain", "website", "company_website"])
            .map(s)
            .unwrap_or_else(|| email.split('@').nth(1).unwrap_or("").to_owned());
        let domain = bare_domain(&domain_src);
        if domain.is_empty() {
            continue;
        }
        let company = first(&r, &["company", "company_name"])
            .cloned()
            .unwrap_or_else(|| json!(domain.split('.').next().unwrap_or("")));
        let cname = s(&company);
        upsert_record(
            db,
            ws,
            "company",
            &domain,
            Some(&cname),
            &obj(&json!({ "company": company, "domain": domain, "customer": "yes" })),
        )
        .await?;
        companies += 1;
        let name = match first(&r, &["full_name", "name"]) {
            Some(v) => s(v),
            None => [r.get("first_name"), r.get("last_name")]
                .into_iter()
                .flatten()
                .filter(|v| crate::toolkit::js::truthy(v))
                .map(s)
                .collect::<Vec<_>>()
                .join(" "),
        };
        let has_email = r.get("email").is_some_and(crate::toolkit::js::truthy);
        if !name.is_empty() && has_email {
            let title = first(&r, &["title", "job_title"])
                .cloned()
                .unwrap_or(Value::Null);
            upsert_record(
                db,
                ws,
                "person",
                &email,
                Some(&name),
                &obj(&json!({ "full_name": name, "title": title, "company": company, "domain": domain, "email": email.to_lowercase(), "customer": "yes" })),
            )
            .await?;
            people += 1;
        }
    }
    ensure_list_segments(db, ws).await?;
    Ok(json!({ "companies": companies, "people": people }))
}

pub async fn ensure_list_segments(db: &PgPool, ws: &str) -> Result<()> {
    let have: HashSet<String> =
        sqlx::query_scalar("select name from segments where workspace_id::text = $1")
            .bind(ws)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();
    let f = json!([{ "field": "customer", "op": "is", "value": "yes" }]);
    if !have.contains("Customers") {
        create_segment(db, ws, "company", "Customers", &f).await?;
    }
    if !have.contains("Customer contacts") {
        create_segment(db, ws, "person", "Customer contacts", &f).await?;
    }
    Ok(())
}

// ---- Setup step 4: three plays to start with, each with why ------------------------------------------------------
pub async fn recommend_plays(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let st = get_settings(db, ws).await?;
    let count = |kind: &'static str| {
        sqlx::query_scalar::<_, i32>(
            "select count(*)::int from entities where workspace_id::text = $1 and kind = $2 and attrs->>'customer' = 'yes'",
        )
        .bind(ws)
        .bind(kind)
        .fetch_one(db)
    };
    let contacts = count("person").await?;
    let customers = count("company").await?;
    let who = match st["icp"]["industries"].as_array() {
        Some(a) => a.iter().map(s).collect::<Vec<_>>().join(" or "),
        None => "companies that fit".into(),
    };
    let mut out = vec![
        json!({ "template": "tam", "why": format!("Finds {who} that fit, and the right person at each, every week.") }),
        json!({ "template": "hiring", "why": format!("Reaches {who} the week they post a job that means they need you.") }),
    ];
    if contacts > 0 {
        out.push(json!({ "template": "champions", "why": format!("You have {contacts} customer contacts: when one moves to a new company, they're your warmest lead.") }));
    } else if customers > 0 {
        out.push(json!({ "template": "lookalikes", "why": format!("Finds companies like your {customers} customers.") }));
    } else {
        out.push(json!({ "template": "inbound", "why": "Scores every form fill and sends the good ones to your team in minutes." }));
    }
    Ok(out)
}

/// The answers a template still needs once the ICP is known, chosen from what's connected (no questions in setup).
pub async fn auto_answers(db: &PgPool, ws: &str, template: &str) -> Result<Map<String, Value>> {
    let c = get_settings(db, ws).await?["connections"].clone();
    let on = |k: &str| crate::toolkit::js::truthy(&c[k]);
    let send = if on("instantly") {
        "Instantly"
    } else {
        "Smartlead"
    };
    let slack = if on("slack") { "#sales" } else { "No Slack" };
    let crm = if on("hubspot") {
        "HubSpot"
    } else if on("salesforce") {
        "Salesforce"
    } else {
        "No CRM"
    };
    let v = match template {
        "tam" | "websites" => json!({ "send": send }),
        "lookalikes" => json!({ "send": send, "seeds": "Use my customers in Audiences" }),
        "personalised" => json!({ "segment": "Target accounts", "send": send }),
        "hiring" => {
            json!({ "roles": ["Growth or performance marketing"], "slack": slack, "send": send })
        }
        "funding_news" => json!({ "segment": "Target accounts", "slack": slack, "send": send }),
        "champions" => json!({ "segment": "Customer contacts", "slack": slack, "send": send }),
        "inbound" => json!({ "slack": slack, "crm": crm }),
        "precall" => json!({ "slack": if on("slack") { "#sales" } else { "DM the rep" } }),
        "crm_jobs" => {
            json!({ "segment": "All people in Audiences", "crm": if crm == "No CRM" { "Just Audiences" } else { crm } })
        }
        "scoring" => json!({ "segment": "Target accounts", "slack": slack }),
        _ => json!({}),
    };
    Ok(obj(&v))
}
