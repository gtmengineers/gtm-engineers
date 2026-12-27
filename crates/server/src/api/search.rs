//! `/api/search/*` (Node `app/api/search/*/route.ts`): Search & AI answers. The work is in
//! `gtm_areas::search::routes`; these handlers check sign-in and access, read the request and send the reply.
//! Ported: jobs, keywords, serp, page-check, audit, tracking, ai-visibility, performance, bing, readiness, suggest
//! (POST says writing isn't available here yet), competitors. Search writing and publishing handlers are in
//! `api/search_publish.rs`.

use super::Api;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::search::{
    Ctx,
    routes::{self as r, Reply},
};
use gtm_auth::member::{Access, Member};
use serde_json::Value;
use std::collections::HashMap;

async fn member(api: &Api, headers: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("search", need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}
fn send((status, body): Reply) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        axum::Json(body),
    )
        .into_response()
}
fn bad() -> Response {
    send((400, serde_json::json!({ "error": "Bad request" })))
}
/// `await req.json()` that must parse (else 400), as the Tools routes.
fn json_or_bad(body: &Bytes) -> Result<Value, Response> {
    serde_json::from_slice::<Value>(body).map_err(|_| bad())
}
/// `await req.json().catch(() => ({}))`.
fn json_or_empty(body: &Bytes) -> Value {
    serde_json::from_slice::<Value>(body).unwrap_or_else(|_| serde_json::json!({}))
}
fn ctx(m: &Member) -> Ctx {
    Ctx::new(&m.company_id, &m.user.id)
}
macro_rules! signed_in {
    ($api:expr, $headers:expr, $need:expr) => {
        match member(&$api, &$headers, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}

pub async fn jobs_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::jobs_get(&api.search, &m.company_id, &q).await)
}
pub async fn jobs_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    // The draft gate (the app's review gate): only after the kind is known, as the app checks it.
    let early = r::jobs_post_check(&body);
    if early.is_none()
        && let Some(no) = super::search_routes::job_gate(&api, &m.company_id, &body).await
    {
        return no;
    }
    send(r::jobs_post(&api.search, &ctx(&m), &body).await)
}
pub async fn keywords(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    match json_or_bad(&body) {
        Ok(b) => send(r::keywords_tool(&api.search, &ctx(&m), &b).await),
        Err(r) => r,
    }
}
pub async fn serp(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    match json_or_bad(&body) {
        Ok(b) => send(r::serp_tool(&api.search, &ctx(&m), &b).await),
        Err(r) => r,
    }
}
pub async fn page_check(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    match json_or_bad(&body) {
        Ok(b) => send(r::page_check_tool(&api.search, &ctx(&m), &b).await),
        Err(r) => r,
    }
}
pub async fn audit(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::audit_get(&api.search, &m.company_id).await)
}
pub async fn tracking(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::tracking_get(&api.search, &m.company_id).await)
}
pub async fn ai_visibility_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::ai_visibility_get(&api.search, &m.company_id).await)
}
pub async fn ai_visibility_post(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    send(r::ai_visibility_post(&api.search, &m.company_id, &m.user.id).await)
}
pub async fn performance(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::performance_get(&api.search, &m.company_id, &q).await)
}
pub async fn bing(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::bing_get(&api.search, &m.company_id, &q).await)
}
pub async fn readiness_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::readiness_get(&api.search, &m.company_id, &q).await)
}
pub async fn readiness_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    send(r::readiness_post(&api.search, &m.company_id, &json_or_empty(&body)).await)
}
pub async fn suggest_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::suggest_get(&api.search, &m.company_id, &q).await)
}
pub async fn suggest_post(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    send(r::suggest_post(&api.search, &m.company_id).await)
}
pub async fn competitors_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Access::View);
    send(r::competitors_get(&api.search, &m.company_id).await)
}
pub async fn competitors_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Access::Edit);
    send(
        r::competitors_post(
            &api.search,
            &m.company_id,
            &m.user.email,
            &json_or_empty(&body),
        )
        .await,
    )
}
