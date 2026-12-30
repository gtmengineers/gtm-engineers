//! CRM history into the warehouse (Node `app/api/connections/crm` on Nango). Nango is gone: a CRM connects
//! through the company's Composio key like any other tool (the `connections` row), and its warehouse source
//! (`wh.sources`) turns on once that connection is active, with the tool key as its connection.

use super::{Conns, Fail, wh};
use serde_json::{Map, Value, json};

/// Warehouse source → (our tool key, the CRM object that counts as an account).
pub const CRMS: [(&str, &str, &str); 3] = [
    ("hubspot", "hubspot", "company"),
    ("zoho_crm", "zoho-crm", "account"),
    ("salesforce", "salesforce", "account"),
];

pub fn tool_for(source: &str) -> Option<&'static str> {
    CRMS.iter()
        .find(|(s, _, _)| *s == source)
        .map(|(_, t, _)| *t)
}

type SourceRow = (
    String,
    String,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
);

async fn rows(c: &Conns, company: &str) -> Result<Vec<SourceRow>, sqlx::Error> {
    let sources: Vec<&str> = CRMS.iter().map(|(s, _, _)| *s).collect();
    sqlx::query_as(&format!(
        "select source, status, enabled, {}, last_error, connection from wh.sources where company_id::text = $1 and source = any($2)",
        crate::social::iso("last_sync_at")
    ))
    .bind(company)
    .bind(&sources)
    .fetch_all(&c.db)
    .await
}

/// Turn on the source of every CRM whose connection is active (Node `refreshNango`, the safety net when no
/// webhook reached us). How many.
pub async fn adopt(c: &Conns, company: &str) -> Result<usize, sqlx::Error> {
    let tools: Vec<&str> = CRMS.iter().map(|(_, t, _)| *t).collect();
    let on: Vec<String> = sqlx::query_scalar(
        "select tool_key from connections where company_id::text = $1 and tool_key = any($2) and status = 'active'",
    )
    .bind(company)
    .bind(&tools)
    .fetch_all(&c.db)
    .await?;
    for (source, tool, _) in CRMS.iter().filter(|(_, t, _)| on.iter().any(|x| x == t)) {
        wh::enable_source(&c.db, company, source, Some(tool)).await?;
    }
    Ok(on.len())
}

/// GET: each CRM's warehouse state (`waiting`: the sign-in may have just finished, so ask Composio once).
pub async fn get(c: &Conns, company: &str, waiting: bool) -> Result<Value, sqlx::Error> {
    let ready = c.ready(company).await;
    let mut list = rows(c, company).await?;
    if waiting && !list.iter().any(|r| r.2) && ready {
        let _ = c.service().refresh(company).await;
        if let Err(e) = adopt(c, company).await {
            eprintln!("crm adopt: {e}");
        }
        list = rows(c, company).await?;
    }
    let mut out = Map::new();
    for (source, status, enabled, at, error, connection) in list {
        let object = CRMS
            .iter()
            .find(|(s, _, _)| *s == source)
            .map_or("account", |x| x.2);
        let (accounts, deals): (i32, i32) = sqlx::query_as(
            "select (select count(*)::int from wh.raw where company_id::text = $1 and source = $2 and object = $3),
                    (select count(*)::int from wh.deals where company_id::text = $1 and source = $2)",
        )
        .bind(company)
        .bind(&source)
        .bind(object)
        .fetch_one(&c.db)
        .await?;
        out.insert(
            source,
            json!({ "status": status, "enabled": enabled, "at": at, "error": error, "accounts": accounts, "deals": deals, "connected": connection.is_some() }),
        );
    }
    Ok(json!({ "ready": ready, "crms": out }))
}

/// The answer for a POST: (status, body).
pub type Reply = (u16, Value);

/// POST {source, action: connect | pause | resume | disconnect}. The caller checks owners/admins first.
pub async fn post(
    c: &Conns,
    company: &str,
    user: &str,
    source: &str,
    action: &str,
) -> Result<Reply, Fail> {
    let Some(tool) = tool_for(source) else {
        return Ok((400, json!({ "error": "Unknown tool" })));
    };
    if action == "connect" {
        return Ok(match c.service().connect(company, tool, user).await {
            Ok(url) => (200, json!({ "url": url })),
            Err(e) => {
                let f: Fail = e.into();
                let status = if f.code == "refused" { 502 } else { 409 };
                (status, json!({ "error": f.message }))
            }
        });
    }
    let connection: Option<Option<String>> = sqlx::query_scalar(
        "select connection from wh.sources where company_id::text = $1 and source = $2",
    )
    .bind(company)
    .bind(source)
    .fetch_optional(&c.db)
    .await?;
    let Some(Some(connection)) = connection else {
        return Ok((409, json!({ "error": "Not connected" })));
    };
    match action {
        "pause" => wh::disable_source(&c.db, company, source).await?,
        "resume" => wh::enable_source(&c.db, company, source, Some(&connection)).await?,
        "disconnect" => {
            if let Err(e) = c.service().disconnect(company, tool).await {
                eprintln!("crm disconnect: {e:?}");
                return Ok((502, json!({ "error": "Couldn't disconnect · try again" })));
            }
            wh::disable_source(&c.db, company, source).await?;
        }
        _ => return Ok((400, json!({ "error": "Unknown action" }))),
    }
    Ok((200, json!({ "ok": true })))
}
