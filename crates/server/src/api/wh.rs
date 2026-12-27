//! `/api/wh/schedule` (Node `app/api/wh/schedule`): how often each source's numbers refresh, per company. GET: every
//! connected source with its rhythm, last and next sync. POST { source, every } (minutes, or null for the default) |
//! { source, action: now | pause | resume }. Only owners and admins change it.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::toolkit::js;
use gtm_areas::wh::{BUILTIN, sync};
use gtm_auth::member::Role;
use serde_json::{Value, json};

fn failed(e: sqlx::Error) -> Response {
    eprintln!("wh schedule {e}");
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong · try again",
    )
}

pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match sync::schedules(&api.db, BUILTIN, &m.company_id).await {
        Ok(s) => Json(json!({ "sources": s, "admin": m.role != Role::Member })).into_response(),
        Err(sync::Error::Db(e)) => failed(e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Ask an admin to change how often numbers refresh",
        );
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let b = if b.is_object() { b } else { json!({}) };
    let source = match &b["source"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    let (db, co) = (&api.db, m.company_id.as_str());
    let got = match b["action"].as_str() {
        Some("now") => sync::sync_now(db, BUILTIN, co, &source).await,
        Some("pause") => match sync::disable_source(db, co, &source).await {
            Ok(()) => sync::schedules(db, BUILTIN, co).await,
            Err(e) => Err(e),
        },
        Some("resume") => match sync::enable_source(db, BUILTIN, co, &source, None).await {
            Ok(()) => sync::schedules(db, BUILTIN, co).await,
            Err(e) => Err(e),
        },
        _ => {
            let every = match &b["every"] {
                Value::Null => None,
                v => Some(js::to_number(v)),
            };
            sync::set_every(db, BUILTIN, co, &source, every).await
        }
    };
    match got {
        Ok(s) => Json(json!({ "sources": s })).into_response(),
        Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}
