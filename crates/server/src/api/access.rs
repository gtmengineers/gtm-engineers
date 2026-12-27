//! The team (Node `app/api/access/members/route.ts`): anyone in the company sees it; owners and admins change it.
//! Email invites also send Supabase's invite email.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::access::{self as team, Patch, TeamError};
use gtm_auth::member::Role;
use serde_json::{Map, Value, json};

const LEVELS: [&str; 4] = ["none", "view", "edit", "approve"];
const AGENTS: [&str; 8] = [
    "search",
    "social",
    "newsletter",
    "outbound",
    "creatives",
    "pr",
    "abm",
    "ads",
];

fn clean_access(a: &Value) -> Value {
    let mut out = Map::new();
    if let Some(o) = a.as_object() {
        for (k, v) in o {
            let s = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            if AGENTS.contains(&k.as_str()) && LEVELS.contains(&s.as_str()) {
                out.insert(k.clone(), json!(s));
            }
        }
    }
    Value::Object(out)
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Owner => "owner",
        Role::Admin => "admin",
        Role::Member => "member",
    }
}

fn fail(e: TeamError) -> Response {
    match e {
        TeamError::Say(m) => error(StatusCode::BAD_REQUEST, &m),
        TeamError::Db(e) => {
            eprintln!("/api/access/members: {e}");
            error(StatusCode::BAD_REQUEST, "Something went wrong")
        }
    }
}

fn origin(api: &Api) -> String {
    std::env::var("APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| api.app_url.clone())
        .trim_end_matches('/')
        .to_owned()
}

pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let members = team::list_members(&api.db, &m.company_id).await?;
        let invites = if m.role == Role::Member {
            vec![]
        } else {
            team::list_invites(&api.db, &m.company_id).await?
        };
        let d = team::domain(&api.db, &m.company_id).await?;
        Ok::<_, TeamError>(json!({
            "me": { "email": m.user.email, "role": role_name(m.role) },
            "members": members, "invites": invites, "domain": d["domain"], "domain_join": d["domain_join"],
        }))
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}

pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change the team",
        );
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let role = b["role"]
        .as_str()
        .filter(|r| *r == "admin" || *r == "member")
        .unwrap_or("member");
    let card: Option<String> = b["card"].as_str().map(|c| c.chars().take(20).collect());
    let text = |k: &str| match &b[k] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let (db, co, by) = (&api.db, m.company_id.as_str(), m.user.email.as_str());
    let r: Result<Value, TeamError> = async {
        match b["action"].as_str().unwrap_or("") {
            "invite_email" => {
                let email = text("email");
                let access = clean_access(&b["access"]);
                let token = team::invite_email(db, co, &email, role, card.as_deref(), &access, by).await?;
                // Our own invite email; when it didn't go out, say why and hand back the join link.
                let local = by.split('@').next().unwrap_or("");
                let by_name = if !m.user.name.is_empty() && m.user.name.to_lowercase() != local { m.user.name.as_str() } else { "" };
                let o = origin(&api);
                let why = email_team_invite(&api, co, &token, email.trim(), &o, by, by_name, role, &access).await;
                let url = format!("{o}/join?t={}", gtm_areas::abm_linkedin::util::encode_uri_component(&token));
                Ok(match why {
                    None => json!({ "ok": true, "emailed": true }),
                    Some(why) => json!({ "ok": true, "emailed": false, "why": why, "url": url }),
                })
            }
            "relink" => {
                let token = team::relink_invite(db, co, &text("id"), by).await?;
                let url = format!("{}/join?t={}", origin(&api), gtm_areas::abm_linkedin::util::encode_uri_component(&token));
                Ok(json!({ "ok": true, "url": url }))
            }
            "invite_link" => {
                let (token, at) = team::create_invite_link(db, co, role, card.as_deref(), &clean_access(&b["access"]), by).await?;
                Ok(json!({ "ok": true, "url": format!("{}/join?t={token}", origin(&api)), "expires_at": at }))
            }
            "revoke" => {
                team::revoke_invite(db, co, &text("id")).await?;
                Ok(json!({ "ok": true }))
            }
            "update" => {
                let truthy = |v: &Value| !matches!(v, Value::Null | Value::Bool(false)) && v != "" && v != 0;
                let p = Patch {
                    role: truthy(&b["role"]).then(|| role.to_owned()),
                    card: b.get("card").map(|_| card.clone()),
                    access: truthy(&b["access"]).then(|| clean_access(&b["access"])),
                    name: b["name"].as_str().map(str::to_owned),
                };
                team::update_member(db, co, &text("email"), &p).await?;
                Ok(json!({ "ok": true }))
            }
            "remove" => {
                team::remove_member(db, co, &text("email")).await?;
                Ok(json!({ "ok": true }))
            }
            "domain_join" => {
                let on = matches!(&b["on"], Value::Bool(true))
                    || b["on"].as_f64().is_some_and(|n| n != 0.)
                    || b["on"].as_str().is_some_and(|s| !s.is_empty())
                    || b["on"].is_object()
                    || b["on"].is_array();
                team::set_domain_join(db, co, on).await?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(TeamError::Say("\u{0}unknown".into())),
        }
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(TeamError::Say(m)) if m == "\u{0}unknown" => {
            error(StatusCode::BAD_REQUEST, "Unknown action")
        }
        Err(e) => fail(e),
    }
}

/// Send our team invite (the app's `emailTeamInvite`): None when it went out, else why not (also kept on the invite).
#[allow(clippy::too_many_arguments)]
async fn email_team_invite(
    api: &Api,
    ws: &str,
    token: &str,
    email: &str,
    origin: &str,
    by: &str,
    by_name: &str,
    role: &str,
    access: &Value,
) -> Option<String> {
    let workspace: Option<String> =
        sqlx::query_scalar("select name from workspaces where id::text = $1")
            .bind(ws)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    let expires: Option<String> = sqlx::query_scalar(
        "select to_char(expires_at at time zone 'America/New_York', 'FMMonth FMDD') from invites where workspace_id::text = $1 and email = $2 and used_at is null and not revoked order by created_at desc limit 1",
    )
    .bind(ws)
    .bind(email.to_lowercase())
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    let expires = expires.unwrap_or_else(|| {
        (chrono::Utc::now() + chrono::Duration::days(14))
            .with_timezone(&chrono_tz_ny())
            .format("%B %-d")
            .to_string()
    });
    let join_url = format!(
        "{origin}/join?t={}",
        gtm_areas::abm_linkedin::util::encode_uri_component(token)
    );
    let workspace = workspace
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| "your team".into());
    let (subject, text) = team::team_invite_email(&team::TeamInvite {
        workspace: &workspace,
        by,
        by_name,
        role,
        access,
        join_url: &join_url,
        expires: &expires,
    });
    // Each invite has its own link, so its own email.
    let once = gtm_areas::b::mail::Once {
        company: ws,
        kind: "email.invite",
        target: &email.to_lowercase(),
        rev: &team::hash_token(token),
        who: gtm_db::effects::Who::approval(None, format!("invite:{by}")),
    };
    let why =
        gtm_areas::b::mail::send_once_said(&api.db, &once, &[email.to_owned()], &subject, &text)
            .await
            .err();
    team::mark_invite_email(&api.db, ws, token, why.as_deref()).await;
    why
}

/// New York's offset now (EST/EDT by the US rule), for the expiry date when the invite row can't be read.
fn chrono_tz_ny() -> chrono::FixedOffset {
    let off = jiff::tz::TimeZone::get("America/New_York")
        .map(|tz| tz.to_offset(jiff::Timestamp::now()).seconds())
        .unwrap_or(-5 * 3600);
    chrono::FixedOffset::east_opt(off)
        .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).expect("utc"))
}

/// The company switcher (Node `app/api/access/companies/route.ts`): GET the companies this person is in; POST {id}
/// picks one (the `gtm_company` cookie, a year).
pub async fn companies_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let Ok(m) = api.member(&headers).await else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Sign in first", "companies": [] })),
        )
            .into_response();
    };
    match gtm_auth::member::companies(&api.db, &m.user.email).await {
        Ok(rows) => Json(json!({
            "current": m.company_id,
            "companies": rows.iter().map(|(id, name, _)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => {
            eprintln!("/api/access/companies: {e}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
        }
    }
}

pub async fn companies_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let Ok(m) = api.member(&headers).await else {
        return error(StatusCode::UNAUTHORIZED, "Sign in first");
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let id = b["id"].as_str().unwrap_or("");
    let rows = match gtm_auth::member::companies(&api.db, &m.user.email).await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("/api/access/companies: {e}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
        }
    };
    let Some((_, name, _)) = rows.iter().find(|r| r.0 == id) else {
        return error(StatusCode::FORBIDDEN, "You're not on that company");
    };
    let _ = sqlx::query(
        "update members set last_active = now() where workspace_id::text = $1 and email = $2",
    )
    .bind(id)
    .bind(&m.user.email)
    .execute(&api.db)
    .await;
    // Secure when the request came over https, or on the hosted app (FLY_APP_NAME), as the app does.
    let secure = std::env::var("FLY_APP_NAME").is_ok_and(|v| !v.is_empty())
        || headers
            .get("x-forwarded-proto")
            .is_some_and(|p| p.as_bytes() == b"https");
    let cookie = format!(
        "{}={id}; Path=/; Max-Age={}; HttpOnly; SameSite=Lax{}",
        gtm_auth::member::COMPANY_COOKIE,
        365 * 24 * 3600,
        if secure { "; Secure" } else { "" }
    );
    (
        [(axum::http::header::SET_COOKIE, cookie)],
        Json(json!({ "ok": true, "name": name })),
    )
        .into_response()
}
