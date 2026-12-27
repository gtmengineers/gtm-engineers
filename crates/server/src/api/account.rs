//! Settings › Account, Organization and "Use GTM Engineers from your AI" (Node `app/api/{account,org,agent-access}`,
//! `pipeline/org.ts`): who you are and your workspaces, the organization (name, logo, workspaces, transfer ownership),
//! and the AI apps signed in to this company with what they did lately.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::member::{COMPANY_COOKIE, Role};
use serde_json::{Value, json};

const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Owner => "owner",
        Role::Admin => "admin",
        Role::Member => "member",
    }
}
fn oops(e: impl std::fmt::Display) -> Response {
    eprintln!("/api/account: {e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}
fn body(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// The person's memberships with their typed name: (workspace, company, role, name).
async fn memberships(
    api: &Api,
    email: &str,
) -> Result<Vec<(String, String, String, Option<String>)>, sqlx::Error> {
    sqlx::query_as(
        "select m.workspace_id::text, coalesce(w.name, 'Workspace'), m.role, m.name from members m join workspaces w on w.id = m.workspace_id
          where m.email = $1 and w.status = 'approved' and not w.paused order by m.last_active desc nulls last, m.joined_at desc nulls last",
    )
    .bind(email.trim().to_lowercase())
    .fetch_all(&api.db)
    .await
}

/// GET /api/account
pub async fn account_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    if matches!(*api.auth, gtm_auth::member::Auth::Own) {
        return super::own_signin::account_get(&api, &headers).await;
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let domain: String = sqlx::query_scalar::<_, Option<String>>(
        "select domain from workspaces where id::text = $1",
    )
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten()
    .flatten()
    .unwrap_or_default();
    if !api.auth.on() {
        let name = if m.company_name.is_empty() {
            "This workspace".to_owned()
        } else {
            m.company_name.clone()
        };
        return Json(json!({ "email": m.user.email, "name": m.user.name, "current": m.company_id, "domain": domain,
                            "workspaces": [{ "id": m.company_id, "name": name, "role": role_name(m.role) }] }))
        .into_response();
    }
    let rows = match memberships(&api, &m.user.email).await {
        Ok(r) => r,
        Err(e) => return oops(e),
    };
    // A real name only: what they typed when joining, else their sign-in account's, never the email.
    let typed = rows
        .iter()
        .find(|r| r.0 == m.company_id)
        .and_then(|r| r.3.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| {
            rows.iter()
                .find_map(|r| r.3.clone().filter(|n| !n.is_empty()))
        })
        .unwrap_or_default();
    let local = m.user.email.split('@').next().unwrap_or("");
    let account = if !m.user.name.is_empty() && m.user.name.to_lowercase() != local {
        m.user.name.clone()
    } else {
        String::new()
    };
    Json(json!({
        "email": m.user.email, "name": if typed.is_empty() { account } else { typed }, "current": m.company_id, "domain": domain,
        "workspaces": rows.iter().map(|r| json!({ "id": r.0, "name": r.1, "role": r.2 })).collect::<Vec<_>>(),
    }))
    .into_response()
}

fn company_cookie(api: &Api, headers: &HeaderMap, id: &str) -> String {
    let secure = api.app_url.starts_with("https:")
        || headers
            .get("x-forwarded-proto")
            .is_some_and(|p| p.as_bytes() == b"https");
    format!(
        "{COMPANY_COOKIE}={id}; Path=/; Max-Age={}; HttpOnly; SameSite=Lax{}",
        365 * 24 * 3600,
        if secure { "; Secure" } else { "" }
    )
}

/// POST /api/account {workspace}: switch to it (marks it as just used and sets the switcher's cookie).
pub async fn account_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    if matches!(*api.auth, gtm_auth::member::Auth::Own) {
        return super::own_signin::account_post(&api, &headers, &b).await;
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let id = text(&body(&b)["workspace"]);
    if !api.auth.on() {
        return Json(json!({ "ok": id == m.company_id })).into_response();
    }
    match memberships(&api, &m.user.email).await {
        Ok(rows) if rows.iter().any(|r| r.0 == id) => {}
        Ok(_) => return error(StatusCode::FORBIDDEN, "You're not in that workspace"),
        Err(e) => return oops(e),
    }
    let _ = sqlx::query(
        "update members set last_active = now() where workspace_id::text = $1 and email = $2",
    )
    .bind(&id)
    .bind(m.user.email.to_lowercase())
    .execute(&api.db)
    .await;
    (
        [(header::SET_COOKIE, company_cookie(&api, &headers, &id))],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

/// (org id, workspace name, org name, org logo, owner email)
async fn org_of(
    api: &Api,
    ws: &str,
) -> Result<
    (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    ),
    sqlx::Error,
> {
    sqlx::query_as("select coalesce(org_id, id)::text, name, org_name, org_logo, owner_email from workspaces where id::text = $1")
        .bind(ws)
        .fetch_one(&api.db)
        .await
}

/// GET /api/org
pub async fn org_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let (org, name, org_name, logo, owner) = org_of(&api, &m.company_id).await?;
        let email = m.user.email.to_lowercase();
        let list: Vec<Value> = sqlx::query_scalar(&format!(
            "select json_build_object('id', w.id, 'name', w.name, 'created_at', to_char(w.created_at at time zone 'utc', {ISO}), 'role', m.role,
                'members', (select count(*)::int from members x where x.workspace_id = w.id and x.joined_at is not null))
               from workspaces w left join members m on m.workspace_id = w.id and m.email = $2
              where coalesce(w.org_id, w.id)::text = $1 order by w.created_at"
        ))
        .bind(&org)
        .bind(&email)
        .fetch_all(&api.db)
        .await?;
        let people: Vec<Value> = sqlx::query_scalar(
            "select json_build_object('email', email, 'name', name, 'role', role) from members
              where workspace_id::text = $1 and email <> $2 and joined_at is not null order by name, email",
        )
        .bind(&m.company_id)
        .bind(&email)
        .fetch_all(&api.db)
        .await?;
        // Sign-in off: you own the workspace you're in.
        let workspaces: Vec<Value> = list
            .into_iter()
            .map(|mut w| {
                let current = w["id"] == json!(m.company_id);
                w["current"] = json!(current);
                if current && w["role"].is_null() {
                    w["role"] = json!(role_name(m.role));
                    w["members"] = json!(w["members"].as_i64().unwrap_or(0).max(1));
                }
                w
            })
            .collect();
        Ok::<_, sqlx::Error>(json!({
            "org": { "id": org, "name": org_name.filter(|n| !n.is_empty()).unwrap_or(name), "logo": logo, "owner": owner },
            "workspaces": workspaces, "people": people, "me": { "email": m.user.email, "role": role_name(m.role) }, "can_switch": api.auth.on(),
        }))
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops(e),
    }
}

/// POST /api/org {action: transfer | update | create_workspace}
pub async fn org_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let action = b["action"].as_str();
    if action == Some("transfer") {
        if m.role != Role::Owner {
            return error(StatusCode::FORBIDDEN, "Only the owner can do this");
        }
    } else if m.role == Role::Member {
        return error(StatusCode::FORBIDDEN, "Owners and admins only");
    }
    let say = |msg: &str| error(StatusCode::BAD_REQUEST, msg);
    let (org, ..) = match org_of(&api, &m.company_id).await {
        Ok(o) => o,
        Err(e) => return say(&e.to_string()),
    };
    let r: Result<Value, String> = async {
        let db = |e: sqlx::Error| e.to_string();
        match b["action"].as_str() {
            Some("transfer") => {
                let target = text(&b["email"]).trim().to_lowercase();
                let me = m.user.email.to_lowercase();
                if target.is_empty() || target == me {
                    return Err("Choose a person".into());
                }
                let here: Option<i32> = sqlx::query_scalar("select 1 from members where workspace_id::text = $1 and email = $2 and joined_at is not null")
                    .bind(&m.company_id).bind(&target).fetch_optional(&api.db).await.map_err(db)?;
                if here.is_none() {
                    return Err("They need to be a member here first".into());
                }
                let mut tx = api.db.begin().await.map_err(db)?;
                let ids: Vec<uuid::Uuid> = sqlx::query_scalar("select id from workspaces where coalesce(org_id, id)::text = $1")
                    .bind(&org).fetch_all(&mut *tx).await.map_err(db)?;
                sqlx::query("update members set role = 'admin', card = null where workspace_id = any($1) and email = $2 and role = 'owner'")
                    .bind(&ids).bind(&me).execute(&mut *tx).await.map_err(db)?;
                sqlx::query("update members set role = 'owner', card = null where workspace_id = any($1) and email = $2")
                    .bind(&ids).bind(&target).execute(&mut *tx).await.map_err(db)?;
                sqlx::query("update workspaces set owner_email = $2 where id = any($1)")
                    .bind(&ids).bind(&target).execute(&mut *tx).await.map_err(db)?;
                tx.commit().await.map_err(db)?;
                Ok(json!({ "ok": true }))
            }
            Some("update") => {
                let name = b.get("name").filter(|v| !v.is_null()).map(|v| text(v).trim().chars().take(80).collect::<String>());
                if name.as_deref() == Some("") {
                    return Err("Name the organization".into());
                }
                let logo: Option<Option<String>> = match b.get("logo") {
                    None => None,
                    Some(Value::Null) => Some(None),
                    Some(v) => Some(Some(text(v)).filter(|s| !s.is_empty())),
                };
                if let Some(Some(l)) = &logo {
                    let ok = l.starts_with("https://")
                        || ["png", "jpeg", "webp", "svg+xml"].iter().any(|t| l.starts_with(&format!("data:image/{t};base64,")));
                    if !ok {
                        return Err("The logo must be an image".into());
                    }
                    if l.chars().count() > 300_000 {
                        return Err("Logo up to 200 KB".into());
                    }
                }
                if let Some(n) = name {
                    sqlx::query("update workspaces set org_name = $2 where coalesce(org_id, id)::text = $1").bind(&org).bind(n).execute(&api.db).await.map_err(db)?;
                }
                if let Some(l) = logo {
                    sqlx::query("update workspaces set org_logo = $2 where coalesce(org_id, id)::text = $1").bind(&org).bind(l).execute(&api.db).await.map_err(db)?;
                }
                Ok(json!({ "ok": true }))
            }
            Some("create_workspace") => {
                let name: String = text(&b["name"]).trim().chars().take(80).collect();
                if name.is_empty() {
                    return Err("Name the workspace".into());
                }
                let taken: Option<i32> = sqlx::query_scalar("select 1 from workspaces where coalesce(org_id, id)::text = $1 and lower(name) = lower($2)")
                    .bind(&org).bind(&name).fetch_optional(&api.db).await.map_err(db)?;
                if taken.is_some() {
                    return Err("A workspace has that name".into());
                }
                let me = m.user.email.to_lowercase();
                let mut tx = api.db.begin().await.map_err(db)?;
                let n: Value = sqlx::query_scalar(&format!(
                    "insert into workspaces (name, org_id, org_name, org_logo, status, approved_at, approved_by, domain, owner_email)
                     select $2, $1::uuid, org_name, org_logo, status, now(), $3, domain, $3 from workspaces where id::text = $4
                     returning jsonb_build_object('id', id, 'name', name, 'created_at', to_char(created_at at time zone 'utc', {ISO}))"
                ))
                .bind(&org).bind(&name).bind(&me).bind(&m.company_id).fetch_one(&mut *tx).await.map_err(db)?;
                sqlx::query("insert into members (workspace_id, email, name, role, joined_at, last_active) values ($1::uuid, $2, $3, 'owner', now(), null) on conflict do nothing")
                    .bind(n["id"].as_str()).bind(&me).bind(&m.user.name).execute(&mut *tx).await.map_err(db)?;
                tx.commit().await.map_err(db)?;
                Ok(n)
            }
            _ => Err("\u{0}unknown".into()),
        }
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) if e == "\u{0}unknown" => say("Unknown action"),
        Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e),
    }
}

/// GET /api/agent-access: the MCP address, AI apps signed in to this company, and their recent actions.
pub async fn agent_access_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let apps: Vec<Value> = sqlx::query_scalar(&format!(
            "select jsonb_build_object('id', g.id, 'app', c.name, 'email', g.email, 'scopes', g.scopes,
                'last_used_at', to_char(g.last_used_at at time zone 'utc', {ISO}), 'created_at', to_char(g.created_at at time zone 'utc', {ISO}))
               from oauth_grants g join oauth_clients c on c.id = g.client_id
              where g.workspace_id::text = $1 and g.revoked_at is null and g.refresh_expires_at > now() order by coalesce(g.last_used_at, g.created_at) desc"
        ))
        .bind(&m.company_id)
        .fetch_all(&api.db)
        .await?;
        let actions: Vec<Value> = sqlx::query_scalar(&format!(
            "select jsonb_build_object('actor', actor, 'via', via, 'tool', tool, 'writes', writes, 'ok', ok, 'error', error, 'ms', ms,
                'created_at', to_char(created_at at time zone 'utc', {ISO}))
               from action_audit where workspace_id::text = $1 order by created_at desc limit 20"
        ))
        .bind(&m.company_id)
        .fetch_all(&api.db)
        .await?;
        Ok::<_, sqlx::Error>(
            json!({ "mcpUrl": format!("{}/api/mcp", api.app_url), "apps": apps, "actions": actions, "me": m.user.email, "admin": m.role != Role::Member }),
        )
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops(e),
    }
}

/// POST /api/agent-access {action: disconnect, id}: an admin, or the person who approved that app.
pub async fn agent_access_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body(&b);
    let id = text(&b["id"]);
    if b["action"] != "disconnect" || id.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Unknown request");
    }
    let who: Option<String> = match sqlx::query_scalar(
        "select email from oauth_grants where id::text = $1 and workspace_id::text = $2",
    )
    .bind(&id)
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    {
        Ok(w) => w,
        Err(e) => return oops(e),
    };
    let Some(who) = who else {
        return error(StatusCode::NOT_FOUND, "That app isn't connected");
    };
    if m.role == Role::Member && who != m.user.email {
        return error(
            StatusCode::FORBIDDEN,
            "Only an admin or the person who connected it can disconnect it",
        );
    }
    match sqlx::query("update oauth_grants set revoked_at = now() where id::text = $1 and workspace_id::text = $2")
        .bind(&id)
        .bind(&m.company_id)
        .execute(&api.db)
        .await
    {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => oops(e),
    }
}

/// POST /api/account/password: a new password, the hosted sign-in's (Supabase). Off with our own sign-in, which has
/// no passwords (the app answers the same).
pub async fn password(State(api): State<Api>) -> Response {
    if !api.auth.on() {
        return error(StatusCode::BAD_REQUEST, "Sign-in isn't switched on here");
    }
    error(StatusCode::NOT_FOUND, "Not found")
}
