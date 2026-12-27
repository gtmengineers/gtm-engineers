//! One agent turn on the server's AI (Node `agent/turn.ts`): stored blocks become Chat Completions messages, our tools
//! go along as functions, and the reply comes back as the same blocks the scripted agent writes.

use serde_json::{Value, json};

/// Every tool the client's agent may use (builder-only tools stay out).
pub fn tool_specs() -> Vec<Value> {
    crate::TOOLS
        .iter()
        .filter(|t| !t.builder)
        .map(|t| {
            let mut parameters = t.input.clone();
            if let Some(o) = parameters.as_object_mut() {
                o.remove("$schema");
            }
            json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": parameters } })
        })
        .collect()
}

fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Stored thread → messages. Every tool call gets an answer, even one the thread never stored.
pub fn to_messages(history: &[(String, Value)], system: &str) -> Vec<Value> {
    let mut out = vec![json!({ "role": "system", "content": system })];
    let mut open: Vec<String> = vec![];
    let close = |out: &mut Vec<Value>, open: &mut Vec<String>| {
        for id in open.drain(..) {
            out.push(json!({ "role": "tool", "tool_call_id": id, "content": json!({ "error": "No result" }).to_string() }));
        }
    };
    for (role, content) in history {
        let blocks = content.as_array().cloned().unwrap_or_default();
        if role == "assistant" {
            close(&mut out, &mut open);
            let text: Vec<String> = blocks
                .iter()
                .filter_map(|b| match b["type"].as_str() {
                    Some("text") => b["text"].as_str().map(str::to_owned),
                    Some("report") => {
                        Some(format!("[Run report] {}", b["text"].as_str().unwrap_or("")))
                    }
                    _ => None,
                })
                .filter(|s| !s.is_empty())
                .collect();
            let text = text.join("\n");
            let calls: Vec<Value> = blocks
                .iter()
                .filter(|b| b["type"] == "tool_use")
                .map(|b| {
                    let args = if b["input"].is_null() { "{}".to_owned() } else { b["input"].to_string() };
                    json!({ "id": b["id"], "type": "function", "function": { "name": b["name"], "arguments": args } })
                })
                .collect();
            if text.is_empty() && calls.is_empty() {
                continue;
            }
            open = calls
                .iter()
                .filter_map(|c| c["id"].as_str().map(str::to_owned))
                .collect();
            out.push(if calls.is_empty() {
                json!({ "role": "assistant", "content": text })
            } else {
                json!({ "role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) }, "tool_calls": calls })
            });
        } else {
            for r in blocks.iter().filter(|b| b["type"] == "tool_result") {
                let id = r["tool_use_id"].as_str().unwrap_or("");
                if let Some(pos) = open.iter().position(|o| o == id) {
                    out.push(json!({ "role": "tool", "tool_call_id": id, "content": as_text(&r["content"]) }));
                    open.remove(pos);
                }
            }
            let text: Vec<&str> = blocks
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect();
            if !text.is_empty() && !text.join("\n").is_empty() {
                close(&mut out, &mut open);
                out.push(json!({ "role": "user", "content": text.join("\n") }));
            }
        }
    }
    close(&mut out, &mut open);
    out
}

/// The model's reply as thread blocks. Arguments that aren't JSON become {} (the tool then reports the error).
pub fn to_blocks(text: &str, calls: &[Value]) -> Vec<Value> {
    let mut blocks = vec![];
    if !text.trim().is_empty() {
        blocks.push(json!({ "type": "text", "text": text }));
    }
    for c in calls {
        let input: Value = c["function"]["arguments"]
            .as_str()
            .filter(|a| !a.is_empty())
            .and_then(|a| serde_json::from_str(a).ok())
            .unwrap_or_else(|| json!({}));
        let id = c["id"]
            .as_str()
            .filter(|i| !i.is_empty())
            .map_or_else(|| super::scripted::new_id("toolu_api_"), str::to_owned);
        blocks.push(
            json!({ "type": "tool_use", "id": id, "name": c["function"]["name"], "input": input }),
        );
    }
    blocks
}

pub async fn api_turn(
    c: &gtm_ai::Client,
    history: &[(String, Value)],
    system: &str,
) -> Result<Vec<Value>, gtm_ai::Error> {
    let o = gtm_ai::ChatOptions {
        tools: Some(tool_specs()),
        timeout_ms: Some(180_000),
        ..Default::default()
    };
    let r = c.chat(&to_messages(history, system), &o).await?;
    Ok(to_blocks(&r.text, &r.tool_calls))
}
