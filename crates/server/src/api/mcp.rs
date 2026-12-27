//! Remote MCP for the customer's own AI (Claude Code, Cursor, ChatGPT, our CLI): a sign-in (`gtmo_…`) or a workspace
//! API key (`gtm_…`). Stateless Streamable HTTP with JSON responses: every request is answered on its own.
//! Ported from `app/api/mcp/route.ts` + `callerFrom` (`pipeline/agent-access/oauth.ts`).

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_mcp::access::{ALL_AGENTS, Who};
use gtm_mcp::{Outside, Server};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

pub struct Caller {
    pub workspace_id: String,
    pub outside: Outside,
    /// The in-app assistant's chat (a thread pass): every tool call is logged to it.
    pub thread: Option<String>,
    id: String,
    touch: &'static str,
}

fn sha(t: &str) -> String {
    Sha256::digest(t.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

const PASS: &str = "gtmt_";
fn pass_secret() -> String {
    let e = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    e("MCP_THREAD_SECRET")
        .or_else(|| e("SHARED_SALT"))
        .unwrap_or_default()
}
fn pass_sign(body: &str, key: &str) -> String {
    use base64::Engine as _;
    use hmac::{Hmac, Mac};
    let Ok(mut m) = Hmac::<Sha256>::new_from_slice(key.as_bytes()) else {
        return String::new();
    };
    m.update(format!("thread-pass:{body}").as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(m.finalize().into_bytes())
}

/// A short pass for the in-app assistant (the app's `makeThreadPass`): one company, one chat, 15 minutes, read and
/// draft only. None when the server has no secret to sign with.
pub fn make_thread_pass(ws: &str, thread: &str, minutes: i64, now_ms: i64) -> Option<String> {
    pass_with(&pass_secret(), ws, thread, minutes, now_ms)
}
fn pass_with(key: &str, ws: &str, thread: &str, minutes: i64, now_ms: i64) -> Option<String> {
    use base64::Engine as _;
    if key.is_empty() {
        return None;
    }
    // JSON.stringify's order: w, t, e.
    let body = format!(
        r#"{{"w":{},"t":{},"e":{}}}"#,
        json!(ws),
        json!(thread),
        now_ms + minutes * 60_000
    );
    let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(body);
    Some(format!("{PASS}{body}.{}", pass_sign(&body, key)))
}

/// The (company, thread) a pass is for; None when it isn't one, was changed, or has run out (the app's `readThreadPass`).
pub fn read_thread_pass(token: &str, now_ms: i64) -> Option<(String, String)> {
    read_with(&pass_secret(), token, now_ms)
}
fn read_with(key: &str, token: &str, now_ms: i64) -> Option<(String, String)> {
    use base64::Engine as _;
    use subtle::ConstantTimeEq;
    let rest = token.strip_prefix(PASS).filter(|_| !key.is_empty())?;
    let mut parts = rest.split('.');
    let (body, sig) = (parts.next()?, parts.next()?);
    if body.is_empty() || sig.is_empty() {
        return None;
    }
    let want = pass_sign(body, key);
    if want.len() != sig.len() || !bool::from(want.as_bytes().ct_eq(sig.as_bytes())) {
        return None;
    }
    let p: Value = serde_json::from_slice(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(body)
            .ok()?,
    )
    .ok()?;
    let (w, t, e) = (p["w"].as_str()?, p["t"].as_str()?, p["e"].as_f64()?);
    (e >= now_ms as f64).then(|| (w.to_owned(), t.to_owned()))
}

/// Who is calling, from the Authorization header; `None` when missing, unknown, expired or revoked.
pub async fn caller(api: &Api, headers: &HeaderMap) -> Option<Caller> {
    let db = &api.db;
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let t = raw.trim();
    let t = if t.len() > 7 && t[..7].eq_ignore_ascii_case("bearer ") {
        t[7..].trim()
    } else {
        t
    };
    if t.starts_with("gtmo_") {
        let r = sqlx::query(
            "select g.id::text as id, g.workspace_id::text as ws, g.email, g.scopes, c.name as app from oauth_grants g
             join oauth_clients c on c.id = g.client_id where g.access_hash = $1 and g.revoked_at is null and g.access_expires_at >= now()",
        )
        .bind(sha(t))
        .fetch_optional(db)
        .await
        .ok()??;
        // Checked on every call, not just at sign-in: someone removed from the company loses their AI's access at
        // once, and the grant ends.
        let (ws, email, id): (String, String, String) = (r.get("ws"), r.get("email"), r.get("id"));
        let Some(member) = member_now(api, &ws, Some(&email)).await else {
            let _ = sqlx::query("update oauth_grants set revoked_at = now() where id::text = $1 and revoked_at is null")
                .bind(&id)
                .execute(db)
                .await;
            return None;
        };
        return Some(Caller {
            workspace_id: ws,
            outside: Outside {
                scopes: r.get("scopes"),
                actor: email,
                via: format!("app:{}", r.get::<String, _>("app")),
                member: Some(member),
            },
            thread: None,
            id: r.get("id"),
            touch: "update oauth_grants set last_used_at = now() where id::text = $1",
        });
    }
    if t.starts_with(PASS) {
        let (ws, thread) = read_thread_pass(t, chrono::Utc::now().timestamp_millis())?;
        // The thread must belong to that company (the pass can't be pointed at someone else's chat).
        let ok: Option<i32> = sqlx::query_scalar(
            "select 1 from agent_threads where id::text = $1 and workspace_id::text = $2",
        )
        .bind(&thread)
        .bind(&ws)
        .fetch_optional(db)
        .await
        .ok()?;
        ok?;
        return Some(Caller {
            workspace_id: ws,
            outside: Outside {
                scopes: vec!["read".into(), "draft".into()],
                actor: "Outbound assistant".into(),
                via: "thread".into(),
                member: None,
            },
            id: format!("thread:{thread}"),
            thread: Some(thread),
            touch: "select $1::text",
        });
    }
    if t.starts_with("gtm_") {
        let r = sqlx::query(
            "select id::text as id, workspace_id::text as ws, name, prefix, scopes, created_by, budget_id from api_keys
             where hash = $1 and revoked_at is null and (expires_at is null or expires_at >= now())",
        )
        .bind(sha(t))
        .fetch_optional(db)
        .await
        .ok()??;
        // A key acts as the person who made it: refused once they've left, and never more than their own access.
        let ws: String = r.get("ws");
        let by: Option<String> = r.try_get("created_by").ok().flatten();
        let member = member_now(api, &ws, by.as_deref()).await?;
        pays_from_key(r.get("budget_id"), r.get("name"));
        return Some(Caller {
            workspace_id: ws,
            outside: Outside {
                scopes: r.get("scopes"),
                actor: r.get("name"),
                via: format!("key:{}", r.get::<String, _>("prefix")),
                member: Some(member),
            },
            thread: None,
            id: r.get("id"),
            touch: "update api_keys set last_used_at = now() where id::text = $1",
        });
    }
    None
}

/// What a key's requests cost is paid from the budget the key names.
pub fn pays_from_key(budget: Option<String>, name: String) {
    if let Some(b) = budget {
        gtm_providers::spend::note_pays_from(&b, &format!("The API key “{name}”"));
    }
}

/// The person's membership as it is now (the app's `memberNow`), or None when they've been removed or the company is
/// paused. Without sign-in everyone is the owner; our own sign-in reads `memberships`; Supabase sign-in reads `members`.
pub async fn member_now(api: &Api, ws: &str, email: Option<&str>) -> Option<Who> {
    use gtm_auth::member::Auth;
    gtm_providers::spend::note_company(ws);
    if let Some(e) = email {
        gtm_providers::spend::note_person(e);
    }
    let all = || {
        ALL_AGENTS
            .iter()
            .map(|a| (*a).to_owned())
            .collect::<Vec<_>>()
    };
    if !super::public::sign_in_on(api) {
        return Some(Who {
            email: email.unwrap_or("owner").to_owned(),
            role: "owner".into(),
            access: json!({}),
            agents: all(),
        });
    }
    let email = email.filter(|e| e.contains('@'))?.to_lowercase();
    if matches!(*api.auth, Auth::Own) {
        let r: (String, String, Option<Vec<String>>) = sqlx::query_as(
            "select u.email, m.role, w.agents from users u join memberships m on m.user_id = u.id and m.scope = 'company' and m.scope_id::text = $1
               join workspaces w on w.id::text = $1 where lower(u.email) = $2 and not coalesce(w.paused, false)",
        )
        .bind(ws)
        .bind(&email)
        .fetch_optional(&api.db)
        .await
        .ok()??;
        let (email, role, agents) = r;
        let access = if role == "viewer" {
            Value::Object(
                ALL_AGENTS
                    .iter()
                    .map(|a| ((*a).to_owned(), json!("view")))
                    .collect(),
            )
        } else {
            json!({})
        };
        let role = match role.as_str() {
            "owner" => "owner",
            "editor" => "admin",
            _ => "member",
        };
        return Some(Who {
            email,
            role: role.into(),
            access,
            agents: agents.unwrap_or_else(all),
        });
    }
    let r: (String, String, Option<Value>, Option<Vec<String>>) = sqlx::query_as(
        "select m.email, m.role, m.access, w.agents from members m join workspaces w on w.id = m.workspace_id
          where m.workspace_id::text = $1 and m.email = $2 and w.status = 'approved' and not w.paused",
    )
    .bind(ws)
    .bind(&email)
    .fetch_optional(&api.db)
    .await
    .ok()??;
    let (email, role, access, agents) = r;
    Some(Who {
        email,
        role,
        access: access.filter(|a| !a.is_null()).unwrap_or_else(|| json!({})),
        agents: agents.unwrap_or_else(all),
    })
}

/// Last-used, at most once a minute per key or sign-in.
async fn touch(db: &sqlx::PgPool, c: &Caller) {
    static SEEN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    {
        let Ok(mut m) = SEEN.lock() else { return };
        if m.get(&c.id)
            .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        if m.len() > 5000 {
            m.clear();
        }
        m.insert(c.id.clone(), Instant::now());
    }
    let _ = sqlx::query(c.touch).bind(&c.id).execute(db).await;
}

/// 120 calls a minute per key or sign-in: plenty for an agent, stops a runaway loop.
fn too_many(id: &str) -> bool {
    static HITS: LazyLock<Mutex<HashMap<String, Vec<Instant>>>> = LazyLock::new(Default::default);
    let Ok(mut m) = HITS.lock() else { return false };
    if m.len() > 5000 {
        m.clear();
    }
    let w = m.entry(id.to_owned()).or_default();
    w.retain(|t| t.elapsed() < Duration::from_secs(60));
    w.push(Instant::now());
    w.len() > 120
}

fn unauthorized(api: &Api, msg: &str) -> Response {
    let meta = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/api/mcp\"",
        api.app_url
    );
    let mut r = (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "invalid_token", "error_description": msg })),
    )
        .into_response();
    if let Ok(v) = HeaderValue::from_str(&meta) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    r
}

pub async fn handle(
    State(api): State<Api>,
    method: axum::http::Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(c) = caller(&api, &headers).await else {
        let msg = if headers.contains_key(header::AUTHORIZATION) {
            "That sign-in has expired or was removed"
        } else {
            "Sign in first"
        };
        return unauthorized(&api, msg);
    };
    touch(&api.db, &c).await;
    if too_many(&format!("{}{}", c.outside.via, c.outside.actor)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, "30")],
            Json(json!({ "error": "Too many calls: wait a minute" })),
        )
            .into_response();
    }
    // Stateless, as Node's MCP SDK answers: a GET opens an event stream that closes at once (nothing is ever
    // pushed), a DELETE has no session to end; both are 200 with no body.
    if method == axum::http::Method::GET {
        return (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/event-stream"),
                (header::CACHE_CONTROL, "no-cache, no-transform"),
            ],
            "",
        )
            .into_response();
    }
    if method == axum::http::Method::DELETE {
        return StatusCode::OK.into_response();
    }
    if method != axum::http::Method::POST {
        return (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "POST")], Json(json!({ "jsonrpc": "2.0", "error": { "code": -32000, "message": "Method not allowed." }, "id": null }))).into_response();
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "jsonrpc": "2.0", "error": { "code": -32700, "message": "Parse error" }, "id": null }))).into_response();
    };
    let server = Server {
        db: api.db.clone(),
        workspace_id: c.workspace_id,
        thread: c.thread,
        outside: Some(c.outside),
        host: Some(std::sync::Arc::new(super::mcp_tools::Tools {
            api: api.clone(),
        })),
    };
    let reply = match msg {
        Value::Array(batch) => {
            let mut all = vec![];
            for m in &batch {
                if let Some(r) = server.handle(m).await {
                    all.push(r);
                }
            }
            (!all.is_empty()).then_some(Value::Array(all))
        }
        m => server.handle(&m).await,
    };
    match reply {
        Some(r) => Json(r).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

#[cfg(test)]
mod pass_tests {
    /// The app's own pass for ("w1", "t1", 15 minutes, at 1700000000000) with the secret "s3cret".
    const APP: &str = "gtmt_eyJ3IjoidzEiLCJ0IjoidDEiLCJlIjoxNzAwMDAwOTAwMDAwfQ.LkBuGicAK_M9tHj3SSeHFonpZiqH8MkcAgUBS75Kp8U";
    #[test]
    fn same_pass_as_the_app() {
        assert_eq!(
            super::pass_with("s3cret", "w1", "t1", 15, 1_700_000_000_000).as_deref(),
            Some(APP)
        );
        let read = |k: &str, t: &str, now: i64| super::read_with(k, t, now);
        assert_eq!(
            read("s3cret", APP, 1_700_000_000_000),
            Some(("w1".into(), "t1".into()))
        );
        assert_eq!(read("s3cret", APP, 1_700_000_900_001), None, "run out");
        assert_eq!(
            read("other", APP, 1_700_000_000_000),
            None,
            "another secret"
        );
        assert_eq!(read("", APP, 1_700_000_000_000), None, "no secret");
        let changed = APP.replace("eyJ3IjoidzEi", "eyJ3IjoidzIi");
        assert_eq!(read("s3cret", &changed, 1_700_000_000_000), None, "changed");
        assert_eq!(super::pass_with("", "w1", "t1", 15, 0), None);
    }
}
