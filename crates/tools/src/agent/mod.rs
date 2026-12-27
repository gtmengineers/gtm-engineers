//! The build agent in the app's AI panel (Node `pipeline/agent/agent.ts`): interviews the person until the ICP is
//! specific, proposes a plan, then builds and runs it, calling our tools in a loop. It runs on the server's AI key
//! (`turn`); WRITER=mock uses a scripted stand-in (`scripted`) with the same tools and message format.
//! A play's panel (threads with a play) waits for the plays area (stage 5.3).

mod approved;
pub mod scripted;
pub mod turn;

use crate::{Actor, Ctx};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// The build agent's instructions (the app's `systemPrompt`): the table, its brief, and who it's for: No ICP, the
/// table's ICP (its values are the starting brief), or the saved ICPs to ask about.
pub fn system_prompt(
    table_id: &str,
    brief: &Value,
    icps: &[Value],
    table_icp: Option<&Value>,
) -> String {
    let brief = if brief.is_null() {
        json!({})
    } else {
        brief.clone()
    };
    let who = if brief["icp_id"] == "none" {
        "\nThis table has No ICP: work only from what the person says; do not borrow values from any saved ICP.".to_owned()
    } else if let Some(t) = table_icp {
        format!(
            "\nThis table is for the ICP \"{}\": {}. Use it as the brief's starting values (save them with set_brief, with icp_id \"{}\") and do not ask for them again; ask only about what is still missing or what the person changes.",
            t["name"].as_str().unwrap_or(""),
            t["fields"],
            t["id"].as_str().unwrap_or("")
        )
    } else if !icps.is_empty() {
        let list: Vec<Value> = icps
            .iter()
            .map(|i| {
                let mut o = serde_json::Map::new();
                o.insert("id".into(), i["id"].clone());
                o.insert("name".into(), i["name"].clone());
                if let Some(f) = i["fields"].as_object() {
                    o.extend(f.clone());
                }
                Value::Object(o)
            })
            .collect();
        format!(
            "\nSaved ICPs: {}. If it isn't clear which one this table is for, first ask_user which ICP, with each ICP's name as an option plus \"No ICP\"; then save icp_id with set_brief and start from that ICP's values without asking for them again.",
            Value::Array(list)
        )
    } else {
        String::new()
    };
    format!(
        "{}Current table_id: {table_id}\nCurrent brief: {}{who}",
        include_str!("prompt.txt"),
        brief
    )
}

/// The ICPs for a table's prompt: every active ICP, and the table's own when it was chosen (or the only one).
async fn prompt_icps(db: &PgPool, ws: &str, table: &str) -> (Vec<Value>, Option<Value>) {
    use gtm_areas::outbound::{icp_pick, icps};
    let all = icps::list_icps(db, ws, false).await.unwrap_or_default();
    let (icp, chosen) = icp_pick::table_icp(db, table)
        .await
        .unwrap_or((None, false));
    let pick = if chosen {
        icp
    } else if all.len() == 1 {
        all.first().cloned()
    } else {
        None
    };
    (all, pick)
}

/// The most a proposed plan costs (the app's `planPrice`): the search for its rows plus each column on every row
/// (conditions only make it less). Shown on the plan card before "Build it".
async fn plan_price(db: &PgPool, ws: &str, input: &Value) -> Option<Value> {
    let found = approved::plan_rows(
        &json!({ "search": { "limit": input["search"]["limit"] } }),
        0,
    );
    // The rows written on the plan when it was shown (older plans: the search's own).
    let rows = input["rows"].as_i64().unwrap_or(found);
    let roles = input["search"]["hiring_roles"]
        .as_array()
        .map_or(0, Vec::len);
    let op = |id: &str| {
        gtm_engine::registry::get_operation(id)
            .map(|o| o.usd)
            .unwrap_or(0.)
    };
    let mut usd = if input["rows"].is_i64() && !input["search"].is_object() {
        0.
    } else if roles > 0 {
        op("companies.hiring")
            * gtm_areas::outbound::search_into::hiring_searches(
                roles,
                &input["search"]["countries"],
            ) as f64
    } else {
        op("company.search") * (found as f64 / 25.)
    };
    let cu = gtm_areas::outbound::tbl::credit_usd();
    for c in input["columns"].as_array().into_iter().flatten() {
        let config = if c["config"].is_object() {
            c["config"].clone()
        } else {
            json!({})
        };
        if let Ok(e) = gtm_areas::outbound::columns::estimate(
            db,
            ws,
            c["kind"].as_str().unwrap_or(""),
            &config,
            rows,
        )
        .await
        {
            usd += e["up"].as_f64().unwrap_or(0.) * cu;
        }
    }
    Some(json!({ "usd": usd, "rows": rows }))
}

pub async fn create_thread(
    db: &PgPool,
    workspace: &str,
    table: &str,
) -> Result<String, sqlx::Error> {
    let id: String = sqlx::query_scalar("insert into agent_threads (workspace_id, table_id) values ($1::uuid, $2::uuid) returning id::text")
        .bind(workspace)
        .bind(table)
        .fetch_one(db)
        .await?;
    let hi = json!([{ "type": "text", "text": "Tell me who you want to reach. I will ask about anything unclear, show you a plan, then build the table." }]);
    append(db, &id, "assistant", &hi).await?;
    Ok(id)
}

async fn load(db: &PgPool, thread: &str) -> Result<Vec<(i64, String, Value)>, sqlx::Error> {
    let rows = sqlx::query(
        "select id, role, content from agent_messages where thread_id = $1::uuid order by id",
    )
    .bind(thread)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get::<i64, _>("id"), r.get("role"), r.get("content")))
        .collect())
}

async fn append(db: &PgPool, thread: &str, role: &str, content: &Value) -> Result<(), sqlx::Error> {
    sqlx::query("insert into agent_messages (thread_id, role, content) values ($1::uuid, $2, $3)")
        .bind(thread)
        .bind(role)
        .bind(content)
        .execute(db)
        .await?;
    Ok(())
}

/// What the person sent: a message, an answer to a question, or a yes/no on the plan.
pub enum Input {
    Text(String),
    Answer(String),
    Approve {
        approve: bool,
        feedback: Option<String>,
    },
}

pub enum Writer<'a> {
    Mock,
    Api(&'a gtm_ai::Client),
    /// No AI key on the server.
    Off,
}

pub async fn send(
    db: &PgPool,
    writer: &Writer<'_>,
    thread: &str,
    input: Input,
    max_steps: usize,
) -> Result<Value, sqlx::Error> {
    let t = sqlx::query("select workspace_id::text as ws, table_id::text as tb, play_id::text as pl, pending from agent_threads where id = $1::uuid")
        .bind(thread)
        .fetch_one(db)
        .await?;
    let ws: String = t.get("ws");
    let table: Option<String> = t.get("tb");
    let pending: Option<Value> = t.get("pending");
    if t.get::<Option<String>, _>("pl").is_some() {
        append(db, thread, "assistant", &json!([{ "type": "text", "text": "Setting up plays here isn't ready yet. Nothing has run." }])).await?;
        return view(db, thread).await;
    }
    if let Some(p) = pending {
        let result = match &input {
            Input::Answer(a) | Input::Text(a) => json!({ "answer": a }),
            Input::Approve { approve, feedback } => {
                json!({ "approved": approve, "feedback": feedback })
            }
        };
        let mut blocks = p
            .get("partial")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        blocks.push(json!({ "type": "tool_result", "tool_use_id": p["tool_use_id"], "content": result.to_string() }));
        append(db, thread, "user", &Value::Array(blocks)).await?;
        sqlx::query("update agent_threads set pending = null, status = 'idle' where id = $1::uuid")
            .bind(thread)
            .execute(db)
            .await?;
    } else {
        let text = match &input {
            Input::Text(t) => t.clone(),
            Input::Answer(a) => json!({ "answer": a }).to_string(),
            Input::Approve { approve, feedback } => {
                json!({ "approve": approve, "feedback": feedback }).to_string()
            }
        };
        append(
            db,
            thread,
            "user",
            &json!([{ "type": "text", "text": text }]),
        )
        .await?;
    }
    let table = table.unwrap_or_default();
    let ctx = Ctx {
        db,
        workspace_id: ws,
        actor: Actor::Agent,
        builder: false,
        who: None,
    };
    for _ in 0..max_steps {
        let history: Vec<(String, Value)> = load(db, thread)
            .await?
            .into_iter()
            .map(|(_, r, c)| (r, c))
            .collect();
        let brief: Value = sqlx::query_scalar(
            "select coalesce(brief, '{}'::jsonb) from tables where id::text = $1",
        )
        .bind(&table)
        .fetch_optional(db)
        .await?
        .unwrap_or_else(|| json!({}));
        let mut content: Vec<Value> = match writer {
            Writer::Mock => scripted::turn(&history, &brief, &table),
            Writer::Off => {
                let t = "Writing is off: connect your AI in Settings › Your AI. Nothing has run.";
                append(
                    db,
                    thread,
                    "assistant",
                    &json!([{ "type": "text", "text": t }]),
                )
                .await?;
                break;
            }
            Writer::Api(c) => {
                let (icps, picked) = prompt_icps(db, &ctx.workspace_id, &table).await;
                let system = system_prompt(&table, &brief, &icps, picked.as_ref());
                match turn::api_turn(c, &history, &system).await {
                    Ok(b) => b,
                    Err(e) => {
                        let t = format!(
                            "Something went wrong: {}",
                            e.to_string().chars().take(200).collect::<String>()
                        );
                        append(
                            db,
                            thread,
                            "assistant",
                            &json!([{ "type": "text", "text": t }]),
                        )
                        .await?;
                        break;
                    }
                }
            }
        };
        // The rows a plan is for go on the plan itself: its price and the person's yes are for that number.
        if content.iter().any(|b| b["name"] == "propose_plan") {
            let n: i64 = sqlx::query_scalar("select count(*) from rows where table_id::text = $1")
                .bind(&table)
                .fetch_one(db)
                .await?;
            for b in content.iter_mut().filter(|b| b["name"] == "propose_plan") {
                if b["input"].is_object() {
                    b["input"]["rows"] = json!(approved::plan_rows(&b["input"], n));
                }
            }
        }
        append(db, thread, "assistant", &Value::Array(content.clone())).await?;
        let uses: Vec<&Value> = content.iter().filter(|b| b["type"] == "tool_use").collect();
        if uses.is_empty() {
            break;
        }
        let mut results = vec![];
        // A question or a plan in this answer comes first: only reading and the brief go ahead beside it.
        let is_ask = |u: &Value| {
            crate::tool(u["name"].as_str().unwrap_or("")).is_some_and(|t| t.interactive)
        };
        let interactive: Option<&Value> = uses.iter().copied().find(|u| is_ask(u));
        // What's been done so far, this answer's calls included: what the person's yes still covers.
        let mut done = history;
        done.push(("assistant".into(), Value::Array(content.clone())));
        for u in uses {
            let name = u["name"].as_str().unwrap_or("");
            if interactive.is_some_and(|i| i["id"] == u["id"]) {
                continue;
            }
            let ran = if interactive.is_some()
                && name != "set_brief"
                && crate::writes_something(name)
            {
                Err("Not run: the person is being asked first. Do it after their answer.".into())
            } else if let Err(no) =
                approved::check(db, &ctx.workspace_id, &done, name, &u["input"]).await
            {
                Err(no)
            } else {
                crate::run(name, &u["input"], &ctx).await
            };
            results.push(match ran {
                Ok(out) => json!({ "type": "tool_result", "tool_use_id": u["id"], "content": out.to_string() }),
                Err(e) => json!({ "type": "tool_result", "tool_use_id": u["id"], "content": json!({ "error": e }).to_string(), "is_error": true }),
            });
            done.push(("user".into(), json!([results.last()])));
        }
        if let Some(i) = interactive {
            let status = if i["name"] == "propose_plan" {
                "waiting_approval"
            } else {
                "waiting_user"
            };
            let pending = json!({ "tool_use_id": i["id"], "name": i["name"], "input": i["input"], "partial": results });
            sqlx::query("update agent_threads set pending = $2, status = $3 where id = $1::uuid")
                .bind(thread)
                .bind(&pending)
                .bind(status)
                .execute(db)
                .await?;
            break;
        }
        append(db, thread, "user", &Value::Array(results)).await?;
    }
    view(db, thread).await
}

fn activity(name: &str, input: &Value) -> String {
    match name {
        "set_brief" => {
            let keys: Vec<&str> = input["brief"]
                .as_object()
                .map(|o| o.keys().map(String::as_str).collect())
                .unwrap_or_default();
            format!("Updated brief: {}", keys.join(", "))
        }
        "add_column" => {
            let c = &input["column"];
            format!(
                "Added column {}",
                c["name"]
                    .as_str()
                    .or_else(|| c["key"].as_str())
                    .unwrap_or("undefined")
            )
        }
        "search_companies" => "Searching for companies".into(),
        "set_play_inputs" => "Saved your answer".into(),
        "test_play" => "Testing the play on 10 records".into(),
        "update_play_steps" => "Updated the play's steps".into(),
        "run_columns" => format!(
            "Running {} columns",
            input["column_keys"].as_array().map_or(0, Vec::len)
        ),
        other => other.replace('_', " "),
    }
}

/// What the panel shows: text, questions with their answers, the plan card, and short activity lines.
pub async fn view(db: &PgPool, thread: &str) -> Result<Value, sqlx::Error> {
    let t = sqlx::query("select id::text as id, table_id::text as tb, workspace_id::text as ws, status, pending from agent_threads where id = $1::uuid")
        .bind(thread)
        .fetch_one(db)
        .await?;
    let ws: String = t.get("ws");
    let mut items = vec![];
    let mut names: std::collections::HashMap<String, (String, Value)> = Default::default();
    for (mid, role, content) in load(db, thread).await? {
        for b in content.as_array().into_iter().flatten() {
            match b["type"].as_str() {
                Some("text") => {
                    if b["text"].as_str().is_some_and(|x| !x.trim().is_empty()) {
                        items.push(json!({ "kind": if role == "user" { "user" } else { "assistant" }, "text": b["text"] }));
                    }
                }
                Some("report") => items.push(json!({ "kind": "report", "text": b["text"], "actions": b["actions"], "lines": if b["lines"].is_null() { json!([]) } else { b["lines"].clone() }, "table_id": b["table_id"], "test": b["test"].as_bool().unwrap_or(false), "id": mid.to_string() })),
                Some("tool_use") => {
                    let name = b["name"].as_str().unwrap_or("").to_owned();
                    names.insert(b["id"].as_str().unwrap_or("").to_owned(), (name.clone(), b["input"].clone()));
                    if name == "ask_user" {
                        let mut q = json!({ "kind": "question", "id": b["id"] });
                        if let (Some(o), Some(i)) = (q.as_object_mut(), b["input"].as_object()) {
                            o.extend(i.clone());
                        }
                        items.push(q);
                    } else if name == "propose_plan" {
                        // The plan card shows names and kinds only; configs can carry internal limits.
                        let cols: Vec<Value> = b["input"]["columns"].as_array().into_iter().flatten()
                            .map(|c| json!({ "key": c["key"], "name": c["name"], "kind": c["kind"], "op": c["config"]["op"] }))
                            .collect();
                        let estimate = plan_price(db, &ws, &b["input"]).await;
                        items.push(json!({ "kind": "plan", "estimate": estimate, "id": b["id"], "summary": b["input"]["summary"], "estimate_note": b["input"]["estimate_note"], "columns": cols }));
                    } else {
                        items.push(json!({ "kind": "activity", "text": activity(&name, &b["input"]) }));
                    }
                }
                Some("tool_result") => {
                    let tu = names.get(b["tool_use_id"].as_str().unwrap_or(""));
                    let parsed: Value = b["content"].as_str().and_then(|c| serde_json::from_str(c).ok()).unwrap_or(Value::Null);
                    let name = tu.map_or("", |(n, _)| n.as_str());
                    if name == "ask_user" && !parsed["answer"].is_null() {
                        let a = match &parsed["answer"] {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        items.push(json!({ "kind": "user", "text": a }));
                    }
                    if name == "propose_plan" && !parsed.is_null() {
                        let text = if parsed["approved"].as_bool() == Some(true) {
                            "Approved.".to_owned()
                        } else {
                            format!("Change it: {}", parsed["feedback"].as_str().unwrap_or(""))
                        };
                        items.push(json!({ "kind": "user", "text": text }));
                    }
                    if b["is_error"] == true && !parsed["error"].is_null() {
                        items.push(json!({ "kind": "activity", "text": format!("Error: {}", parsed["error"].as_str().unwrap_or("")), "error": true }));
                    }
                    if name == "search_companies" && !parsed["found"].is_null() {
                        items.push(json!({ "kind": "activity", "text": format!("Found {} companies, added {}", parsed["found"], parsed["added"]) }));
                    }
                    if name == "run_columns" && !parsed["run_id"].is_null() {
                        items.push(json!({ "kind": "activity", "text": format!("Run started on {} cells", parsed["cells"]), "run_id": parsed["run_id"] }));
                    }
                }
                _ => {}
            }
        }
    }
    let pending: Option<Value> = t.get("pending");
    Ok(
        json!({ "id": t.get::<String, _>("id"), "table_id": t.get::<Option<String>, _>("tb"), "status": t.get::<String, _>("status"),
               "pending": pending.map(|p| json!({ "name": p["name"], "input": p["input"] })), "items": items }),
    )
}
