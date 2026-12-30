//! Tools a company added itself (table `added_tools`, migration 0085): where each one is, which agents may use it,
//! its cached tool list with read/change labels, and the log of every call (`added_tool_calls`). Keys and headers are
//! sealed in `client_secrets` as `mcp:<id>` (the way every pasted key is kept, [`crate::keys::secrets`]) and never
//! leave the server: [`view`] shows header names only.

use crate::mcp::{Kind, ToolInfo, Transport};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

#[derive(Clone, Debug)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub url: Option<String>,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub preset: Option<String>,
    pub agents: Vec<String>,
    pub tools: Vec<Value>,
    pub status: String,
    pub last_error: Option<String>,
    pub checked_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// What's kept sealed: headers sent to a remote server, environment for a local command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Secret {
    pub headers: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
}

fn secret_name(id: &str) -> String {
    format!("mcp:{id}")
}
fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p[0].as_str()?.to_owned(), p[1].as_str()?.to_owned())))
        .collect()
}

pub async fn secret(db: &PgPool, company: &str, id: &str) -> Result<Secret, sqlx::Error> {
    let raw = crate::keys::secrets::get(db, company, &secret_name(id)).await?;
    let v: Value = raw
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or(Value::Null);
    Ok(Secret {
        headers: pairs(&v["headers"]),
        env: pairs(&v["env"]),
    })
}
pub async fn put_secret(
    db: &PgPool,
    company: &str,
    id: &str,
    s: &Secret,
) -> Result<(), sqlx::Error> {
    if s.headers.is_empty() && s.env.is_empty() {
        return crate::keys::secrets::put(db, company, &secret_name(id), None).await;
    }
    let v = json!({ "headers": s.headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
                    "env": s.env.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>() });
    crate::keys::secrets::put(db, company, &secret_name(id), Some(&v.to_string())).await
}

/// A stored entry as it may be used: a read only when its server said so (`readOnly`) or a person set it. Lists saved
/// before 27 Dec have reads guessed from a tool's name: those ask first until the tool is tested again.
fn only_labelled(mut t: Value) -> Value {
    if t["auto"] == "read" && t["readOnly"] != json!(true) {
        t["auto"] = json!(Kind::Change.as_str());
        if t["flipped"] != json!(true) {
            t["kind"] = json!(Kind::Change.as_str());
        }
    }
    t
}
fn of_row(r: &sqlx::postgres::PgRow) -> Added {
    let args: Value = r.get("args");
    let tools: Value = r.get("tools");
    Added {
        id: r.get("id"),
        name: r.get("name"),
        transport: r.get("transport"),
        url: r.get("url"),
        command: r.get("command"),
        args: args
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect(),
        preset: r.get("preset"),
        agents: r.get("agents"),
        tools: tools
            .as_array()
            .into_iter()
            .flatten()
            .cloned()
            .map(only_labelled)
            .collect(),
        status: r.get("status"),
        last_error: r.get("last_error"),
        checked_at: r.get("checked_at"),
    }
}
const COLS: &str = "id::text as id, name, transport, url, command, args, preset, agents, tools, status, last_error, checked_at";

pub async fn list(db: &PgPool, company: &str) -> Result<Vec<Added>, sqlx::Error> {
    let rows = sqlx::query(&format!(
        "select {COLS} from added_tools where company_id = $1::uuid order by created_at"
    ))
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(rows.iter().map(of_row).collect())
}

pub async fn get(db: &PgPool, company: &str, id: &str) -> Result<Option<Added>, sqlx::Error> {
    let r = sqlx::query(&format!(
        "select {COLS} from added_tools where company_id = $1::uuid and id::text = $2"
    ))
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(r.as_ref().map(of_row))
}

/// How to reach it, keys included (server side only).
pub async fn transport(db: &PgPool, company: &str, a: &Added) -> Result<Transport, sqlx::Error> {
    if a.transport == "app" {
        let key = crate::keys::for_company(db, company).await.ok().flatten();
        return Ok(Transport::App(crate::apps::App {
            base: crate::composio::Client::base_from_env(),
            key: key.map(|k| k.value.clone()).unwrap_or_default(),
            company: company.to_owned(),
            toolkit: a.args.first().cloned().unwrap_or_default(),
            account: a.args.get(1).cloned().filter(|x| !x.is_empty()),
        }));
    }
    if a.preset.as_deref() == Some(crate::clarity::PRESET) {
        return Ok(Transport::Clarity(crate::clarity::Clarity {
            db: db.clone(),
            company: company.to_owned(),
        }));
    }
    let s = secret(db, company, &a.id).await?;
    Ok(if a.transport == "stdio" {
        Transport::Stdio {
            command: a.command.clone().unwrap_or_default(),
            args: a.args.clone(),
            env: s.env,
        }
    } else {
        Transport::Http {
            url: a.url.clone().unwrap_or_default(),
            headers: s.headers,
        }
    })
}

/// A new or changed tool's place. `id` None adds one. A name already used by another of the company's tools refuses.
pub struct Place<'a> {
    pub id: Option<&'a str>,
    pub name: &'a str,
    pub transport: &'a str,
    pub url: Option<&'a str>,
    pub command: Option<&'a str>,
    pub args: &'a [String],
    pub preset: Option<&'a str>,
    pub agents: &'a [String],
    pub by: Option<&'a str>,
}

pub async fn save(db: &PgPool, company: &str, p: &Place<'_>) -> Result<String, sqlx::Error> {
    let args = json!(p.args);
    if let Some(id) = p.id {
        let r: Option<String> = sqlx::query_scalar(
            "update added_tools set name = $3, transport = $4, url = $5, command = $6, args = $7, agents = $8
               where company_id = $1::uuid and id::text = $2 returning id::text",
        )
        .bind(company)
        .bind(id)
        .bind(p.name)
        .bind(p.transport)
        .bind(p.url)
        .bind(p.command)
        .bind(&args)
        .bind(p.agents)
        .fetch_optional(db)
        .await?;
        return r.ok_or(sqlx::Error::RowNotFound);
    }
    sqlx::query_scalar(
        "insert into added_tools (company_id, name, transport, url, command, args, preset, agents, created_by)
         values ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9::uuid) returning id::text",
    )
    .bind(company)
    .bind(p.name)
    .bind(p.transport)
    .bind(p.url)
    .bind(p.command)
    .bind(&args)
    .bind(p.preset)
    .bind(p.agents)
    .bind(p.by)
    .fetch_one(db)
    .await
}

/// One tool's stored entry.
pub fn tool_entry(t: &ToolInfo, kind: Kind, flipped: bool) -> Value {
    json!({ "name": t.name, "title": t.title, "description": t.description, "schema": t.schema,
            "kind": kind.as_str(), "auto": t.kind.as_str(), "flipped": flipped,
            "readOnly": t.kind == Kind::Read })
}

/// After a test: the tools found, keeping each label a person flipped.
pub async fn set_tools(
    db: &PgPool,
    company: &str,
    id: &str,
    found: &[ToolInfo],
) -> Result<(), sqlx::Error> {
    let old = get(db, company, id)
        .await?
        .map(|a| a.tools)
        .unwrap_or_default();
    let tools: Vec<Value> = found
        .iter()
        .map(|t| {
            let flip = old
                .iter()
                .find(|o| o["name"] == json!(t.name) && o["flipped"] == json!(true))
                .and_then(|o| o["kind"].as_str().and_then(Kind::parse));
            tool_entry(t, flip.unwrap_or(t.kind), flip.is_some())
        })
        .collect();
    sqlx::query("update added_tools set tools = $3, status = 'ok', last_error = null, checked_at = now() where company_id = $1::uuid and id::text = $2")
        .bind(company)
        .bind(id)
        .bind(Value::Array(tools))
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_failed(
    db: &PgPool,
    company: &str,
    id: &str,
    why: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("update added_tools set status = 'failed', last_error = $3, checked_at = now() where company_id = $1::uuid and id::text = $2")
        .bind(company)
        .bind(id)
        .bind(why)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_agents(
    db: &PgPool,
    company: &str,
    id: &str,
    agents: &[String],
) -> Result<bool, sqlx::Error> {
    let r = sqlx::query(
        "update added_tools set agents = $3 where company_id = $1::uuid and id::text = $2",
    )
    .bind(company)
    .bind(id)
    .bind(agents)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// Flip one tool's label (read ↔ change). False when there's no such tool.
pub async fn set_kind(
    db: &PgPool,
    company: &str,
    id: &str,
    tool: &str,
    kind: Kind,
) -> Result<bool, sqlx::Error> {
    let Some(a) = get(db, company, id).await? else {
        return Ok(false);
    };
    let mut found = false;
    let tools: Vec<Value> = a
        .tools
        .into_iter()
        .map(|mut t| {
            if t["name"] == json!(tool) {
                found = true;
                t["flipped"] = json!(t["auto"].as_str() != Some(kind.as_str()));
                t["kind"] = json!(kind.as_str());
            }
            t
        })
        .collect();
    if !found {
        return Ok(false);
    }
    sqlx::query("update added_tools set tools = $3 where company_id = $1::uuid and id::text = $2")
        .bind(company)
        .bind(id)
        .bind(Value::Array(tools))
        .execute(db)
        .await?;
    Ok(true)
}

pub async fn remove(db: &PgPool, company: &str, id: &str) -> Result<bool, sqlx::Error> {
    let r = sqlx::query("delete from added_tools where company_id = $1::uuid and id::text = $2")
        .bind(company)
        .bind(id)
        .execute(db)
        .await?;
    crate::keys::secrets::put(db, company, &secret_name(id), None).await?;
    Ok(r.rows_affected() > 0)
}

/// What the screen sees: no key, no header value, no environment value.
pub fn view(a: &Added, s: &Secret) -> Value {
    json!({
        "id": a.id, "name": a.name, "transport": a.transport, "url": a.url, "command": a.command, "args": a.args,
        "preset": a.preset, "agents": a.agents, "status": a.status, "error": a.last_error,
        "checkedAt": a.checked_at.map(|t| t.to_rfc3339()),
        "headers": s.headers.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        "env": s.env.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        "tools": a.tools.iter().map(|t| json!({ "name": t["name"], "title": t["title"], "description": t["description"],
            "kind": t["kind"], "auto": t["auto"], "flipped": t["flipped"] })).collect::<Vec<_>>(),
    })
}

/// The tools an agent may use now: (its server, the tool's entry), from servers that answered their last test.
pub async fn for_agent(
    db: &PgPool,
    company: &str,
    agent: &str,
) -> Result<Vec<(Added, Value)>, sqlx::Error> {
    let mut out = Vec::new();
    for a in list(db, company).await? {
        if a.status != "ok" || !a.agents.iter().any(|x| x == agent) {
            continue;
        }
        for t in a.tools.clone() {
            out.push((a.clone(), t));
        }
    }
    Ok(out)
}

// ---- the call log ------------------------------------------------------------------------------------------------

pub struct NewCall<'a> {
    pub tool_id: &'a str,
    pub server_name: &'a str,
    pub tool: &'a str,
    pub agent: &'a str,
    pub kind: Kind,
    pub args: &'a Value,
    pub state: &'a str,
    pub ask_id: Option<&'a str>,
    pub chat_id: Option<&'a str>,
    pub asked_by: Option<&'a str>,
}

pub async fn log_call(db: &PgPool, company: &str, c: &NewCall<'_>) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "insert into added_tool_calls (company_id, tool_id, server_name, tool, agent, kind, args, state, ask_id, chat_id, asked_by, started_at, expires_at)
         values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11::uuid, case when $8 = 'running' then now() end,
                 case when $8 = 'asked' then now() + interval '30 days' end) returning id::text",
    )
    .bind(company)
    .bind(c.tool_id)
    .bind(c.server_name)
    .bind(c.tool)
    .bind(c.agent)
    .bind(c.kind.as_str())
    .bind(c.args)
    .bind(c.state)
    .bind(c.ask_id)
    .bind(c.chat_id)
    .bind(c.asked_by)
    .fetch_one(db)
    .await
}

/// Close a call: done (with the start of its answer), failed (with why) or declined.
pub async fn finish_call(
    db: &PgPool,
    company: &str,
    id: &str,
    state: &str,
    result: Option<&str>,
    error: Option<&str>,
    decided_by: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update added_tool_calls set state = $3, result = $4, error = $5, decided_by = coalesce($6::uuid, decided_by),
           done_at = case when $3 in ('done', 'failed', 'declined', 'unknown') then now() else done_at end
         where company_id = $1::uuid and id::text = $2",
    )
    .bind(company)
    .bind(id)
    .bind(state)
    .bind(result.map(|r| crate::mcp::cut(r, 2000)))
    .bind(error)
    .bind(decided_by)
    .execute(db)
    .await?;
    Ok(())
}

/// Take an asked call to running, once (two clicks on Approve run it once). Its details, or None (decided, or its
/// card expired: a yes after its time is refused, as for built-in cards).
pub async fn claim_call(
    db: &PgPool,
    company: &str,
    id: &str,
    by: Option<&str>,
) -> Result<Option<Value>, sqlx::Error> {
    let mut c = db.acquire().await?;
    claim_call_in(&mut c, company, id, by).await
}

/// `claim_call` inside the caller's transaction: a plan step's yes is checked and claimed in one transaction while it
/// holds the plan's row, and runs only after that commits.
pub async fn claim_call_in(
    c: &mut sqlx::PgConnection,
    company: &str,
    id: &str,
    by: Option<&str>,
) -> Result<Option<Value>, sqlx::Error> {
    let r = sqlx::query(
        "update added_tool_calls set state = 'running', started_at = now(), decided_by = $3::uuid
          where company_id = $1::uuid and id::text = $2 and state = 'asked' and (expires_at is null or expires_at > now())
         returning tool_id::text as tool_id, server_name, tool, agent, kind, args, ask_id, chat_id",
    )
    .bind(company)
    .bind(id)
    .bind(by)
    .fetch_optional(&mut *c)
    .await?;
    Ok(r.map(|r| {
        json!({ "toolId": r.get::<Option<String>, _>("tool_id"), "server": r.get::<String, _>("server_name"),
                "tool": r.get::<String, _>("tool"), "agent": r.get::<String, _>("agent"), "kind": r.get::<String, _>("kind"),
                "args": r.get::<Value, _>("args"), "askId": r.get::<Option<String>, _>("ask_id"), "chatId": r.get::<Option<String>, _>("chat_id") })
    }))
}

pub async fn call_state(
    db: &PgPool,
    company: &str,
    id: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select case when state = 'asked' and expires_at <= now() then 'expired' else state end
           from added_tool_calls where company_id = $1::uuid and id::text = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The latest calls, for the screen (no arguments' secrets are ever in them: arguments come from the chat).
pub async fn recent_calls(db: &PgPool, company: &str, n: i64) -> Result<Vec<Value>, sqlx::Error> {
    let rows = sqlx::query(
        "select id::text as id, server_name, tool, agent, kind, state, error, created_at from added_tool_calls
          where company_id = $1::uuid order by created_at desc limit $2",
    )
    .bind(company)
    .bind(n)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({ "id": r.get::<String, _>("id"), "server": r.get::<String, _>("server_name"), "tool": r.get::<String, _>("tool"),
                    "agent": r.get::<String, _>("agent"), "kind": r.get::<String, _>("kind"), "state": r.get::<String, _>("state"),
                    "error": r.get::<Option<String>, _>("error"),
                    "at": r.get::<chrono::DateTime<chrono::Utc>, _>("created_at").to_rfc3339() })
        })
        .collect())
}
