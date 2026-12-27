//! `/api/l` and `/api/t` for the area builders' tables and item pages (ABM, Outbound, LinkedIn, Newsletter,
//! Creatives, PR, Ads): the app's `app/api/l/[id]` and `app/api/t/[kind]/[id]` routes, same answers and errors.

use super::Api;
use super::data::{company_session, err, no_store, note_slow, pairs, since_of};
use axum::{
    http::{HeaderMap, StatusCode},
    response::Response,
};
use gtm_areas::b::Role;
use std::time::Instant;

/// One page of a table; `raw` is the query string.
pub async fn list(api: &Api, id: &str, h: &HeaderMap, raw: Option<&str>) -> Response {
    let s = match company_session(api, h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let p = pairs(raw);
    let t0 = Instant::now();
    match gtm_areas::b::areas::list(&api.db, &s, id, &p, since_of(&p)).await {
        Ok(v) => {
            note_slow(api, id, t0, &s.company_id);
            no_store(v)
        }
        Err(e) => {
            eprintln!("[api/l/{id}] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't load this table · try again",
            )
        }
    }
}

/// One item page; 404 with the words for an item the company doesn't have.
pub async fn thing(api: &Api, kind: &str, id: &str, h: &HeaderMap, raw: Option<&str>) -> Response {
    let s = match company_session(api, h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let p = pairs(raw);
    let t0 = Instant::now();
    match gtm_areas::b::areas::thing(&api.db, &s, kind, id, since_of(&p)).await {
        // The company has no such item (the app crashes into a 500 here; contracts/parity/areas).
        Ok(Err(m)) => err(StatusCode::NOT_FOUND, &m),
        Ok(Ok(v)) => {
            note_slow(api, &format!("thing:{kind}"), t0, &s.company_id);
            no_store(v)
        }
        Err(e) => {
            eprintln!("[api/t/{kind}] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't load this page · try again",
            )
        }
    }
}
