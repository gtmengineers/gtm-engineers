//! `GET /api/results?range=30d|90d|12m` (Node `app/api/results`): the warehouse as one screen for the signed-in
//! company. Reads behind the company wall only; nothing bought, no outside calls. Cached 10 minutes per company and
//! range, since syncs land hourly at the fastest.

use super::{Api, error};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const TTL: Duration = Duration::from_secs(600);
static CACHE: LazyLock<Mutex<HashMap<String, (Instant, Value)>>> = LazyLock::new(Default::default);

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let range = q
        .get("range")
        .map(String::as_str)
        .filter(|r| gtm_areas::results::RANGES.contains(r))
        .unwrap_or("90d");
    let key = format!("{}:{range}", m.company_id);
    if let Some(data) = CACHE.lock().ok().and_then(|c| {
        c.get(&key)
            .filter(|(at, _)| at.elapsed() < TTL)
            .map(|(_, v)| v.clone())
    }) {
        return Json(json!({ "data": data })).into_response();
    }
    match gtm_areas::results::results_for(&api.db, &m.company_id, range, chrono::Utc::now()).await {
        Ok(data) => {
            if let Ok(mut c) = CACHE.lock() {
                c.insert(key, (Instant::now(), data.clone()));
                if c.len() > 2000 {
                    c.retain(|_, (at, _)| at.elapsed() < TTL);
                }
            }
            Json(json!({ "data": data })).into_response()
        }
        Err(e) => {
            eprintln!("results {e}");
            error(
                StatusCode::BAD_GATEWAY,
                "Couldn't read your results. Try again in a minute.",
            )
        }
    }
}
