//! `GET /api/oauth/authorize/context` (new, for the screens move): what the "approve this AI app"
//! screen needs, worked out as Node's server page did (`app/oauth/authorize/page.tsx`). Answers one of:
//! `{"fail": text}`, `{"redirect": url}` (an error back to the app, or sign-in first), or the form's data.

use super::Api;
use axum::{
    Json,
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde_json::json;
use sqlx::Row;
use std::collections::HashMap;

const READ: &str = "See your tables, plays, lists and results";
const DRAFT: &str = "Make tables, columns and draft plays, and run lookups (these cost money)";

/// Node's `cleanScopes`: known scopes in order, always with `read`.
pub fn clean_scopes(raw: &str) -> Vec<&'static str> {
    let want: Vec<&str> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect();
    let out: Vec<&'static str> = ["read", "draft"]
        .into_iter()
        .filter(|s| want.contains(s))
        .collect();
    if out.is_empty() {
        vec!["read"]
    } else if out.contains(&"read") {
        out
    } else {
        [vec!["read"], out].concat()
    }
}

/// A loopback redirect may use any port (RFC 8252 §7.3); everything else must match exactly.
pub fn redirect_allowed(registered: &[String], uri: &str) -> bool {
    if registered.iter().any(|r| r == uri) {
        return true;
    }
    let parts = |u: &str| -> Option<(String, String, String)> {
        let rest = u.strip_prefix("http://")?;
        let (authority, path) = rest
            .split_once('/')
            .map_or((rest, "/".to_owned()), |(a, p)| {
                (a, format!("/{}", p.split(['?', '#']).next().unwrap_or("")))
            });
        let host = if authority.starts_with('[') {
            authority.split_once(']').map(|(h, _)| format!("{h}]"))?
        } else {
            authority.split(':').next()?.to_lowercase()
        };
        Some(("http".into(), host, path))
    };
    let Some((_, host, path)) = parts(uri) else {
        return false;
    };
    if !["127.0.0.1", "localhost", "[::1]"].contains(&host.as_str()) {
        return false;
    }
    registered
        .iter()
        .any(|r| parts(r).is_some_and(|(_, h, p)| h == host && p == path))
}

fn with_params(base: &str, params: &[(&str, &str)]) -> String {
    let mut u = base.to_owned();
    for (k, v) in params {
        u.push(if u.contains('?') { '&' } else { '?' });
        u.push_str(&format!("{}={}", enc(k), enc(v)));
    }
    u
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub async fn context(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(sp): Query<HashMap<String, String>>,
) -> Response {
    let p = |k: &str| sp.get(k).map_or("", String::as_str);
    let fail = |msg: &str| Json(json!({ "fail": msg })).into_response();
    let client = sqlx::query("select id, name, redirect_uris from oauth_clients where id = $1")
        .bind(p("client_id"))
        .fetch_optional(&api.db)
        .await;
    let Ok(Some(client)) = client else {
        return fail(
            "The app that sent you here isn't registered. Start the sign-in again from your AI app.",
        );
    };
    let registered: Vec<String> = client.try_get("redirect_uris").unwrap_or_default();
    let redirect_uri = p("redirect_uri");
    if !redirect_allowed(&registered, redirect_uri) {
        return fail("The app's return address doesn't match what it registered.");
    }
    let back = |params: &[(&str, &str)]| {
        let mut all = params.to_vec();
        if !p("state").is_empty() {
            all.push(("state", p("state")));
        }
        Json(json!({ "redirect": with_params(redirect_uri, &all) })).into_response()
    };
    if p("response_type") != "code" {
        return back(&[("error", "unsupported_response_type")]);
    }
    if p("code_challenge_method") != "S256" || p("code_challenge").is_empty() {
        return back(&[
            ("error", "invalid_request"),
            ("error_description", "PKCE S256 required"),
        ]);
    }
    let me = match api.member(&headers).await {
        Ok(m) => m,
        Err(_) => {
            let query = sp
                .iter()
                .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
                .collect::<Vec<_>>()
                .join("&");
            return Json(json!({ "redirect": format!("/signin?next={}", enc(&format!("/oauth/authorize?{query}"))) })).into_response();
        }
    };
    let companies: Vec<serde_json::Value> = if api.auth.on() {
        gtm_auth::member::companies(&api.db, &me.user.email)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|(id, name, role)| json!({ "id": id, "name": name, "role": role }))
            .collect()
    } else {
        vec![json!({ "id": me.company_id, "name": me.company_name, "role": "owner" })]
    };
    if companies.is_empty() {
        return fail("Your email isn't on a company yet.");
    }
    let scope = if sp.contains_key("scope") {
        p("scope")
    } else {
        "read draft"
    };
    Json(json!({
        "client": { "id": client.get::<String, _>("id"), "name": client.get::<String, _>("name") },
        "email": me.user.email,
        "company": me.company_id,
        "companies": companies,
        "asked": clean_scopes(scope),
        "labels": { "read": READ, "draft": DRAFT },
        "hidden": { "client_id": p("client_id"), "redirect_uri": redirect_uri, "state": p("state"), "code_challenge": p("code_challenge") },
    }))
    .into_response()
}

// ---- Registration, approval and tokens (Node `app/api/oauth/{register,authorize,token}`, `pipeline/agent-access/oauth.ts`) ----

const ACCESS_TTL: i64 = 3600;
const REFRESH_TTL: i64 = 30 * 86_400;
const CODE_TTL: i64 = 600;

fn sha(t: &str) -> String {
    use sha2::Digest;
    gtm_auth::compat::hex(&sha2::Sha256::digest(t.as_bytes()))
}
fn b64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}
fn random_token(prefix: &str, n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("random bytes");
    format!("{prefix}{}", b64(&b))
}

/// The error body OAuth clients read: `{error, error_description}`.
fn oauth_error(status: u16, code: &str, msg: &str, extra: &[(&str, &str)]) -> Response {
    let mut r = (
        axum::http::StatusCode::from_u16(status).unwrap_or(axum::http::StatusCode::BAD_REQUEST),
        Json(json!({ "error": code, "error_description": msg })),
    )
        .into_response();
    for (k, v) in extra {
        if let (Ok(k), Ok(v)) = (
            axum::http::HeaderName::from_bytes(k.as_bytes()),
            axum::http::HeaderValue::from_str(v),
        ) {
            r.headers_mut().insert(k, v);
        }
    }
    r
}

/// Redirect addresses we accept: https anywhere, http only to this machine, or an app's own scheme.
pub fn ok_redirect(uri: &str) -> bool {
    let Ok(u) = url::Url::parse(uri) else {
        return false;
    };
    if u.fragment().is_some_and(|f| !f.is_empty()) {
        return false;
    }
    match u.scheme() {
        "https" => true,
        "http" => matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")),
        s => {
            s.len() >= 3
                && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+.-".contains(c))
                && !["javascript", "data", "file", "vbscript", "blob"].contains(&s)
        }
    }
}

static REGISTERED: std::sync::LazyLock<std::sync::Mutex<HashMap<String, Vec<i64>>>> =
    std::sync::LazyLock::new(Default::default);

const CORS: (&str, &str) = ("access-control-allow-origin", "*");

/// POST /api/oauth/register: dynamic client registration (RFC 7591), public clients with PKCE only; 20 an hour per address.
pub async fn register(
    State(api): State<Api>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let ip = super::routes_more::client_ip(&headers);
    let now = chrono::Utc::now().timestamp_millis();
    let too_many = {
        let mut seen = REGISTERED.lock().unwrap_or_else(|p| p.into_inner());
        let w = seen.entry(ip).or_default();
        w.retain(|t| *t > now - 3_600_000);
        w.push(now);
        w.len() > 20
    };
    if too_many {
        return oauth_error(429, "slow_down", "Too many registrations", &[CORS]);
    }
    let b: serde_json::Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let name = match &b["client_name"] {
        serde_json::Value::Null => "AI app".to_owned(),
        serde_json::Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let name: String = name.trim().chars().take(80).collect();
    let name = if name.is_empty() {
        "AI app".to_owned()
    } else {
        name
    };
    let uris: Vec<String> = b["redirect_uris"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if uris.is_empty() || uris.len() > 10 || !uris.iter().all(|u| ok_redirect(u)) {
        return oauth_error(
            400,
            "invalid_redirect_uri",
            "Give one to ten redirect_uris: https, an app scheme, or http on this machine",
            &[CORS],
        );
    }
    if !(b["token_endpoint_auth_method"].is_null() || b["token_endpoint_auth_method"] == "none") {
        return oauth_error(
            400,
            "invalid_client_metadata",
            "Only public clients (token_endpoint_auth_method none) with PKCE",
            &[CORS],
        );
    }
    let id = random_token("gtmc_", 12);
    if sqlx::query("insert into oauth_clients (id, name, redirect_uris) values ($1,$2,$3)")
        .bind(&id)
        .bind(&name)
        .bind(&uris)
        .execute(&api.db)
        .await
        .is_err()
    {
        return oauth_error(400, "invalid_client_metadata", "Couldn't register", &[CORS]);
    }
    (
        axum::http::StatusCode::CREATED,
        [CORS],
        Json(json!({ "client_id": id, "client_name": name, "redirect_uris": uris, "grant_types": ["authorization_code", "refresh_token"],
                     "response_types": ["code"], "token_endpoint_auth_method": "none", "client_id_issued_at": now / 1000 })),
    )
        .into_response()
}

pub async fn register_options() -> Response {
    (
        [
            CORS,
            ("access-control-allow-methods", "POST"),
            ("access-control-allow-headers", "content-type"),
        ],
        (),
    )
        .into_response()
}

pub async fn token_options() -> Response {
    (
        [
            CORS,
            ("cache-control", "no-store"),
            ("access-control-allow-methods", "POST"),
            ("access-control-allow-headers", "content-type"),
        ],
        (),
    )
        .into_response()
}

/// POST /api/oauth/token: code + PKCE → tokens; refresh → new tokens (the old refresh token stops working).
pub async fn token(
    State(api): State<Api>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let head = [CORS, ("cache-control", "no-store")];
    let json_body = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| t.contains("application/json"));
    let form: HashMap<String, String> = if json_body {
        serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&body)
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
            .collect()
    } else {
        form_urlencoded::parse(&body).into_owned().collect()
    };
    let f = |k: &str| form.get(k).map_or("", String::as_str);
    let err = |code: &str, msg: &str| oauth_error(400, code, msg, &head);
    match exchange(&api, f("grant_type"), f("client_id"), &form).await {
        Ok(v) => (head, Json(v)).into_response(),
        Err(Some((code, msg))) => err(code, &msg),
        Err(None) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            head,
            Json(json!({ "error": "server_error" })),
        )
            .into_response(),
    }
}

/// client, workspace, email, scopes, redirect, challenge, used, expired
type CodeRow = (
    String,
    String,
    String,
    Vec<String>,
    String,
    String,
    bool,
    bool,
);
/// id, client, workspace, email, scopes, revoked, expired
type GrantRow = (uuid::Uuid, String, String, String, Vec<String>, bool, bool);
type Exchanged = Result<serde_json::Value, Option<(&'static str, String)>>;

async fn exchange(
    api: &Api,
    grant: &str,
    client: &str,
    form: &HashMap<String, String>,
) -> Exchanged {
    let f = |k: &str| form.get(k).map_or("", String::as_str);
    let db = |e: sqlx::Error| {
        eprintln!("/api/oauth/token: {e}");
        None
    };
    let bad = |m: &str| Some(("invalid_grant", m.to_owned()));
    match grant {
        "authorization_code" => {
            let (code, verifier, redirect) = (f("code"), f("code_verifier"), f("redirect_uri"));
            if code.is_empty() || verifier.is_empty() {
                return Err(Some((
                    "invalid_request",
                    "code and code_verifier are required".into(),
                )));
            }
            let mut tx = api.db.begin().await.map_err(db)?;
            let row: Option<CodeRow> = sqlx::query_as(
                "select client_id, workspace_id::text, email, scopes, redirect_uri, code_challenge, used_at is not null, expires_at < now()
                   from oauth_codes where code_hash = $1 for update",
            )
            .bind(sha(code))
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let Some((cid, ws, email, scopes, ruri, challenge, used, expired)) = row else {
                return Err(bad("That code is used, expired or unknown"));
            };
            if used || expired {
                return Err(bad("That code is used, expired or unknown"));
            }
            if cid != client {
                return Err(bad("That code belongs to another app"));
            }
            if !redirect.is_empty() && ruri != redirect {
                return Err(bad("redirect_uri doesn't match"));
            }
            let s256 = {
                use sha2::Digest;
                b64(&sha2::Sha256::digest(verifier.as_bytes()))
            };
            if s256 != challenge {
                return Err(bad("code_verifier doesn't match"));
            }
            sqlx::query("update oauth_codes set used_at = now() where code_hash = $1")
                .bind(sha(code))
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            // Still on that company.
            if super::mcp::member_now(api, &ws, Some(&email))
                .await
                .is_none()
            {
                return Err(bad("You're no longer on that company"));
            }
            let out = mint(&mut tx, &cid, &ws, &email, &scopes, None)
                .await
                .map_err(db)?;
            tx.commit().await.map_err(db)?;
            Ok(out)
        }
        "refresh_token" => {
            let mut tx = api.db.begin().await.map_err(db)?;
            let g: Option<GrantRow> = sqlx::query_as(
                "select id, client_id, workspace_id::text, email, scopes, revoked_at is not null, coalesce(refresh_expires_at < now(), true)
                   from oauth_grants where refresh_hash = $1 for update",
            )
            .bind(sha(f("refresh_token")))
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let Some((id, cid, ws, email, scopes, revoked, expired)) = g else {
                return Err(bad("Sign in again"));
            };
            if revoked || expired {
                return Err(bad("Sign in again"));
            }
            if !client.is_empty() && cid != client {
                return Err(bad("That refresh token belongs to another app"));
            }
            // Removed from the company: the sign-in ends here instead of rolling on.
            if super::mcp::member_now(api, &ws, Some(&email))
                .await
                .is_none()
            {
                sqlx::query("update oauth_grants set revoked_at = now() where id = $1")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                tx.commit().await.map_err(db)?;
                return Err(bad("You're no longer on that company · sign in again"));
            }
            let out = mint(&mut tx, &cid, &ws, &email, &scopes, Some(id))
                .await
                .map_err(db)?;
            tx.commit().await.map_err(db)?;
            Ok(out)
        }
        _ => Err(Some((
            "unsupported_grant_type",
            "Use authorization_code or refresh_token".into(),
        ))),
    }
}

async fn mint(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    client: &str,
    ws: &str,
    email: &str,
    scopes: &[String],
    grant: Option<uuid::Uuid>,
) -> Result<serde_json::Value, sqlx::Error> {
    let (access, refresh) = (random_token("gtmo_", 32), random_token("gtmr_", 32));
    match grant {
        Some(id) => {
            sqlx::query(
                "update oauth_grants set access_hash = $2, access_expires_at = now() + make_interval(secs => $3), refresh_hash = $4,
                   refresh_expires_at = now() + make_interval(secs => $5) where id = $1",
            )
            .bind(id)
            .bind(sha(&access))
            .bind(ACCESS_TTL as f64)
            .bind(sha(&refresh))
            .bind(REFRESH_TTL as f64)
            .execute(&mut **tx)
            .await?;
        }
        None => {
            sqlx::query(
                "insert into oauth_grants (client_id, workspace_id, email, scopes, access_hash, access_expires_at, refresh_hash, refresh_expires_at)
                 values ($1, $2::uuid, $3, $4, $5, now() + make_interval(secs => $6), $7, now() + make_interval(secs => $8))",
            )
            .bind(client)
            .bind(ws)
            .bind(email)
            .bind(scopes)
            .bind(sha(&access))
            .bind(ACCESS_TTL as f64)
            .bind(sha(&refresh))
            .bind(REFRESH_TTL as f64)
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(
        json!({ "access_token": access, "token_type": "Bearer", "expires_in": ACCESS_TTL, "refresh_token": refresh, "scope": scopes.join(" ") }),
    )
}

/// POST /api/oauth/authorize (form): Approve / Cancel from the approval screen. Checks the person may act in the
/// chosen company, then sends the app a one-time code (or access_denied) at its registered return address.
/// Only our own approve screen may post to authorize: another site can't approve on someone's behalf. The request's
/// Origin (or its Referer's) must be this app's address (APP_URL) or the address it was asked on.
fn from_our_app(h: &HeaderMap) -> bool {
    let hv = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let from = hv("origin").or_else(|| {
        hv("referer")
            .and_then(|r| url::Url::parse(&r).ok())
            .map(|u| u.origin().ascii_serialization())
    });
    let Some(from) = from.filter(|f| !f.is_empty() && f != "null") else {
        return false;
    };
    let host = hv("x-forwarded-host")
        .or_else(|| hv("host"))
        .unwrap_or_default();
    let proto = hv("x-forwarded-proto").unwrap_or_else(|| "http".into());
    let app = std::env::var("APP_URL")
        .ok()
        .map(|u| u.trim_end_matches('/').to_owned())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| format!("{proto}://{host}"));
    from == app || from == format!("{proto}://{host}")
}

pub async fn authorize(
    State(api): State<Api>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    use axum::http::{StatusCode, header};
    if !from_our_app(&headers) {
        return super::error(StatusCode::FORBIDDEN, "Approve from the GTM Engineers page");
    }
    // Node reads `req.formData()`: a multipart form (what a browser's FormData sends) or a URL-encoded one.
    let form: HashMap<String, String> = match super::swipe::parts(&headers, &body) {
        Some(parts) => parts
            .into_iter()
            .filter(|(_, file, _)| file.is_none())
            .map(|(k, _, v)| (k, String::from_utf8_lossy(&v).into_owned()))
            .collect(),
        None => form_urlencoded::parse(&body).into_owned().collect(),
    };
    let get = |k: &str| form.get(k).map_or("", String::as_str);
    let client: Option<(String, Vec<String>)> =
        sqlx::query_as("select id, redirect_uris from oauth_clients where id = $1")
            .bind(get("client_id"))
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    let redirect = get("redirect_uri");
    let Some((client_id, uris)) = client.filter(|(_, u)| redirect_allowed(u, redirect)) else {
        return super::error(
            StatusCode::BAD_REQUEST,
            "Start the sign-in again from your AI app",
        );
    };
    let Ok(mut back) = url::Url::parse(redirect) else {
        return super::error(
            StatusCode::BAD_REQUEST,
            "Start the sign-in again from your AI app",
        );
    };
    let _ = uris;
    let send = |back: &mut url::Url, params: &[(&str, &str)]| {
        let keep: Vec<(String, String)> = back
            .query_pairs()
            .into_owned()
            .filter(|(k, _)| {
                !params.iter().any(|(p, _)| p == k) && (k != "state" || get("state").is_empty())
            })
            .collect();
        {
            let mut q = back.query_pairs_mut();
            q.clear();
            for (k, v) in &keep {
                q.append_pair(k, v);
            }
            for (k, v) in params {
                q.append_pair(k, v);
            }
            if !get("state").is_empty() {
                q.append_pair("state", get("state"));
            }
        }
        (
            StatusCode::SEE_OTHER,
            [(header::LOCATION, back.to_string())],
        )
            .into_response()
    };
    if get("decision") != "approve" {
        return send(&mut back, &[("error", "access_denied")]);
    }
    let Ok(me) = api.member(&headers).await else {
        return super::error(StatusCode::UNAUTHORIZED, "Sign in first");
    };
    let company = if get("company").is_empty() {
        me.company_id.clone()
    } else {
        get("company").to_owned()
    };
    let can_edit = if api.auth.on() {
        let row: Option<(String, serde_json::Value)> = sqlx::query_as(
            "select m.role, m.access from members m join workspaces w on w.id = m.workspace_id
              where m.email = $1 and m.workspace_id::text = $2 and w.status = 'approved' and not w.paused",
        )
        .bind(&me.user.email)
        .bind(&company)
        .fetch_optional(&api.db)
        .await
        .ok()
        .flatten();
        let Some((role, access)) = row else {
            return super::error(StatusCode::FORBIDDEN, "You're not on that company");
        };
        role != "member"
            || access
                .as_object()
                .is_some_and(|o| o.values().any(|v| v == "edit" || v == "approve"))
    } else {
        if company != me.company_id {
            return super::error(StatusCode::FORBIDDEN, "You're not on that company");
        }
        me.role != gtm_auth::member::Role::Member
            || me
                .access
                .values()
                .any(|a| *a >= gtm_auth::member::Access::Edit)
    };
    let scopes: Vec<String> = if !get("draft").is_empty() && can_edit {
        vec!["read".into(), "draft".into()]
    } else {
        vec!["read".into()]
    };
    let challenge = get("code_challenge");
    if !(43..=128).contains(&challenge.len())
        || !challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return send(
            &mut back,
            &[
                ("error", "invalid_request"),
                ("error_description", "code_challenge (S256) is required"),
            ],
        );
    }
    let code = random_token("gtmk_", 32);
    let saved = sqlx::query(
        "insert into oauth_codes (code_hash, client_id, workspace_id, email, scopes, redirect_uri, code_challenge, expires_at)
         values ($1, $2, $3::uuid, $4, $5, $6, $7, now() + make_interval(secs => $8))",
    )
    .bind(sha(&code))
    .bind(&client_id)
    .bind(&company)
    .bind(&me.user.email)
    .bind(&scopes)
    .bind(redirect)
    .bind(challenge)
    .bind(CODE_TTL as f64)
    .execute(&api.db)
    .await;
    match saved {
        Ok(_) => send(&mut back, &[("code", &code)]),
        Err(e) => send(
            &mut back,
            &[
                ("error", "invalid_request"),
                ("error_description", &e.to_string()),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_and_redirects() {
        assert_eq!(clean_scopes("draft"), ["read", "draft"]);
        assert_eq!(clean_scopes("read,draft admin"), ["read", "draft"]);
        assert_eq!(clean_scopes(""), ["read"]);
        let reg = vec![
            "http://127.0.0.1:3000/cb".to_owned(),
            "https://app.example.com/cb".to_owned(),
        ];
        assert!(redirect_allowed(&reg, "https://app.example.com/cb"));
        assert!(
            redirect_allowed(&reg, "http://127.0.0.1:51234/cb"),
            "any loopback port"
        );
        assert!(!redirect_allowed(&reg, "http://127.0.0.1:51234/other"));
        assert!(!redirect_allowed(&reg, "https://app.example.com/cb2"));
        assert!(!redirect_allowed(&reg, "http://evil.com/cb"));
        assert_eq!(
            with_params("https://a.com/cb?x=1", &[("error", "invalid_request")]),
            "https://a.com/cb?x=1&error=invalid_request"
        );
    }
}
