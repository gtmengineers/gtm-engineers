//! `/api/b/mcp`: the new app's tools for the person's own AI (the app's app/api/b/mcp/route.ts). The Mac app's claude
//! CLI reads and acts only through these, with the person's role on their company. Bearer = a desktop token (POST
//! /api/desktop/token). Stateless Streamable HTTP with JSON answers.
//!   list_endpoints                    what can be read and done here
//!   read_view / read_item / read_list  the same endpoints the screens use
//!   do_action                         an action (same role checks as a click)

use super::{Api, actions, data::company_session};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::b::{ViewQuery, views};
use gtm_auth::own::{CompanySession, Role};
use serde_json::{Value, json};

const KNOWN_PROTOCOLS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

fn text(x: &Value) -> Value {
    let t = x.as_str().map_or_else(|| x.to_string(), str::to_owned);
    json!({ "content": [{ "type": "text", "text": t }] })
}
fn fail(msg: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": msg }], "isError": true })
}
fn rpc_err(id: &Value, code: i64, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
}
fn obj_schema(props: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false, "$schema": "http://json-schema.org/draft-07/schema#" })
}

fn tools() -> Value {
    let s = json!({ "type": "string" });
    json!([
        { "name": "list_endpoints", "description": "What you can read (views, items, lists) and do (actions) for this company, with prices.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "read_view", "description": "Read a view (e.g. search.rankings, frame.work).",
          "inputSchema": obj_schema(json!({ "id": s, "params": { "type": "object", "additionalProperties": s } }), &["id"]) },
        { "name": "read_item", "description": "Read one item's page (e.g. search.competitor ironclad.com).",
          "inputSchema": obj_schema(json!({ "kind": s, "id": s }), &["kind", "id"]) },
        { "name": "read_list", "description": "Read a table, 50 rows a page (cursor from the last page).",
          "inputSchema": obj_schema(json!({ "id": s, "cursor": s }), &["id"]) },
        { "name": "do_action", "description": "Do something (e.g. search.track, search.write). Paid actions show their price in list_endpoints; ask the person before running one.",
          "inputSchema": obj_schema(json!({ "name": s, "body": { "type": "object", "additionalProperties": {} } }), &["name"]) },
    ])
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Viewer => "viewer",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}

fn endpoints() -> Value {
    let mut out: Vec<Value> = views::WIRED
        .iter()
        .map(|id| json!({ "id": id, "kind": "view" }))
        .collect();
    // Item pages and tables aren't served here yet (none are wired in this build).
    out.extend(
        actions::all()
            .iter()
            .map(|(id, need)| json!({ "id": id, "kind": "action", "needs": role_name(*need) })),
    );
    json!(out)
}

pub(crate) async fn call(
    api: &Api,
    s: &CompanySession,
    h: &HeaderMap,
    name: &str,
    a: &Value,
) -> Option<Value> {
    let str_of = |k: &str| a[k].as_str().unwrap_or("").to_owned();
    Some(match name {
        "list_endpoints" => text(&endpoints()),
        "read_view" => {
            let id = str_of("id");
            if !views::wired(&id) {
                return Some(fail(&format!("No view {id}")));
            }
            let params: Vec<(String, String)> = a["params"]
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned()))
                        .collect()
                })
                .unwrap_or_default();
            let q = ViewQuery {
                since: None,
                cursor: 0,
                params,
                lang: "en",
            };
            let cx = views::Ctx {
                db: &api.db,
                comp: &api.comp,
            };
            match views::view(&cx, s, &id, &q).await {
                Some(Ok(v)) => text(&v),
                Some(Err(e)) => fail(&e.to_string()),
                None => fail(&format!("No view {id}")),
            }
        }
        "read_item" => fail(&format!("No item kind {}", str_of("kind"))),
        "read_list" => fail(&format!("No list {}", str_of("id"))),
        "do_action" => {
            let n = str_of("name");
            let Some(need) = actions::need(&n) else {
                return Some(fail(&format!("No action {n}")));
            };
            if s.role < need {
                return Some(fail("You can look but not change things here"));
            }
            // A yes to a change outside the app is the person's own click, never the AI's.
            if actions::person_only(&n) {
                return Some(fail(
                    "Only a person can approve or send this. Ask them to do it in the app.",
                ));
            }
            // What a plan may spend, and what of it runs without asking, is the person's own choice.
            if actions::auto_spend::NAMES.contains(&n.as_str()) || n == actions::goal::RAISE_LIMIT {
                return Some(fail(
                    "Only a person can change this. Ask them to do it in the app.",
                ));
            }
            let body = if a["body"].is_object() {
                a["body"].clone()
            } else {
                json!({})
            };
            let cx = actions::Cx { api, s, h };
            match actions::run(&cx, &n, &body).await {
                Ok(v) => text(&v),
                Err(actions::AErr::Bad(m) | actions::AErr::Other(m)) => fail(&m),
                Err(actions::AErr::Session(e)) => fail(&e.message),
            }
        }
        _ => return None,
    })
}

/// One JSON-RPC message → its answer (None for a notification).
async fn one(api: &Api, s: &CompanySession, h: &HeaderMap, msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg["method"].as_str().unwrap_or("");
    let ok = |result: Value| json!({ "jsonrpc": "2.0", "id": id, "result": result });
    Some(match method {
        "initialize" => {
            let asked = msg
                .pointer("/params/protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("");
            let v = if KNOWN_PROTOCOLS.contains(&asked) {
                asked
            } else {
                gtm_mcp::PROTOCOL
            };
            ok(
                json!({ "protocolVersion": v, "capabilities": { "tools": { "listChanged": true } }, "serverInfo": { "name": "gtm-engineers", "version": "0.1.0" } }),
            )
        }
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = msg
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let args = msg
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match call(api, s, h, name, &args).await {
                Some(r) => ok(r),
                None => rpc_err(&id, -32602, &format!("Tool {name} not found")),
            }
        }
        _ => rpc_err(&id, -32601, "Method not found"),
    })
}

/// POST /api/b/mcp (GET and DELETE: no stream or session to open or close).
pub async fn handle(
    State(api): State<Api>,
    method: axum::http::Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let s = match company_session(&api, &headers, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => {
            let b = axum::body::to_bytes(r.into_body(), 64 * 1024)
                .await
                .unwrap_or_default();
            let e: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let msg = e["error"].as_str().unwrap_or("Sign in first");
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "invalid_token", "error_description": msg })),
            )
                .into_response();
        }
    };
    // The MCP SDK's stateless Streamable HTTP transport, as the app runs it.
    let rpc = |status: StatusCode, code: i64, message: &str| {
        (
            status,
            Json(json!({ "jsonrpc": "2.0", "error": { "code": code, "message": message }, "id": null })),
        )
            .into_response()
    };
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if method == axum::http::Method::GET && !accept.contains("text/event-stream") {
        return rpc(
            StatusCode::NOT_ACCEPTABLE,
            -32000,
            "Not Acceptable: Client must accept text/event-stream",
        );
    }
    // No session to close: the app's transport answers 200 with nothing.
    if method == axum::http::Method::DELETE {
        return StatusCode::OK.into_response();
    }
    // A GET that accepts a stream: the app opens one that never sends; here there is none to open.
    if method != axum::http::Method::POST {
        return rpc(
            StatusCode::METHOD_NOT_ALLOWED,
            -32000,
            "Method not allowed.",
        );
    }
    if !accept.contains("application/json") || !accept.contains("text/event-stream") {
        return rpc(
            StatusCode::NOT_ACCEPTABLE,
            -32000,
            "Not Acceptable: Client must accept both application/json and text/event-stream",
        );
    }
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // The parsed media type, never a substring.
    let essence = ct.split(';').next().unwrap_or("").trim();
    if !essence.eq_ignore_ascii_case("application/json") {
        return rpc(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            -32000,
            "Unsupported Media Type: Content-Type must be application/json",
        );
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return rpc(StatusCode::BAD_REQUEST, -32700, "Parse error: Invalid JSON");
    };
    // Each message must be JSON-RPC 2.0: a request or notification (a method), or a response (an id and a result or
    // an error).
    let valid = |m: &Value| {
        m["jsonrpc"] == "2.0"
            && (m["method"].is_string()
                || (m.get("id").is_some_and(|i| i.is_string() || i.is_number())
                    && (m.get("result").is_some() || m.get("error").is_some())))
    };
    let all_valid = match &msg {
        Value::Array(list) => list.iter().all(valid),
        m => valid(m),
    };
    if !all_valid {
        return rpc(
            StatusCode::BAD_REQUEST,
            -32700,
            "Parse error: Invalid JSON-RPC message",
        );
    }
    let answers: Vec<Value> = match &msg {
        Value::Array(list) => {
            let mut out = vec![];
            for m in list {
                if let Some(a) = one(&api, &s, &headers, m).await {
                    out.push(a);
                }
            }
            out
        }
        m => one(&api, &s, &headers, m).await.into_iter().collect(),
    };
    if answers.is_empty() {
        return StatusCode::ACCEPTED.into_response();
    }
    if msg.is_array() {
        Json(Value::Array(answers)).into_response()
    } else {
        Json(answers.into_iter().next().unwrap_or(Value::Null)).into_response()
    }
}
