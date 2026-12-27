//! POST /api/price/<token>: the influencer price form's answer (the app's `app/api/price/[token]/route.ts`). Public:
//! the token in the link is the only key, each one takes at most 5 answers, and it can only set that one person's price.
use super::Api;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

pub async fn answer(
    State(api): State<Api>,
    Path(token): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let token = gtm_areas::toolkit::js::slice(&token, 40);
    let Ok(b) = serde_json::from_slice::<Value>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": "Send the form again" })),
        )
            .into_response();
    };
    // A JSON null has no fields to read (the app fails reading it); a failure never shows its own words.
    let r = if b.is_null() {
        None
    } else {
        gtm_areas::b::price_links::answer_price(&api.db, &token, &b)
            .await
            .ok()
    };
    match r {
        Some(Ok(())) => axum::Json(json!({ "ok": true })).into_response(),
        Some(Err(m)) => {
            (StatusCode::BAD_REQUEST, axum::Json(json!({ "error": m }))).into_response()
        }
        None => (
            StatusCode::BAD_REQUEST,
            axum::Json(json!({ "error": "Something went wrong · try again" })),
        )
            .into_response(),
    }
}
