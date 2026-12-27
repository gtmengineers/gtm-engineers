//! gtm-tools: the one tool registry used by the in-app agent, the MCP server and the CLI (stage 4.3; Node
//! `pipeline/engine/tools.ts`). Names, descriptions and input schemas come from Node's own definitions
//! (`contracts/tools.json`), so an AI sees exactly the same tools. A tool whose area isn't in Rust yet says so
//! instead of running; `ported()` lists the ones that run here.

mod ads;
pub mod agent;
mod builder;
mod meta;
mod plays;
pub mod skills;
mod tables;
pub mod warehouse;

use serde_json::Value;
use sqlx::PgPool;
use std::sync::LazyLock;

/// One tool as an AI sees it.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// Pauses the agent until the person answers (in-app thread only).
    pub interactive: bool,
    /// Play building, for a builder's own Claude Code (no thread, no outside key).
    pub builder: bool,
    /// Changes nothing.
    pub reads: bool,
    /// Deletes or throws work away: MCP clients ask before running it.
    #[serde(default)]
    pub destructive: bool,
    /// JSON Schema of the arguments.
    pub input: Value,
}

pub static TOOLS: LazyLock<Vec<Tool>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../contracts/tools.json"))
        .expect("contracts/tools.json")
});

pub fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

pub fn writes_something(name: &str) -> bool {
    !tool(name).is_some_and(|t| t.reads)
}

/// Who is calling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    Agent,
    Mcp,
    Ui,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Actor::Agent => "agent",
            Actor::Mcp => "mcp",
            Actor::Ui => "ui",
        }
    }
}

pub struct Ctx<'a> {
    pub db: &'a PgPool,
    pub workspace_id: String,
    pub actor: Actor,
    pub builder: bool,
    /// For an outside AI: "Ann (Claude Code)", written on what it makes.
    pub who: Option<String>,
}

/// The tools that run in Rust today.
pub fn ported() -> Vec<&'static str> {
    [
        &["status"][..],
        tables::NAMES,
        warehouse::NAMES,
        skills::NAMES,
        plays::NAMES,
        builder::NAMES,
        meta::NAMES,
        ads::NAMES,
    ]
    .concat()
}

/// What the server adds: the tools that need its own parts (Search's jobs and actions, the company's records), run for
/// the same caller. `None` when the tool isn't one of its.
pub type HostRun<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Option<Result<Value, String>>> + Send + 'a>>;
pub trait Host: Send + Sync {
    fn run<'a>(&'a self, name: &'a str, args: &'a Value, ctx: &'a Ctx<'a>) -> HostRun<'a>;
}

/// The instructions an AI is sent when it connects (the app's `INSTRUCTIONS`, contracts/mcp-instructions.txt).
pub const INSTRUCTIONS: &str = include_str!("../../../contracts/mcp-instructions.txt");

/// Run one tool. The error text is what the AI is shown (`Error: …`).
pub async fn run(name: &str, args: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    run_on(name, args, ctx, None).await
}

/// Run one tool, with the server's own tools when it gives them.
pub async fn run_on(
    name: &str,
    args: &Value,
    ctx: &Ctx<'_>,
    host: Option<&dyn Host>,
) -> Result<Value, String> {
    let Some(t) = tool(name) else {
        return Err(format!("Unknown tool: {name}"));
    };
    if t.builder && !ctx.builder {
        return Err("This tool is for building plays".into());
    }
    let args = if args.is_null() {
        Value::Object(Default::default())
    } else {
        args.clone()
    };
    if name == "status" {
        return status(ctx).await;
    }
    if let Some(out) = tables::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = warehouse::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = skills::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = plays::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = builder::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = meta::run(name, &args, ctx).await {
        return out;
    }
    if let Some(out) = ads::run(name, &args, ctx).await {
        return out;
    }
    if let Some(h) = host
        && let Some(out) = h.run(name, &args, ctx).await
    {
        return out;
    }
    Err(format!("{name} isn't available here yet"))
}

/// A link into the app, so an AI can say "open this to review" (Node `appLink`).
pub fn app_link(path: &str) -> String {
    let base = std::env::var("APP_URL")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|_| "http://localhost:3300".into());
    format!("{}{path}", base.trim_end_matches('/'))
}

/// Customers see dollars only: credit fields dropped from what a data tool returns (Node `noCredits`).
pub(crate) fn no_credits(x: Value) -> Value {
    match x {
        Value::Array(a) => Value::Array(a.into_iter().map(no_credits).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .filter(|(k, _)| !k.to_lowercase().contains("credit"))
                .collect(),
        ),
        x => x,
    }
}

/// "Needs your yes" on the person's Home: what the AI asks a person to approve (it can't approve itself).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn ask_yes(
    ctx: &Ctx<'_>,
    agent: &str,
    title: &str,
    href: &str,
    reference: &str,
    saw: &str,
    suggest: &str,
    if_yes: &str,
    if_no: &str,
) -> Result<Value, String> {
    let id = format!(
        "td_ai_{}{}",
        chrono::Utc::now().timestamp_millis(),
        &uuid::Uuid::new_v4().simple().to_string()[..6]
    );
    let reasoning = serde_json::json!({ "saw": saw, "matters": "Your AI can't approve this itself.", "suggest": suggest, "ifYes": if_yes, "ifNo": if_no, "source": ctx.who.clone().unwrap_or_else(|| "Your AI".into()) });
    let action = serde_json::json!({ "kind": "open", "args": { "href": href } });
    sqlx::query("insert into todo_cards (id, company_id, agent, kind, title, reasoning, action, source, ref) values ($1,$2,$3,'yes',$4,$5::jsonb,$6::jsonb,'ai',$7) on conflict do nothing")
        .bind(&id)
        .bind(&ctx.workspace_id)
        .bind(agent)
        .bind(title)
        .bind(&reasoning)
        .bind(&action)
        .bind(reference)
        .execute(ctx.db)
        .await
        .map_err(|e| engine_err(e.into()))?;
    Ok(
        serde_json::json!({ "waiting_on_person": true, "asked": title, "url": app_link(href), "home": app_link("/"),
        "next": "Tell the person it's on their Home; carry on once they've approved (check the status again later)." }),
    )
}

/// What the AI should know before it starts: who writes, what's connected, and the rules (Node `status` tool; no
/// wallet here).
async fn status(ctx: &Ctx<'_>) -> Result<Value, String> {
    let ai: Vec<(String, Option<String>)> = sqlx::query_as("select provider, plan from ai_connections where company_id::text = $1 and status = 'connected'")
        .bind(&ctx.workspace_id)
        .fetch_all(ctx.db)
        .await
        .unwrap_or_default();
    let tools: Vec<(String, String)> =
        sqlx::query_as("select tool_key, status from connections where company_id::text = $1")
            .bind(&ctx.workspace_id)
            .fetch_all(ctx.db)
            .await
            .unwrap_or_default();
    let own: Option<Value> = sqlx::query_scalar(
        "select connections from outbound_settings where workspace_id::text = $1",
    )
    .bind(&ctx.workspace_id)
    .fetch_optional(ctx.db)
    .await
    .ok()
    .flatten();
    let flags: Vec<String> = own
        .as_ref()
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter(|(_, v)| **v == Value::Bool(true) || v["connected"] == Value::Bool(true))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();
    let server_ai = std::env::var("AI_API_KEY").is_ok_and(|v| !v.is_empty())
        && std::env::var("AI_MODEL").is_ok_and(|v| !v.is_empty());
    let writer = if !ai.is_empty() {
        let via: Vec<String> = ai
            .iter()
            .map(|(p, plan)| match plan {
                Some(pl) if !pl.is_empty() => format!("{p} ({pl})"),
                _ => p.clone(),
            })
            .collect();
        serde_json::json!({ "connected": true, "via": via.join(", ") })
    } else if server_ai {
        serde_json::json!({ "connected": true, "via": "the server's AI key" })
    } else if flags.iter().any(|f| f == "claude") {
        serde_json::json!({ "connected": true, "via": "claude" })
    } else {
        serde_json::json!({ "connected": false, "fix": format!("Connect your AI in Settings › Your AI: {}", app_link("/settings")) })
    };
    let ok = |s: &str| s == "active" || s == "connected";
    let mut connected: Vec<String> = vec![];
    for k in tools
        .iter()
        .filter(|(_, s)| ok(s))
        .map(|(k, _)| k.clone())
        .chain(flags.iter().filter(|f| *f != "claude").cloned())
    {
        if !connected.contains(&k) {
            connected.push(k);
        }
    }
    let not_working: Vec<Value> = tools
        .iter()
        .filter(|(_, s)| !ok(s))
        .map(|(k, s)| serde_json::json!({ "tool": k, "status": s }))
        .collect();
    Ok(
        serde_json::json!({ "writer": writer, "connected": connected, "not_working": not_working, "wallet": null,
        "rules": "Plans and drafts wait for the person's review; nothing is published, sent or turned on by you. Ask before paid work unless they gave you a budget.",
        "home": app_link("/") }),
    )
}

pub(crate) fn engine_err(e: gtm_engine::Error) -> String {
    match e {
        gtm_engine::Error::Database(err) => {
            eprintln!("tool database error: {err}");
            "Something went wrong · try again".into()
        }
        other => other.to_string(),
    }
}
