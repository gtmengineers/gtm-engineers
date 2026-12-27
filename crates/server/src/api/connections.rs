//! Connections routes on the one Rust connections module: Connect, Disconnect, the return from signing
//! in, Composio's webhook, and the company's own Composio key. Ported from the live app's Composio routes
//! (`app/api/connections/{connect,disconnect,callback,webhook}`); the key routes are new.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::member::Role;
use gtm_connections::{ConnectError, keys, service::Service, tools};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(crate) fn service(api: &Api) -> Service<'_> {
    Service {
        db: &api.db,
        base: api.composio_base.clone(),
        app_url: api.app_url.clone(),
        after: &api.wh_link,
    }
}

fn tool_of(body: &Bytes) -> Option<String> {
    serde_json::from_slice::<Value>(body)
        .ok()?
        .get("tool")?
        .as_str()
        .map(str::to_owned)
}

/// POST {tool} → {url}. Owners and admins only.
pub async fn connect(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can connect tools",
        );
    }
    let Some(tool) = tool_of(&body).filter(|t| tools::via(t).is_some()) else {
        return error(StatusCode::BAD_REQUEST, "Unknown tool");
    };
    match service(&api)
        .connect(&m.company_id, &tool, &m.user.id)
        .await
    {
        Ok(url) => Json(json!({ "url": url })).into_response(),
        Err(ConnectError::Refused(why)) => {
            eprintln!("connect {tool}: {why}");
            (
                StatusCode::BAD_GATEWAY,
                Json(
                    json!({ "error": "Couldn't start connecting · try again", "code": "refused" }),
                ),
            )
                .into_response()
        }
        Err(ConnectError::Db(e)) => {
            eprintln!("connect {tool}: {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't start connecting · try again",
            )
        }
        Err(e) => {
            let code = match e {
                ConnectError::NotConfigured => "not_configured",
                ConnectError::NoAuthConfig => "no_auth_config",
                _ => "not_composio",
            };
            (
                StatusCode::CONFLICT,
                Json(json!({ "error": e.to_string(), "code": code })),
            )
                .into_response()
        }
    }
}

/// POST {tool} → {ok}. Owners and admins only.
pub async fn disconnect(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can disconnect tools",
        );
    }
    let Some(tool) =
        tool_of(&body).filter(|t| matches!(tools::via(t), Some(tools::Via::Composio(_))))
    else {
        return error(StatusCode::BAD_REQUEST, "Unknown tool");
    };
    match service(&api).disconnect(&m.company_id, &tool).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => {
            eprintln!("disconnect {tool}: {e:?}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't disconnect · try again",
            )
        }
    }
}

/// GET, back from signing in: statuses refreshed from Composio (never trusting the query alone), then Connections,
/// opened at that tool. Fixed paths only (no open redirect).
pub async fn callback(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let tool = q.get("tool").map_or("", String::as_str);
    let safe = if tools::via(tool).is_some() { tool } else { "" };
    if let Ok(m) = api.member(&headers).await {
        let _ = service(&api).refresh(&m.company_id).await;
    }
    let ok = q.get("status").map(String::as_str) != Some("failed");
    let to = format!(
        "{}/connections{}{}",
        api.app_url,
        if ok { "" } else { "?failed=1" },
        if safe.is_empty() {
            String::new()
        } else {
            format!("#{safe}")
        }
    );
    (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
}

/// POST from Composio (no session): signature checked on the raw body; anything unsigned or stale is refused.
/// The secret: `COMPOSIO_WEBHOOK_SECRET`, or the one saved for the company named in `?c=` (its own Composio key).
pub async fn webhook(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
    raw: Bytes,
) -> Response {
    if raw.len() > 256_000 {
        return (StatusCode::PAYLOAD_TOO_LARGE, "Too large").into_response();
    }
    let mut secret = std::env::var("COMPOSIO_WEBHOOK_SECRET")
        .ok()
        .filter(|v| !v.is_empty());
    if let Some(c) = q.get("c") {
        secret = keys::webhook_secret(&api.db, c)
            .await
            .ok()
            .flatten()
            .or(secret);
    }
    let h = |k: &str| headers.get(k).and_then(|v| v.to_str().ok());
    let now = jiff::Timestamp::now().as_second();
    let ok = secret.is_some_and(|s| {
        gtm_connections::webhook::verify(
            &raw,
            h("webhook-id"),
            h("webhook-timestamp"),
            h("webhook-signature"),
            &s,
            300,
            now,
        )
    });
    if !ok {
        return (StatusCode::UNAUTHORIZED, "Bad signature").into_response();
    }
    let Ok(evt) = serde_json::from_slice::<Value>(&raw) else {
        return (StatusCode::BAD_REQUEST, "Bad body").into_response();
    };
    if let Err(e) = service(&api).handle_event(&evt).await {
        eprintln!("connections webhook: {e:?}");
    }
    StatusCode::NO_CONTENT.into_response()
}

/// GET → {own, ready}: whether the company has its own Composio key (never the key itself).
/// PUT {key} saves it (checked with Composio first); DELETE removes it. Owners and admins only for changes.
pub async fn key_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match keys::for_company(&api.db, &m.company_id).await {
        Ok(k) => Json(json!({ "own": k.as_ref().is_some_and(|k| k.own), "ready": k.is_some() }))
            .into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't load · try again"),
    }
}

pub async fn key_put(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change this",
        );
    }
    let key = serde_json::from_slice::<Value>(&body).ok().and_then(|b| {
        b.get("key")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_owned())
    });
    let Some(key) =
        key.filter(|k| (8..=200).contains(&k.len()) && !k.contains(char::is_whitespace))
    else {
        return error(StatusCode::BAD_REQUEST, "Paste the whole key");
    };
    // One cheap call to make sure the key works before saving it.
    let c = gtm_connections::composio::Client::new(&api.composio_base, &key);
    match c
        .api("GET", "v3", "/connected_accounts?limit=1", None)
        .await
    {
        Ok(_) => {}
        Err(_) => {
            return error(
                StatusCode::BAD_REQUEST,
                "That key didn't work · check it and paste it again",
            );
        }
    }
    match keys::save(&api.db, &m.company_id, &key).await {
        Ok(()) => Json(json!({ "own": true, "ready": true })).into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't save · try again"),
    }
}

pub async fn key_delete(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change this",
        );
    }
    match keys::remove(&api.db, &m.company_id).await {
        Ok(()) => Json(json!({ "own": false })).into_response(),
        Err(_) => error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Couldn't remove · try again",
        ),
    }
}
