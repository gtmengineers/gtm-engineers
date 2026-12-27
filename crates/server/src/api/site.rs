//! The website read (Node `app/api/site/{changes,read,reread,style}/route.ts`). Signed-in only (Node `guard(req, {})`).
//!   /api/site/read     POST { url, workspace, market?, only? } starts a read (or serves a cached one) → { id, domain, cached };
//!                      GET ?id= → the steps so far and whatever has been read.
//!   /api/site/reread   POST { workspace, domain } re-reads the site now → { change } (null when nothing changed).
//!   /api/site/changes  GET ?workspace= the unseen changes; POST { workspace, ids } marks them seen.
//!   /api/site/style    GET ?domain= the site's fonts and light/dark logos → { style }.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::competitors::net::js_str;
use gtm_areas::site::{read::normalize_site_url, reader, store};
use serde_json::{Value, json};
use std::collections::HashMap;

/// The app's `signInOn()`: live, with a real sign-in (ours or hosted).
fn sign_in_on(api: &Api) -> bool {
    super::public::sign_in_on(api)
}
/// The company a request works on: live, always the member's own; the demo (no sign-in) passes its own workspace.
fn company_for(api: &Api, company: &str, sent: &Value) -> Option<String> {
    if sign_in_on(api) {
        Some(company.to_owned())
    } else {
        ws_ok(sent)
    }
}
/// Node `/^[\w:.-]{1,80}$/` on `String(w ?? "")`: the workspace key a demo screen sends.
fn ws_ok(w: &Value) -> Option<String> {
    let s = if w.is_null() {
        String::new()
    } else {
        js_str(w)
    };
    let ok = (1..=80).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:.-".contains(&b));
    ok.then_some(s)
}
/// The JSON body, `{}` when it isn't JSON (Node: `try { body = await req.json() } catch {}`).
fn body_of(b: &Bytes) -> Value {
    serde_json::from_slice::<Value>(b)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}
/// Never a header the visitor sets (the app's `clientIp`, TRUST_PROXY).
fn ip_of(h: &HeaderMap) -> String {
    super::routes_more::client_ip(h)
}
fn s_of(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js_str(v)
    }
}

pub async fn changes_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let w = q.get("workspace").map_or(Value::Null, |w| json!(w));
    let Some(w) = company_for(&api, &m.company_id, &w) else {
        return Json(json!({ "changes": [] })).into_response();
    };
    Json(json!({ "changes": store::list_changes(&api.db, &w).await })).into_response()
}

pub async fn changes_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let (Some(w), Some(ids)) = (
        company_for(&api, &m.company_id, &b["workspace"]),
        b["ids"].as_array(),
    ) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let ids: Vec<String> = ids
        .iter()
        .filter_map(Value::as_str)
        .filter(|x| x.encode_utf16().count() < 60)
        .take(50)
        .map(str::to_owned)
        .collect();
    store::mark_seen(&api.db, &w, &ids).await;
    Json(json!({ "ok": true })).into_response()
}

pub async fn reread(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let Some(w) = company_for(&api, &m.company_id, &b["workspace"]) else {
        return error(StatusCode::BAD_REQUEST, "Missing workspace");
    };
    if !gtm_areas::own_computer()
        && store::over_limit(&api.db, &format!("rr:{w}"), 3_600_000, 4).await
    {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Re-read a few times already this hour. Try again later.",
        );
    }
    let change = reader::reread_changed_pages(&api.comp, &w, &s_of(&b["domain"])).await;
    Json(json!({ "change": change })).into_response()
}

pub async fn read_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let ip = ip_of(&headers);
    let market = b["market"]
        .as_str()
        .filter(|m| m.encode_utf16().count() < 40)
        .map(str::to_owned);
    let only = b["only"] == "competitors";
    let url = s_of(&b["url"]);
    // A signed-in read is tagged with the company, so what it costs lands on that company (the guard means there's
    // always one here; Node's `signup:<ip>` workspace only applied without a member).
    let workspace = m.company_id.clone();
    // Cost: the read's price is held before it starts (refused: nothing is read), kept while it runs, and settled with
    // what it actually cost when it ends: a saved read that buys nothing is free, a failed start or a failed read gives
    // the hold back (its paid calls stay counted).
    let action = if only {
        "search.competitor_read"
    } else {
        "workspace.site_read"
    };
    let reference = gtm_areas::site::read::slice16(&url, 200);
    let hold = match api
        .comp
        .reserve(
            &m.company_id,
            &m.user.id,
            "workspace",
            action,
            1.,
            &reference,
            "",
        )
        .await
    {
        Ok(h) => h,
        Err(e) => return error(StatusCode::PAYMENT_REQUIRED, &e.to_string()),
    };
    let r = reader::start_read(
        &api.comp,
        &workspace,
        &url,
        &ip,
        reader::StartOpts {
            market,
            only_competitors: only,
            cost_row: Some(hold),
        },
    )
    .await;
    match r {
        Ok(s) => {
            Json(json!({ "id": s.id, "domain": s.domain, "cached": s.cached })).into_response()
        }
        Err((msg, status)) => error(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
            &msg,
        ),
    }
}

pub async fn read_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let id = q.get("id").map_or("", String::as_str);
    let rest = id.strip_prefix("sr_").unwrap_or("");
    let ok = (6..=40).contains(&rest.len())
        && rest
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    // Only the company that started the read sees it, from its saved job (the same id works after a restart).
    let job = if ok {
        reader::get_job(&api.db, id, &m.company_id).await
    } else {
        None
    };
    match job {
        Some(j) => Json(j).into_response(),
        None => error(StatusCode::NOT_FOUND, "Not found"),
    }
}

pub async fn style(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if let Err(r) = api.member(&headers).await {
        return r;
    }
    let v = match normalize_site_url(q.get("domain").map_or("", String::as_str)) {
        Ok(v) => v,
        Err(e) => return error(StatusCode::BAD_REQUEST, e),
    };
    // The demo company's site isn't real, so demo mode answers with nothing.
    let live = std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .is_ok_and(|v| v == "live");
    if !live {
        return Json(json!({ "style": null })).into_response();
    }
    if !gtm_areas::own_computer()
        && store::over_limit(&api.db, &format!("style:{}", v.domain), 3_600_000, 10).await
    {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Read a few times already this hour. Try again later.",
        );
    }
    let style = reader::read_style(&v.origin, &v.domain).await;
    Json(json!({ "style": style })).into_response()
}
