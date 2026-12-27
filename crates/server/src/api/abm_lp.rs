//! ABM landing pages and 1:1 ads: `/api/abm/lp/*`, `/api/abm/oneads*`, `/api/abm/proof*`, `/api/lp/*` and the public
//! pages (`/lp/<id>`, `/lp-host/…`, `/lp-site/<host>/…`, `/a/<asset>/<edition>`). Node: `app/api/abm/lp/**`,
//! `app/api/abm/oneads/**`, `app/api/abm/proof/**`, `app/api/lp/**`, `app/lp*/**`, `app/a/**`; the logic is in
//! `gtm_areas::abm_lp`. One wrapper for the signed-in routes (Node `pipeline/abm/http.ts` `handle`).

mod ads;
mod pages;
mod proof;
mod public;

use super::Api;
use axum::{
    Router,
    body::Bytes,
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_lp::{LpError, R};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};

/// What a route needs: ABM access at a level (None: GET view, else edit), or only membership (`NoAgent`).
#[derive(Clone, Copy)]
pub enum Need {
    View,
    Edit,
    NoAgent,
}

/// `{ error }` JSON with a status.
pub fn json_err(status: u16, msg: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        axum::Json(json!({ "error": msg })),
    )
        .into_response()
}

/// The signed-in member with the access the route needs (Node `requireMember(req, { agent: "abm", level })`).
pub async fn member(api: &Api, headers: &HeaderMap, need: Need) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    let level = match need {
        Need::NoAgent => return Ok(m),
        Need::View => Access::View,
        Need::Edit => Access::Edit,
    };
    m.require("abm", level).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}

/// An area error as Node's wrapper answers it: plain words with their status (and code), anything else a calm 503.
pub fn fail(path: &str, e: LpError) -> Response {
    if e.is_internal() {
        eprintln!("abm route {path} {}", e.message);
        return json_err(503, "That didn't work. Try again in a minute.");
    }
    (
        StatusCode::from_u16(e.status).unwrap_or(StatusCode::BAD_REQUEST),
        axum::Json(e.body()),
    )
        .into_response()
}

/// Node `handle(req, level, fn, maxBody)`: signed in with ABM access, the body read as JSON (over `max` → 413
/// "Too large", not JSON → 400 "Bad request", empty → `{}`), the answer as JSON, errors as in `fail`.
#[allow(clippy::too_many_arguments)]
pub async fn handle<F, Fut>(
    api: &Api,
    path: &str,
    method: &Method,
    headers: &HeaderMap,
    body: &[u8],
    need: Need,
    max: usize,
    f: F,
) -> Response
where
    F: FnOnce(Member, Value) -> Fut,
    Fut: std::future::Future<Output = R<Value>>,
{
    let m = match member(api, headers, need).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let mut b = json!({});
    if method != Method::GET && method != Method::HEAD {
        // Node compares the text's length in UTF-16 units.
        let text = String::from_utf8_lossy(body);
        if text.encode_utf16().count() > max {
            return json_err(413, "Too large");
        }
        if !text.is_empty() {
            match serde_json::from_str::<Value>(&text) {
                Ok(v) => b = v,
                Err(_) => return json_err(400, "Bad request"),
            }
        }
    }
    match f(m, b).await {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => fail(path, e),
    }
}

/// The default body cap (Node `maxBody = 100_000`).
pub const MAX: usize = 100_000;

/// `?k=` from a query string, as `URLSearchParams.get` (first value, `+` as space, percent-decoded).
pub fn qget(query: Option<&str>, k: &str) -> Option<String> {
    form_urlencoded::parse(query.unwrap_or("").as_bytes())
        .find(|(x, _)| x == k)
        .map(|(_, v)| v.into_owned())
}
/// `URLSearchParams.has`.
pub fn qhas(query: Option<&str>, k: &str) -> bool {
    form_urlencoded::parse(query.unwrap_or("").as_bytes()).any(|(x, _)| x == k)
}
/// An HTML answer with headers.
pub fn html(body: String, headers: &[(&'static str, &str)]) -> Response {
    let mut r = (StatusCode::OK, body).into_response();
    let h = r.headers_mut();
    h.insert(
        "content-type",
        "text/html; charset=utf-8".parse().expect("h"),
    );
    for (k, v) in headers {
        if let Ok(v) = v.parse() {
            h.insert(*k, v);
        }
    }
    r
}
/// Plain "Not found" (Node `new Response("Not found", { status: 404 })`).
pub fn not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        [("content-type", "text/plain;charset=UTF-8")],
        "Not found",
    )
        .into_response()
}
pub type Body = Bytes;

/// Every route of this area, each switched on by `contracts/routes.csv` (or all, in tests).
pub fn routes(mut r: Router<Api>, on: &[&str], every: bool) -> Router<Api> {
    let sw = |p: &str| every || on.contains(&p);
    r = pages::add(r, &sw);
    r = proof::add(r, &sw);
    r = ads::add(r, &sw);
    r = public::add(r, &sw);
    r
}
