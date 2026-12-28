//! Skills (Node `app/api/skills/route.ts`): the list (ours + the team's), one with its SKILL.md and versions; admins
//! save and remove. Play requests (`app/api/plays/requests`, `app/api/plays/who`): a company asks for a play in words.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_auth::member::{Access, Role};
use gtm_tools::skills::{self, SaveError};
use serde_json::{Value, json};
use std::collections::HashMap;

fn oops(e: impl std::fmt::Display) -> Response {
    eprintln!("/api/skills: {e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Some(slug) = q.get("slug") {
        let one = match skills::get(&api.db, &m.company_id, slug).await {
            Ok(Some(v)) => v,
            Ok(None) => return error(StatusCode::NOT_FOUND, &format!("No skill called {slug}")),
            Err(e) => return oops(e),
        };
        let versions: Vec<Value> = match sqlx::query_scalar(
            r#"select jsonb_build_object('version', v.version, 'saved_by', v.saved_by, 'saved_at', to_char(v.saved_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))
                 from skills s join skill_versions v on v.skill_id = s.id where s.company_id::text = $1 and s.slug = $2 order by v.version desc"#,
        )
        .bind(&m.company_id)
        .bind(slug)
        .fetch_all(&api.db)
        .await
        {
            Ok(v) => v,
            Err(e) => return oops(e),
        };
        let mut v = one;
        v["versions"] = json!(versions);
        return Json(v).into_response();
    }
    match skills::list(&api.db, &m.company_id).await {
        Ok(list) => Json(json!({ "skills": list, "mcpUrl": format!("{}/api/mcp", api.app_url), "admin": m.role != Role::Member }))
            .into_response(),
        Err(e) => oops(e),
    }
}

/// A skill's text from its link. Only GitHub's plain-text host is ever opened (`skills::addresses`).
async fn fetch(link: &str) -> Result<String, &'static str> {
    let at = skills::addresses(link);
    if at.is_empty() {
        return Err("Paste a link to a skill on GitHub or skills.sh, or paste the skill's text");
    }
    let http = gtm_providers::safe_fetch::public_client(std::time::Duration::from_secs(15));
    let mut reached = false;
    for u in at {
        let Ok(mut r) = http.get(&u).send().await else {
            continue;
        };
        reached = true;
        if !r.status().is_success() {
            continue;
        }
        let mut body = Vec::new();
        while let Ok(Some(part)) = r.chunk().await {
            body.extend_from_slice(&part);
            if body.len() > skills::MAX_CHARS * 4 {
                break;
            }
        }
        return Ok(String::from_utf8_lossy(&body).into_owned());
    }
    Err(if reached {
        "There's no skill at that link. Open the skill's SKILL.md file on GitHub and paste that link"
    } else {
        "Couldn't reach GitHub. Check your internet and try again, or paste the skill's text"
    })
}

pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let text = |k: &str| match &b[k] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    match b["action"].as_str() {
        // A skill read before anything is saved: from a link, or from text the person pasted or wrote.
        Some("read") => {
            let md = match text("url") {
                u if u.trim().is_empty() => text("markdown"),
                u => match fetch(&u).await {
                    Ok(md) => md,
                    Err(m) => return error(StatusCode::BAD_REQUEST, m),
                },
            };
            match skills::ready(&md) {
                Ok(v) => Json(v).into_response(),
                Err(m) => error(StatusCode::BAD_REQUEST, &m),
            }
        }
        Some("save") => {
            if m.role == Role::Member {
                return error(StatusCode::FORBIDDEN, "Ask an admin to add skills");
            }
            match skills::save(&api.db, &m.company_id, &text("markdown"), &m.user.email).await {
                Ok(v) => Json(v).into_response(),
                Err(SaveError::Bad(msg)) => error(StatusCode::BAD_REQUEST, &msg),
                Err(SaveError::Db(e)) => oops(e),
            }
        }
        Some("archive") => {
            if m.role == Role::Member {
                return error(StatusCode::FORBIDDEN, "Only an admin can remove a skill");
            }
            match sqlx::query("update skills set archived_at = now() where company_id::text = $1 and slug = $2 and archived_at is null")
                .bind(&m.company_id)
                .bind(text("slug"))
                .execute(&api.db)
                .await
            {
                Ok(r) if r.rows_affected() == 0 => {
                    error(StatusCode::BAD_REQUEST, "Only the team's own skills can be removed")
                }
                Ok(_) => Json(json!({ "ok": true })).into_response(),
                Err(e) => oops(e),
            }
        }
        _ => error(StatusCode::BAD_REQUEST, "Unknown request"),
    }
}

fn agent_of(v: Option<&str>) -> &'static str {
    if v == Some("abm") { "abm" } else { "outbound" }
}

const REQUEST: &str = r#"jsonb_build_object('id', id, 'workspace_id', workspace_id, 'agent', agent, 'text', text, 'by_email', by_email,
    'status', status, 'play_id', play_id, 'created_at', to_char(created_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
    'updated_at', to_char(updated_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))"#;

/// GET /api/plays/requests?agent=outbound|abm: the company's own asks, newest first (50). No access → [] (as Node).
pub async fn requests_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let agent = agent_of(q.get("agent").map(String::as_str));
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require(agent, Access::View) {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        return (status, [("content-type", "application/json")], e.body()).into_response();
    }
    match sqlx::query_scalar::<_, Value>(&format!(
        "select {REQUEST} from play_requests where workspace_id::text = $1 and agent = $2 order by created_at desc limit 50"
    ))
    .bind(&m.company_id)
    .bind(agent)
    .fetch_all(&api.db)
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops(e),
    }
}

/// POST /api/plays/requests {agent, text}: a new ask for the company's owners and admins.
pub async fn requests_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let Ok(b) = serde_json::from_slice::<Value>(&body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let agent = agent_of(b["agent"].as_str());
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require(agent, Access::Edit) {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        return (status, [("content-type", "application/json")], e.body()).into_response();
    }
    let text: String = match &b["text"] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
    .trim()
    .chars()
    .take(2000)
    .collect();
    if text.chars().count() < 8 {
        return error(StatusCode::BAD_REQUEST, "Say what the play should do");
    }
    match sqlx::query_scalar::<_, Value>(&format!(
        "insert into play_requests (workspace_id, agent, text, by_email, play_id) values ($1::uuid, $2, $3, $4, null) returning {REQUEST}"
    ))
    .bind(&m.company_id)
    .bind(agent)
    .bind(&text)
    .bind(&m.user.email)
    .fetch_one(&api.db)
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

/// GET /api/plays/who: whether this person builds plays (owners and admins, with sign-in on).
pub async fn plays_who(State(api): State<Api>, headers: HeaderMap) -> Response {
    let on = api.auth.on();
    match api.member(&headers).await {
        Ok(m) => Json(json!({ "builder": m.can_build_plays(on) })).into_response(),
        Err(_) if on => error(StatusCode::UNAUTHORIZED, "Sign in first"),
        Err(_) => Json(json!({ "builder": false })).into_response(),
    }
}
