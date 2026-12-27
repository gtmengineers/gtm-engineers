//! The Outbound AI panel (`/api/outbound/agent/:threadId`, Node `app/api/outbound/agent/[threadId]/route.ts`):
//! GET the thread as the panel shows it, POST text, an answer or a yes/no on the plan.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_auth::member::default_need;
use gtm_tools::agent::{self, Input, Writer};
use serde_json::Value;

async fn allowed(
    api: &Api,
    headers: &HeaderMap,
    method: &Method,
    thread: &str,
) -> Result<(), Response> {
    let m = api.member(headers).await?;
    m.require("outbound", default_need(method.as_str()))
        .map_err(|e| {
            let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
            (status, [("content-type", "application/json")], e.body()).into_response()
        })?;
    let ws: Option<String> =
        sqlx::query_scalar("select workspace_id::text from agent_threads where id::text = $1")
            .bind(thread)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    if ws.as_deref() != Some(m.company_id.as_str()) {
        return Err(error(StatusCode::NOT_FOUND, "Not found"));
    }
    Ok(())
}

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(thread): Path<String>,
) -> Response {
    if let Err(r) = allowed(&api, &headers, &Method::GET, &thread).await {
        return r;
    }
    match agent::view(&api.db, &thread).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(thread): Path<String>,
    body: Bytes,
) -> Response {
    if let Err(r) = allowed(&api, &headers, &Method::POST, &thread).await {
        return r;
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let input = if let Some(approve) = b.get("approve").and_then(Value::as_bool) {
        Input::Approve {
            approve,
            feedback: b.get("feedback").and_then(Value::as_str).map(str::to_owned),
        }
    } else if let Some(a) = b.get("answer").and_then(Value::as_str) {
        Input::Answer(a.to_owned())
    } else if let Some(t) = b
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        Input::Text(t.to_owned())
    } else {
        return error(StatusCode::BAD_REQUEST, "Send text, answer or approve");
    };
    // Plays are built by our team: on a play, a customer's own words become a play request; answers and approvals
    // to the setup questions still go to the Assistant.
    if let Input::Text(text) = &input {
        match play_request(&api, &headers, &thread, text).await {
            Ok(None) => {}
            Ok(Some(v)) => return Json(v).into_response(),
            Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e),
        }
    }
    let env = |k: &str| std::env::var(k).ok();
    let client = (env("WRITER").as_deref() != Some("mock"))
        .then(|| gtm_ai::Client::new(gtm_ai::Config::from_lookup(env)).ok())
        .flatten()
        .filter(|c| c.config.configured());
    let writer = match (&client, env("WRITER").as_deref()) {
        (_, Some("mock")) => Writer::Mock,
        (Some(c), _) => Writer::Api(c),
        (None, _) => Writer::Off,
    };
    match agent::send(&api.db, &writer, &thread, input, 16).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Node `createRequest` + the two messages, when the thread is on a play and this member can't build plays.
async fn play_request(
    api: &Api,
    headers: &HeaderMap,
    thread: &str,
    text: &str,
) -> Result<Option<Value>, String> {
    let e = |x: sqlx::Error| x.to_string();
    let (ws, play): (String, Option<String>) = sqlx::query_as(
        "select workspace_id::text, play_id::text from agent_threads where id::text = $1",
    )
    .bind(thread)
    .fetch_one(&api.db)
    .await
    .map_err(e)?;
    let Some(play) = play else { return Ok(None) };
    let m = api.member(headers).await.ok();
    if let Some(m) = &m
        && super::outbound_ops::can_build_plays(api, headers, m).await
    {
        return Ok(None);
    }
    let words: String = text.trim().chars().take(2000).collect();
    if words.encode_utf16().count() < 8 {
        return Err("Say what the play should do".into());
    }
    sqlx::query("insert into play_requests (workspace_id, agent, text, by_email, play_id) values ($1::uuid, 'outbound', $2, $3, $4)")
        .bind(&ws)
        .bind(&words)
        .bind(m.as_ref().map(|m| m.user.email.clone()))
        .bind(&play)
        .execute(&api.db)
        .await
        .map_err(e)?;
    for (role, said) in [
        ("user", text),
        (
            "assistant",
            "Sent to your GTM Engineers team. They'll make the change and it shows on Plays as Ready.",
        ),
    ] {
        sqlx::query(
            "insert into agent_messages (thread_id, role, content) values ($1::uuid, $2, $3)",
        )
        .bind(thread)
        .bind(role)
        .bind(serde_json::json!([{ "type": "text", "text": said }]))
        .execute(&api.db)
        .await
        .map_err(e)?;
    }
    agent::view(&api.db, thread)
        .await
        .map(Some)
        .map_err(|x| x.to_string())
}
