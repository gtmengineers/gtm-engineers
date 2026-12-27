//! Slack (the app's app/api/slack/*): the Connections screen's Chat in Slack (GET what's connected; POST install |
//! save_app | disconnect | channel | post_channel for owners and admins, link for anyone), Slack's sign-in coming back
//! (oauth), its Events API (events) and button clicks (interact). The last two are signed by Slack, answered at once;
//! the work runs as a job.
use super::Api;
use crate::slack as S;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use gtm_areas::b::Role;
use gtm_areas::b::jobs::{Opts, enqueue};
use serde_json::{Value, json};
use std::collections::HashMap;

fn err(st: StatusCode, m: &str) -> Response {
    (st, Json(json!({ "error": m }))).into_response()
}
fn text(st: StatusCode, t: &str) -> Response {
    (st, t.to_owned()).into_response()
}

/// GET /api/slack
pub async fn view(State(api): State<Api>, h: HeaderMap) -> Response {
    let s = match super::data::company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match S::view(&api.db, &s.company_id, &s.user.email).await {
        Ok(mut v) => {
            v["admin"] = json!(matches!(s.role, Role::Owner));
            Json(v).into_response()
        }
        Err(e) => {
            eprintln!("[api/slack] {e}");
            err(
                StatusCode::INTERNAL_SERVER_ERROR,
                super::public::PLAIN_ERROR,
            )
        }
    }
}

/// POST /api/slack { action }
pub async fn act(State(api): State<Api>, h: HeaderMap, body: Bytes) -> Response {
    let s = match super::data::company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let (db, co) = (&api.db, s.company_id.as_str());
    let admin = matches!(s.role, Role::Owner);
    let action = b["action"].as_str().unwrap_or("");
    if [
        "install",
        "save_app",
        "disconnect",
        "channel",
        "post_channel",
    ]
    .contains(&action)
        && !admin
    {
        return err(
            StatusCode::FORBIDDEN,
            "Only owners and admins change the Slack connection",
        );
    }
    let str_of = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    };
    let r: Result<Value, String> = match action {
        "install" => {
            if !S::ready_for(db, co).await {
                Err("Add your Slack app first".into())
            } else {
                S::install_url(db, co, &s.user.email)
                    .await
                    .map(|u| json!({ "url": u }))
            }
        }
        "save_app" => S::save_app(db, co, &b).await.map(|_| json!({ "ok": true })),
        "disconnect" => S::disconnect(db, co).await.map(|_| json!({ "ok": true })),
        "channel" => S::set_channel_agent(db, co, &str_of(&b["channel"]), &str_of(&b["agent"]))
            .await
            .map(|_| json!({ "ok": true })),
        "post_channel" => {
            let ch = b["channel"]
                .as_str()
                .filter(|c| !c.is_empty())
                .map(str::to_owned);
            S::set_post_channel(db, co, ch.as_deref())
                .await
                .map(|_| json!({ "ok": true }))
        }
        "link" => S::link_code(db, co, &s.user.email)
            .await
            .map(|c| json!({ "code": c })),
        _ => return err(StatusCode::BAD_REQUEST, "Unknown action"),
    };
    match r {
        Ok(v) => Json(v).into_response(),
        Err(m) => err(StatusCode::BAD_REQUEST, &super::actions::public_message(&m)),
    }
}

/// GET /api/slack/oauth: back from Slack. Save the install, then back to Connections (the desktop app's browser isn't
/// signed in here, so it gets a page that says where to go).
pub async fn oauth(
    State(api): State<Api>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let desktop = std::env::var("GTM_DESKTOP").is_ok_and(|v| !v.is_empty())
        || std::env::var("DESKTOP_LOCAL").is_ok_and(|v| !v.is_empty());
    let back = |q: String| -> Response {
        if desktop {
            let line = if q == "slack=connected" {
                "Slack is connected. Go back to GTM Engineers."
            } else {
                "Slack didn't connect. Go back to GTM Engineers and try again."
            };
            return (
                [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                format!("<!doctype html><meta charset=\"utf-8\"><title>GTM Engineers</title><body style=\"font:16px -apple-system,system-ui,sans-serif;display:flex;height:90vh;align-items:center;justify-content:center;color:#26262b\">{line}</body>"),
            )
                .into_response();
        }
        let origin = std::env::var("APP_URL")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| super::public::origin_of(&h));
        Redirect::to(&format!(
            "{}/agent?open=flows:connections&{q}",
            origin.trim_end_matches('/')
        ))
        .into_response()
    };
    if q.get("error").is_some_and(|e| !e.is_empty()) {
        return back("slack=cancelled".into());
    }
    let code = q.get("code").cloned().unwrap_or_default();
    let state = q.get("state").cloned().unwrap_or_default();
    match S::finish_install(&api.db, &code, &state).await {
        Ok(_) => back("slack=connected".into()),
        Err(m) => back(format!(
            "slack_error={}",
            url::form_urlencoded::byte_serialize(super::actions::public_message(&m).as_bytes())
                .collect::<String>()
                .replace('+', "%20")
        )),
    }
}

fn hdr<'a>(h: &'a HeaderMap, k: &str) -> Option<&'a str> {
    h.get(k).and_then(|v| v.to_str().ok())
}

/// POST /api/slack/events: Slack's Events API.
pub async fn events(State(api): State<Api>, h: HeaderMap, body: Bytes) -> Response {
    let raw = String::from_utf8_lossy(&body).into_owned();
    let j: Value = match serde_json::from_str(if raw.is_empty() { "{}" } else { &raw }) {
        Ok(j) => j,
        Err(_) => return text(StatusCode::BAD_REQUEST, "bad body"),
    };
    let team = j["team_id"]
        .as_str()
        .or(j["event"]["team"].as_str())
        .unwrap_or("");
    let ok = S::verified_for_team(
        &api.db,
        &raw,
        hdr(&h, "x-slack-request-timestamp"),
        hdr(&h, "x-slack-signature"),
        team,
        j["type"] == "url_verification",
    )
    .await;
    if !ok {
        return text(StatusCode::UNAUTHORIZED, "bad signature");
    }
    // Slack retries when it thinks we were slow; each event id is handled once anyway (slack_events).
    match S::on_event(&api.db, &j).await {
        Ok(Some(c)) => Json(json!({ "challenge": c })).into_response(),
        Ok(None) => text(StatusCode::OK, ""),
        Err(e) => {
            eprintln!("[api/slack/events] {e}");
            text(StatusCode::INTERNAL_SERVER_ERROR, "")
        }
    }
}

/// POST /api/slack/interact: Allow / Deny on an agent's proposed action, or a Work item's button. Signed by Slack; the
/// decision runs as a job as the person who clicked. "Open in app" / "Edit in app" are links and do nothing here.
pub async fn interact(State(api): State<Api>, h: HeaderMap, body: Bytes) -> Response {
    let raw = String::from_utf8_lossy(&body).into_owned();
    let payload = url::form_urlencoded::parse(raw.as_bytes())
        .find(|(k, _)| k == "payload")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| "{}".into());
    let p: Value = match serde_json::from_str(&payload) {
        Ok(p) => p,
        Err(_) => return text(StatusCode::BAD_REQUEST, "bad body"),
    };
    let team = p["team"]["id"].as_str().unwrap_or("").to_owned();
    if !S::verified_for_team(
        &api.db,
        &raw,
        hdr(&h, "x-slack-request-timestamp"),
        hdr(&h, "x-slack-signature"),
        &team,
        false,
    )
    .await
    {
        return text(StatusCode::UNAUTHORIZED, "bad signature");
    }
    let act = &p["actions"][0];
    let choice = act["action_id"].as_str().unwrap_or("");
    let value = act["value"].as_str().unwrap_or("").to_owned();
    let user = p["user"]["id"].as_str().unwrap_or("").to_owned();
    let opts = || Opts {
        why: Some("asked"),
        many: true,
        ..Default::default()
    };
    let db = &api.db;
    if p["type"] != "block_actions" {
        return text(StatusCode::OK, "");
    }
    if choice == "work_primary" || choice == "work_secondary" {
        let co: Option<String> = sqlx::query_scalar("select p.company_id::text from slack_need_posts p join slack_installs i on i.team_id = p.team_id and i.company_id = p.company_id and i.removed_at is null where p.need_id = $1 and p.team_id = $2")
            .bind(&value).bind(&team).fetch_optional(db).await.ok().flatten();
        if let Some(co) = co {
            let channel = p["channel"]["id"]
                .as_str()
                .or(p["container"]["channel_id"].as_str())
                .unwrap_or("");
            let _ = enqueue(
                db,
                &co,
                "slack.workDecide",
                &json!({ "needId": value, "team": team, "user": user, "channel": channel,
                "choice": if choice == "work_primary" { "primary" } else { "secondary" } }),
                opts(),
            )
            .await;
        }
        return text(StatusCode::OK, "");
    }
    if choice != "allow" && choice != "deny" {
        return text(StatusCode::OK, "");
    }
    let co: Option<String> = sqlx::query_scalar("select a.company_id::text from slack_asks a join slack_installs i on i.team_id = a.team_id and i.company_id = a.company_id and i.removed_at is null where a.id = $1 and a.team_id = $2")
        .bind(&value).bind(&team).fetch_optional(db).await.ok().flatten();
    if let Some(co) = co {
        let _ = enqueue(
            db,
            &co,
            "slack.decide",
            &json!({ "askId": value, "team": team, "user": user, "choice": choice }),
            opts(),
        )
        .await;
    }
    text(StatusCode::OK, "")
}
