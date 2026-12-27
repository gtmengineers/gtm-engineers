//! gtm-mcp: the MCP server an AI coding tool (Claude Code, Codex, Cursor…) drives (stage 4.4; Node `pipeline/mcp.ts`).
//! Plain JSON-RPC 2.0, one message in, at most one out, used by both transports: stdio (`gtm-mcp`) and the
//! stateless remote HTTP route (`/api/mcp` in the server). Three ways it runs, as in Node:
//! - from the in-app AI panel (`thread`): every call is logged to that thread, and `ask_user` / `propose_plan` put the
//!   question in the panel and end the AI's turn;
//! - added to a builder's own AI (no thread, no outside caller): it also gets the play-building tools;
//! - an outside AI over the remote route (`outside`): read-only keys don't see or run tools that change things, and
//!   every call is written to the audit log.

pub mod access;

use gtm_tools::{Actor, Ctx};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Instant;

/// The newest protocol the app's MCP SDK speaks; an older one a client asks for is answered in kind.
pub const PROTOCOL: &str = "2025-11-25";
const KNOWN_PROTOCOLS: &[&str] = &[
    "2024-10-07",
    "2024-11-05",
    "2025-03-26",
    "2025-06-18",
    "2025-11-25",
];

/// An outside AI over the remote route: what its key or sign-in allows, and who to write in the audit log.
#[derive(Debug, Clone)]
pub struct Outside {
    pub scopes: Vec<String>,
    pub actor: String,
    pub via: String,
    /// The person behind it, as a member now: every call checks their level on the tool's agent. None for a caller
    /// with no person, which keeps the scope check only.
    pub member: Option<access::Who>,
}

pub struct Server {
    pub db: PgPool,
    pub workspace_id: String,
    pub thread: Option<String>,
    pub outside: Option<Outside>,
    /// The server's own tools (company, Search, Social, Newsletter, ABM, PR, review); None runs only this crate's.
    pub host: Option<std::sync::Arc<dyn gtm_tools::Host>>,
}

fn ok(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn fail(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text(t: String, is_error: bool) -> Value {
    let mut v = json!({ "content": [{ "type": "text", "text": t }] });
    if is_error {
        v["isError"] = json!(true);
    }
    v
}

fn tool_id() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!(
        "toolu_cli_{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}

impl Server {
    fn builder(&self) -> bool {
        self.thread.is_none() && self.outside.is_none()
    }

    fn can_write(&self) -> bool {
        self.outside
            .as_ref()
            .is_none_or(|o| o.scopes.iter().any(|s| s == "draft"))
    }

    /// The tools this caller sees.
    pub fn visible(&self) -> impl Iterator<Item = &'static gtm_tools::Tool> + '_ {
        gtm_tools::TOOLS.iter().filter(move |t| {
            !(t.interactive && self.thread.is_none())
                && !(t.builder && !self.builder())
                && !(self.outside.is_some() && !t.reads && !self.can_write())
                && self.refusal(t).is_none()
        })
    }

    /// Why the person behind an outside caller may not use this tool (their level on its agent), if they may not.
    fn refusal(&self, t: &gtm_tools::Tool) -> Option<String> {
        let who = self.outside.as_ref()?.member.as_ref()?;
        access::tool_refusal(who, &t.name, !t.reads)
    }

    /// One JSON-RPC message (a request or a notification); `None` when nothing is sent back.
    pub async fn handle(&self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let Some(id) = id else {
            return None; // notifications (initialized, cancelled…) need no answer
        };
        Some(match method {
            "initialize" => {
                let asked = msg
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or(PROTOCOL);
                let version = if KNOWN_PROTOCOLS.contains(&asked) {
                    asked
                } else {
                    PROTOCOL
                };
                ok(
                    &id,
                    json!({ "protocolVersion": version, "capabilities": { "tools": { "listChanged": true } }, "serverInfo": { "name": "gtm-engineers", "version": "0.4.0" }, "instructions": gtm_tools::INSTRUCTIONS }),
                )
            }
            "ping" => ok(&id, json!({})),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .visible()
                    // Clients can let reads run without asking, and ask before anything that deletes.
                    .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": schema(&t.input),
                        "annotations": { "readOnlyHint": t.reads, "destructiveHint": t.destructive, "openWorldHint": false },
                        "execution": { "taskSupport": "forbidden" } }))
                    .collect();
                ok(&id, json!({ "tools": tools }))
            }
            "tools/call" => {
                let name = msg
                    .pointer("/params/name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let args = msg
                    .pointer("/params/arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match self.visible().find(|t| t.name == name) {
                    Some(t) => ok(&id, self.call(t, &args).await),
                    None => fail(&id, -32602, &format!("Tool {name} not found")),
                }
            }
            "resources/list" => ok(&id, json!({ "resources": [] })),
            "prompts/list" => ok(&id, json!({ "prompts": [] })),
            _ => fail(&id, -32601, "Method not found"),
        })
    }

    async fn call(&self, t: &gtm_tools::Tool, args: &Value) -> Value {
        let id = tool_id();
        if let Some(th) = &self.thread {
            self.log(
                th,
                "assistant",
                json!([{ "type": "tool_use", "id": id, "name": t.name, "input": args }]),
            )
            .await;
            if t.interactive {
                let status = if t.name == "propose_plan" {
                    "waiting_approval"
                } else {
                    "waiting_user"
                };
                let pending =
                    json!({ "tool_use_id": id, "name": t.name, "input": args, "partial": [] });
                let _ = sqlx::query(
                    "update agent_threads set pending = $2, status = $3 where id::text = $1",
                )
                .bind(th)
                .bind(&pending)
                .bind(status)
                .execute(&self.db)
                .await;
                return text("Shown to the person. End your turn now without another tool call; their answer arrives as the next message.".into(), false);
            }
        }
        let t0 = Instant::now();
        let out = if !t.reads && !self.can_write() {
            Err("This key can only read. Ask an admin for a key that can make drafts.".to_owned())
        } else if let Some(no) = self.refusal(t) {
            Err(no)
        } else {
            let who = self.outside.as_ref().map(|o| {
                let via = o
                    .via
                    .strip_prefix("app:")
                    .or_else(|| o.via.strip_prefix("key:"))
                    .unwrap_or(&o.via);
                format!("{} ({via})", o.actor)
            });
            let ctx = Ctx {
                db: &self.db,
                workspace_id: self.workspace_id.clone(),
                actor: Actor::Mcp,
                builder: self.builder(),
                who,
            };
            gtm_tools::run_on(&t.name, args, &ctx, self.host.as_deref()).await
        };
        let ms = i64::try_from(t0.elapsed().as_millis()).unwrap_or(i64::MAX);
        if let Some(o) = &self.outside {
            self.audit(o, &t.name, args, out.as_ref().err().map(String::as_str), ms)
                .await;
        }
        match out {
            Ok(v) => {
                if let Some(th) = &self.thread {
                    self.log(th, "user", json!([{ "type": "tool_result", "tool_use_id": id, "content": v.to_string() }])).await;
                }
                text(serde_json::to_string_pretty(&v).unwrap_or_default(), false)
            }
            Err(e) => {
                if let Some(th) = &self.thread {
                    let content = json!({ "error": e }).to_string();
                    self.log(th, "user", json!([{ "type": "tool_result", "tool_use_id": id, "content": content, "is_error": true }])).await;
                }
                text(format!("Error: {e}"), true)
            }
        }
    }

    async fn log(&self, thread: &str, role: &str, content: Value) {
        let _ = sqlx::query(
            "insert into agent_messages (thread_id, role, content) values ($1::uuid, $2, $3)",
        )
        .bind(thread)
        .bind(role)
        .bind(content)
        .execute(&self.db)
        .await;
    }

    async fn audit(&self, o: &Outside, tool: &str, input: &Value, error: Option<&str>, ms: i64) {
        let input: String = input.to_string().chars().take(4000).collect();
        let error = error.map(|e| e.chars().take(500).collect::<String>());
        let _ = sqlx::query(
            "insert into action_audit (workspace_id, actor, via, tool, writes, ok, input, error, ms) values ($1::uuid,$2,$3,$4,$5,$6,$7::jsonb,$8,$9)",
        )
        .bind(&self.workspace_id)
        .bind(&o.actor)
        .bind(&o.via)
        .bind(tool)
        .bind(gtm_tools::writes_something(tool))
        .bind(error.is_none())
        .bind(input)
        .bind(error)
        .bind(ms)
        .execute(&self.db)
        .await;
    }
}

/// Node's SDK sends the object schema without `$schema`.
/// The input schema as the MCP SDK lists it (it writes zod schemas out as draft-07).
/// Where an id comes from, on every input that takes one (Node `PARAM_HELP`).
fn param_help(k: &str) -> Option<&'static str> {
    Some(match k {
        "table_id" => "A table's id, from list_tables or create_table",
        "play_id" => "A play's id, from list_plays or create_play",
        "run_id" => "A run's id, from run_columns, test_play, run_play or describe_play",
        "column_keys" => "Column keys, from describe_table",
        "key" => "A column or step key, from describe_table or describe_play",
        "row_ids" => "Row ids, from query_rows",
        "template" => "A template key, from list_play_templates",
        "ids" => "Ids from the matching list tool",
        "id" => "An id from the matching list tool",
        "research_id" => "From ad_research",
        "creative_id" => "From creatives_list",
        "idea_ids" => "Approved idea ids, from ad_ideas",
        "ad_set_id" => "From meta_ad_sets",
        "slug" => "A skill's slug, from skills_list",
        "name" => "A short name a person will recognise",
        "limit" => "How many to return at most",
        _ => return None,
    })
}

fn schema(s: &Value) -> Value {
    let mut s = s.clone();
    if let Some(props) = s.get_mut("properties").and_then(Value::as_object_mut) {
        for (k, v) in props.iter_mut() {
            if let (Some(o), Some(h)) = (v.as_object_mut(), param_help(k)) {
                o.entry("description").or_insert_with(|| Value::from(h));
            }
        }
    }
    if let Some(o) = s.as_object_mut() {
        o.insert(
            "$schema".into(),
            Value::from("http://json-schema.org/draft-07/schema#"),
        );
    }
    s
}
