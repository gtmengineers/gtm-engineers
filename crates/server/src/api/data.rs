//! The chat-first app's data layer (its `app/api/{v,l,t,a,live}`): one view, table, item page or action for the
//! signed-in person's company; `/api/live` tells open tabs which of those changed. Handlers are in `gtm_areas::b`.
//! Same answers, texts and status codes as the app.

use super::Api;
use axum::{
    Json,
    body::Body,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::b::{CompanySession, Role, ViewQuery};
use gtm_auth::member::Auth;
use gtm_auth::own::{self, SessionError, SessionUser};
use serde_json::{Value, json};
use std::time::Instant;

pub(super) fn hv<'a>(h: &'a HeaderMap, k: &str) -> &'a str {
    h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
pub(super) fn err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}
pub(super) fn session_err(e: SessionError) -> Response {
    (
        StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(e.body()),
    )
        .into_response()
}
pub(super) fn no_store(v: Value) -> Response {
    let mut r = Json(v).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// The app's `requireCompany`: with its own sign-in, the session's company and role; otherwise the one owner of this
/// install's company (none when a live production server has no sign-in at all).
pub async fn company_session(
    api: &Api,
    h: &HeaderMap,
    need: Role,
) -> Result<CompanySession, Response> {
    if matches!(*api.auth, Auth::Own) {
        return own::require_company(&api.db, hv(h, "cookie"), hv(h, "authorization"), need)
            .await
            .map_err(session_err);
    }
    let live = std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .as_deref()
        == Ok("live");
    if std::env::var("NODE_ENV").as_deref() == Ok("production") && live && !api.auth.on() {
        return Err(session_err(SessionError::new(
            503,
            "Sign-in isn't set up on this server: set AUTH_MODE=local (see SELF-HOSTING.md)",
        )));
    }
    let m = api.member(h).await?;
    Ok(CompanySession {
        user: SessionUser {
            id: "demo".into(),
            email: "demo@fernway.example".into(),
            name: "Demo".into(),
        },
        company_id: m.company_id,
        role: Role::Owner,
        session_id: None,
    })
}

/// The query string's pairs in order (URLSearchParams).
pub(super) fn pairs(raw: Option<&str>) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.unwrap_or("").as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}
pub(super) fn since_of(p: &[(String, String)]) -> Option<i64> {
    p.iter()
        .find(|(k, _)| k == "since")
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse().ok())
}

/// A slow answer (over 1.5 s) is logged for the health watch.
pub(super) fn note_slow(api: &Api, view: &str, t0: Instant, company: &str) {
    let ms = t0.elapsed().as_millis();
    if ms < 1500 {
        return;
    }
    let (db, view, company) = (
        api.db.clone(),
        view.chars().take(120).collect::<String>(),
        company.to_owned(),
    );
    tokio::spawn(async move {
        let _ = sqlx::query(
            "insert into ops_slow_views (view, ms, company_id) values ($1, $2, $3::uuid)",
        )
        .bind(view)
        .bind(i32::try_from(ms).unwrap_or(i32::MAX))
        .bind(company)
        .execute(&db)
        .await;
    });
}

/// GET /api/v/<id>?since&cursor&…
pub async fn view(
    State(api): State<Api>,
    Path(id): Path<String>,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    if !gtm_areas::b::views::wired(&id) {
        return err(StatusCode::NOT_FOUND, &format!("Not wired yet: {id}"));
    }
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let p = pairs(raw.as_deref());
    let q = ViewQuery {
        since: since_of(&p),
        cursor: p
            .iter()
            .find(|(k, _)| k == "cursor")
            .and_then(|(_, v)| v.trim().parse::<f64>().ok())
            .filter(|x| x.is_finite())
            .map_or(0, |x| x as i64),
        params: p
            .into_iter()
            .filter(|(k, _)| k != "since" && k != "cursor")
            .collect(),
        lang: gtm_core::i18n::lang_from(h.get("x-gtm-lang").and_then(|v| v.to_str().ok())),
    };
    let cx = gtm_areas::b::views::Ctx {
        db: &api.db,
        comp: &api.comp,
    };
    let t0 = Instant::now();
    match gtm_areas::b::views::view(&cx, &s, &id, &q).await {
        Some(Ok(v)) => {
            note_slow(&api, &id, t0, &s.company_id);
            no_store(v)
        }
        Some(Err(e)) => {
            eprintln!("[api/v/{id}] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't load this view · try again",
            )
        }
        None => err(StatusCode::NOT_FOUND, &format!("Not wired yet: {id}")),
    }
}

/// GET /api/l/<id>?cursor&filter&sort&since&…: one page of a table (the area builders' and Search's; others answer as unwired).
pub async fn list(
    State(api): State<Api>,
    Path(id): Path<String>,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    if gtm_areas::b::areas::serves_list(&id) {
        return super::data_areas::list(&api, &id, &h, raw.as_deref()).await;
    }
    if !gtm_areas::b::search::LISTS.contains(&id.as_str()) {
        return err(StatusCode::NOT_FOUND, &format!("Not wired yet: {id}"));
    }
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let p = pairs(raw.as_deref());
    let cursor = p
        .iter()
        .find(|(k, _)| k == "cursor")
        .map(|(_, v)| v.as_str());
    let t0 = Instant::now();
    match gtm_areas::b::search::list(&api.db, &s.company_id, &id, cursor, since_of(&p)).await {
        Some(Ok(v)) => {
            note_slow(&api, &id, t0, &s.company_id);
            no_store(v)
        }
        Some(Err(e)) => {
            eprintln!("[api/l/{id}] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't load this table · try again",
            )
        }
        None => err(StatusCode::NOT_FOUND, &format!("Not wired yet: {id}")),
    }
}
/// GET /api/t/<kind>/<id>?since: item pages (the area builders' and Search's; others answer as unwired).
pub async fn thing(
    State(api): State<Api>,
    Path((kind, id)): Path<(String, String)>,
    h: HeaderMap,
    RawQuery(raw): RawQuery,
) -> Response {
    if gtm_areas::b::areas::serves_thing(&kind) {
        return super::data_areas::thing(&api, &kind, &id, &h, raw.as_deref()).await;
    }
    if !gtm_areas::b::search::THINGS.contains(&kind.as_str()) {
        return err(StatusCode::NOT_FOUND, &format!("Not wired yet: {kind}"));
    }
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let p = pairs(raw.as_deref());
    let t0 = Instant::now();
    match gtm_areas::b::search::thing(&api.db, &s.company_id, &kind, &id, since_of(&p)).await {
        Some(Ok(v)) => {
            note_slow(&api, &format!("thing:{kind}"), t0, &s.company_id);
            no_store(v)
        }
        Some(Err(e)) => {
            eprintln!("[api/t/{kind}] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't load this page · try again",
            )
        }
        None => err(StatusCode::NOT_FOUND, &format!("Not wired yet: {kind}")),
    }
}
/// POST /api/a/<name>: actions (none ported yet).
pub async fn action(
    State(api): State<Api>,
    Path(name): Path<String>,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    use super::actions::{self, AErr};
    let Some(need) = actions::need(&name) else {
        return err(StatusCode::NOT_FOUND, &format!("Not wired yet: {name}"));
    };
    let s = match company_session(&api, &h, need).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| serde_json::json!({}));
    let cx = actions::Cx {
        api: &api,
        s: &s,
        h: &h,
    };
    match actions::run(&cx, &name, &b).await {
        Ok(v) => no_store(v),
        Err(AErr::Session(e)) => session_err(e),
        Err(AErr::Bad(m)) => err(StatusCode::BAD_REQUEST, &actions::public_message(&m)),
        Err(AErr::Other(m)) => {
            eprintln!("[api/a/{name}] {m}");
            err(StatusCode::INTERNAL_SERVER_ERROR, actions::FAILED)
        }
    }
}

/// GET /api/live: server-sent events for the session's company. `changed` names the keys to refetch; `signal` passes
/// a chat signal on; a comment every 25 s keeps proxies from closing an idle stream.
pub async fn live(
    State(api): State<Api>,
    closing: Option<axum::Extension<crate::Closing>>,
    h: HeaderMap,
) -> Response {
    let company = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s.company_id,
        Err(r) => return r,
    };
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(64);
    let mut sub = crate::live::subscribe(&api.db);
    let closing = closing.map(|c| c.0);
    tokio::spawn(async move {
        if tx.send("retry: 3000\n\n".into()).await.is_err() {
            return;
        }
        if tx.send("event: ready\ndata: {}\n\n".into()).await.is_err() {
            return;
        }
        let mut keep = tokio::time::interval_at(
            tokio::time::Instant::now() + std::time::Duration::from_secs(25),
            std::time::Duration::from_secs(25),
        );
        loop {
            let line = tokio::select! {
                _ = keep.tick() => ": keep-alive\n\n".to_owned(),
                m = sub.recv() => match m {
                    Ok(c) if c["company"].as_str() == Some(company.as_str()) => {
                        if c.get("signal").is_some_and(|s| !s.is_null()) {
                            format!("event: signal\ndata: {}\n\n", c["signal"])
                        } else {
                            format!("event: changed\ndata: {}\n\n", json!({ "keys": gtm_areas::b::keys_of(&c), "version": c["version"] }))
                        }
                    }
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                () = tx.closed() => break,
                // The app is stopping: this stream would otherwise keep it waiting (it never ends by itself).
                () = crate::Closing::wait(closing.as_ref()) => break,
            };
            if tx.send(line).await.is_err() {
                break;
            }
        }
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv()
            .await
            .map(|s| (Ok::<_, std::convert::Infallible>(s), rx))
    });
    let mut r = Response::new(Body::from_stream(stream));
    let hs = r.headers_mut();
    hs.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream; charset=utf-8"),
    );
    hs.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, no-transform"),
    );
    hs.insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
    hs.insert("x-accel-buffering", HeaderValue::from_static("no"));
    r
}

/// GET /api/access/me (analytics only): with this install's own sign-in the app answers `{ user: null }` (its hosted
/// sign-in is the only one it names people for).
pub async fn access_me() -> Response {
    Json(json!({ "user": null })).into_response()
}
