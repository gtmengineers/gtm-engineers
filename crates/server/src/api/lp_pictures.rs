//! `/api/abm/lp/pictures`: "Your pictures" for landing pages (the app's app/api/abm/lp/pictures/route.ts).
//! GET → { pictures, creatives }; POST multipart `file` (PNG, JPG or WebP, under 5 MB) or JSON { creative } →
//! { picture }; DELETE ?id= → { ok }, or 409 { error, inUse } when a page uses it.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_lp::{LpError, pictures as P};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

/// No Origin, or this app's own: other sites can't post with the person's cookie.
fn same_origin(h: &HeaderMap) -> bool {
    let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let own = super::public::origin_of(h);
    let app = std::env::var("APP_URL").unwrap_or_default();
    o == own || (!app.is_empty() && o == app.trim_end_matches('/'))
}

async fn member(api: &Api, h: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(h).await?;
    m.require("abm", need).map_err(|e| {
        (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN),
            Json(json!({ "error": e.message })),
        )
            .into_response()
    })?;
    Ok(m)
}

/// Our own refusals (a wrong file, a creative that's gone) say so; anything else is the plain line.
fn fail(e: &LpError, what: &str) -> Response {
    let ours = ["Use ", "That creative", "Couldn't read"]
        .iter()
        .any(|p| e.message.starts_with(p));
    if ours {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, &e.message);
    }
    eprintln!("{what} {}", e.message);
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Couldn't save the picture. Try again.",
    )
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// GET /api/abm/lp/pictures
pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match member(&api, &headers, Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match P::list_pictures(&api.lp, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(&e, "lp pictures list"),
    }
}

/// POST /api/abm/lp/pictures
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !same_origin(&headers) {
        return error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = match member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !api.lp.files.ready() {
        return error(StatusCode::SERVICE_UNAVAILABLE, "Uploads aren't set up yet");
    }
    let user = Some(m.user.id.as_str());
    let json_body = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|c| c.contains("application/json"));
    if json_body {
        let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let Some(c) = b["creative"].as_str().filter(|c| is_uuid(c)) else {
            return error(StatusCode::BAD_REQUEST, "Pick a creative");
        };
        return match P::from_creative(&api.lp, &m.company_id, user, c).await {
            Ok(p) => Json(json!({ "picture": p })).into_response(),
            Err(e) => fail(&e, "lp picture from creative"),
        };
    }
    let Some(parts) = super::swipe::parts(&headers, &body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let Some((_, name, bytes)) = parts.iter().find(|(k, f, _)| k == "file" && f.is_some()) else {
        return error(StatusCode::BAD_REQUEST, "Pick a picture");
    };
    if bytes.len() > 5_000_000 {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "That picture is over 5 MB");
    }
    let name = name.as_deref().unwrap_or("");
    match P::add_picture(&api.lp, &m.company_id, user, bytes, name).await {
        Ok(p) => Json(json!({ "picture": p })).into_response(),
        Err(e) => fail(&e, "lp picture upload"),
    }
}

/// DELETE /api/abm/lp/pictures?id=
pub async fn delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !same_origin(&headers) {
        return error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = match member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let id = q.get("id").map_or("", String::as_str);
    if !is_uuid(id) {
        return error(StatusCode::BAD_REQUEST, "Pick a picture");
    }
    match P::remove_picture(&api.lp, &m.company_id, id).await {
        Ok(None) => Json(json!({ "ok": true })).into_response(),
        Ok(Some(n)) => {
            let msg = if n == 1 {
                "1 page uses this picture. Change it first.".to_owned()
            } else {
                format!("{n} pages use this picture. Change them first.")
            };
            (
                StatusCode::CONFLICT,
                Json(json!({ "error": msg, "inUse": n })),
            )
                .into_response()
        }
        Err(e) => fail(&e, "lp picture delete"),
    }
}
