//! Our own sign-in's routes (AUTH_MODE=local), the chat-first app's `app/api/auth/{email,link,companies,options,
//! signout,pair}`, `app/api/desktop/{token,handoff}` and the local branch of `app/api/account`. Same answers, texts and
//! status codes as the app; without our own sign-in they answer as the app does when it's off.

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::member::Auth;
use gtm_auth::own::{self, Role, SessionError};
use serde_json::{Value, json};
use std::collections::HashMap;

fn local(api: &Api) -> bool {
    matches!(*api.auth, Auth::Own)
}
fn hv<'a>(h: &'a HeaderMap, k: &str) -> &'a str {
    h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("")
}
fn cookie(h: &HeaderMap) -> &str {
    hv(h, "cookie")
}
fn bearer(h: &HeaderMap) -> &str {
    hv(h, "authorization")
}
fn body(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or(Value::Null)
}
fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        x => x.to_string(),
    }
}
fn err(status: u16, msg: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        Json(json!({ "error": msg })),
    )
        .into_response()
}
/// The app's `sessionResponse`.
fn session_err(e: SessionError) -> Response {
    if e.status == 500 {
        eprintln!("[session] {}", e.message);
    }
    (
        StatusCode::from_u16(e.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(e.body()),
    )
        .into_response()
}
fn db_err(e: sqlx::Error) -> Response {
    session_err(SessionError {
        status: 500,
        message: e.to_string(),
    })
}
fn with_cookie(v: Value, set: &str) -> Response {
    let mut r = Json(v).into_response();
    if let Ok(c) = HeaderValue::from_str(set) {
        r.headers_mut().insert(header::SET_COOKIE, c);
    }
    r
}
fn production() -> bool {
    std::env::var("NODE_ENV").as_deref() == Ok("production")
}
/// Where sign-in links point (the app's `linkOrigin`): APP_URL in production (never the request's Host, which anyone
/// can forge), else the address this request came to.
pub(crate) fn link_origin(h: &HeaderMap) -> Result<String, SessionError> {
    if !production() {
        return Ok(super::origin::own_origin(h));
    }
    std::env::var("APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            SessionError::new(
                503,
                "This server's address isn't set: add APP_URL (see SELF-HOSTING.md)",
            )
        })
}

/// POST /api/auth/email {email, next}: email a sign-in link. At most 5 per address in 15 minutes; the same answer
/// whether or not the address has an account. With no mail set up, a development build, or an install that says so
/// (SIGNIN_LINK_ON_SCREEN=1), gets the link back to show.
pub async fn email(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    if !local(&api) {
        return err(404, "Email sign-in is off here");
    }
    let b = body(&b);
    let email = s(&b["email"]).trim().to_lowercase();
    let at = email.find('@');
    let ok_shape = email.chars().count() <= 200
        && !email.chars().any(char::is_whitespace)
        && email.matches('@').count() == 1
        && at.is_some_and(|i| {
            let (u, d) = (&email[..i], &email[i + 1..]);
            !u.is_empty()
                && d.char_indices()
                    .any(|(j, c)| c == '.' && j > 0 && j + 1 < d.len())
        });
    if !ok_shape {
        return err(400, "Enter your work email");
    }
    let recent: i64 = match sqlx::query_scalar("select count(*) from login_links where email = $1 and created_at > now() - interval '15 minutes'")
        .bind(&email)
        .fetch_one(&api.db)
        .await
    {
        Ok(n) => n,
        Err(e) => return db_err(e),
    };
    if recent >= 5 {
        return err(429, "Too many links asked for · try again in 15 minutes");
    }
    let t = own::token(32);
    let next = own::safe_next(b["next"].as_str(), "/agent");
    if let Err(e) = sqlx::query("insert into login_links (token_hash, email, next, expires_at) values ($1, $2, $3, now() + interval '15 minutes')")
        .bind(own::sha(&t))
        .bind(&email)
        .bind(&next)
        .execute(&api.db)
        .await
    {
        return db_err(e);
    }
    let origin = match link_origin(&h) {
        Ok(o) => o,
        Err(e) => return session_err(e),
    };
    let link = format!("{origin}/auth/local/link?token={t}");
    crate::mail::send_login_link(&email, &link).await;
    let here = !crate::mail::mode().live
        && (!production() || std::env::var("SIGNIN_LINK_ON_SCREEN").as_deref() == Ok("1"));
    Json(if here {
        json!({ "ok": true, "link": link })
    } else {
        // False when this server can't send email: the page says so instead of "check your email".
        json!({ "ok": true, "mailed": crate::mail::mode().live })
    })
    .into_response()
}

/// POST /api/auth/link {token}: spend a sign-in link (one use) and start a session.
pub async fn link_post(State(api): State<Api>, b: Bytes) -> Response {
    if !local(&api) {
        return err(404, "Email sign-in is off here");
    }
    let t = s(&body(&b)["token"]);
    let r: Option<(String, String)> = match sqlx::query_as("update login_links set used_at = now() where token_hash = $1 and used_at is null and expires_at > now() returning email, next")
        .bind(own::sha(&t))
        .fetch_optional(&api.db)
        .await
    {
        Ok(r) => r,
        Err(e) => return db_err(e),
    };
    let Some((email, next)) = r else {
        return err(
            400,
            "That link has expired or was already used · ask for a new one",
        );
    };
    let user = match own::user_by_email(&api.db, &email, "").await {
        Ok(u) => u,
        Err(e) => return db_err(e),
    };
    match own::start_session(&api.db, &user.id).await {
        Ok(sid) => with_cookie(
            json!({ "ok": true, "next": next }),
            &own::session_cookie_new(&sid),
        ),
        Err(e) => db_err(e),
    }
}

/// GET /api/auth/link?token=: what the link is before it's spent (a sign-in or an invite, and its company), or that it
/// expired or was used. Never spends it.
pub async fn link_get(
    State(api): State<Api>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !local(&api) {
        return Json(json!({ "state": "off" })).into_response();
    }
    let t = q.get("token").cloned().unwrap_or_default();
    if t.chars().count() < 20 {
        return Json(json!({ "state": "missing" })).into_response();
    }
    let r: Option<(String, bool, bool, bool)> = match sqlx::query_as(
        "select email, used_at is not null as used, expires_at <= now() as expired, expires_at - created_at > interval '1 day' as invite from login_links where token_hash = $1",
    )
    .bind(own::sha(&t))
    .fetch_optional(&api.db)
    .await
    {
        Ok(r) => r,
        Err(e) => return db_err(e),
    };
    let Some((email, used, expired, invite)) = r else {
        return Json(json!({ "state": "missing" })).into_response();
    };
    let company: Option<String> = if invite {
        match sqlx::query_scalar("select w.name from users u join memberships m on m.user_id = u.id and m.scope = 'company' join workspaces w on w.id = m.scope_id where u.email = $1 order by m.created_at desc nulls last limit 1")
            .bind(&email)
            .fetch_optional(&api.db)
            .await
        {
            Ok(n) => n,
            Err(e) => return db_err(e),
        }
    } else {
        None
    };
    let state = if used {
        "used"
    } else if expired {
        "expired"
    } else {
        "ok"
    };
    Json(json!({ "state": state, "invite": invite, "email": email, "company": company }))
        .into_response()
}

/// GET /api/auth/companies: each company the person can open (by group, with their role) and the one this session
/// works in. Without our own sign-in there is nothing to choose.
pub async fn companies_get(State(api): State<Api>, h: HeaderMap) -> Response {
    if !local(&api) {
        return Json(json!({ "current": null, "email": "", "companies": [] })).into_response();
    }
    let sess = match own::session_of(&api.db, cookie(&h), bearer(&h)).await {
        Ok(Some(x)) => x,
        Ok(None) => return session_err(SessionError::new(401, "Sign in first")),
        Err(e) => return db_err(e),
    };
    match own::listed_companies(&api.db, &sess.user.id, &sess.company_id.clone().unwrap_or_default()).await {
        Ok(rows) => Json(json!({
            "current": sess.company_id, "email": sess.user.email,
            "companies": rows.into_iter().map(|(_, g, id, name, role)| json!({ "id": id, "name": name, "group": g, "role": role })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => db_err(e),
    }
}

/// POST /api/auth/companies {companyId}: work in that company (only one the person has a role on).
pub async fn companies_post(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    if local(&api) {
        match own::session_of(&api.db, cookie(&h), bearer(&h)).await {
            Ok(Some(_)) => {}
            Ok(None) => return session_err(SessionError::new(401, "Sign in first")),
            Err(e) => return db_err(e),
        }
    }
    let id = s(&body(&b)["companyId"]);
    if id.is_empty() {
        return err(400, "Pick a company");
    }
    if !local(&api) {
        return Json(json!({ "ok": true, "role": "owner" })).into_response();
    }
    match own::switch_company(&api.db, cookie(&h), bearer(&h), &id).await {
        Ok(role) => Json(json!({ "ok": true, "role": role.as_str() })).into_response(),
        Err(e) => session_err(e),
    }
}

/// GET /api/auth/options: the ways to sign in here. Google sign-in is the hosted app's; the desktop app and Rust
/// servers offer the email link (and pairing) only.
pub async fn options() -> Response {
    Json(json!({ "google": false })).into_response()
}

/// POST /api/auth/signout: end this browser's session.
pub async fn signout(State(api): State<Api>, h: HeaderMap) -> Response {
    if local(&api) {
        let _ = own::end_session(&api.db, cookie(&h)).await;
    }
    with_cookie(json!({ "ok": true }), &own::session_cookie("", 0))
}

/// POST /api/auth/pair {code}: sign in with the pairing code (PAIR_CODE) as the first owner (ADMIN_EMAILS). How the
/// desktop app signs its own window in (a new code every launch). One try a second per server.
pub async fn pair(State(api): State<Api>, b: Bytes) -> Response {
    static LAST: tokio::sync::Mutex<Option<std::time::Instant>> =
        tokio::sync::Mutex::const_new(None);
    let want = std::env::var("PAIR_CODE").unwrap_or_default();
    let got = s(&body(&b)["code"]).trim().to_owned();
    {
        let mut last = LAST.lock().await;
        if let Some(t) = *last {
            let wait = std::time::Duration::from_secs(1).saturating_sub(t.elapsed());
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }
        }
        *last = Some(std::time::Instant::now());
    }
    use subtle::ConstantTimeEq;
    let same = want.len() >= 8
        && got.len() == want.len()
        && bool::from(got.as_bytes().ct_eq(want.as_bytes()));
    if !same {
        return err(
            400,
            if want.is_empty() {
                "Pairing is off on this server (no PAIR_CODE)"
            } else {
                "That code isn't right. It's PAIR_CODE in your server's settings."
            },
        );
    }
    let Some(email) = crate::admin_emails().into_iter().next() else {
        return err(400, "Set ADMIN_EMAILS in your server's settings first");
    };
    if let Err(e) = crate::bootstrap_install(&api.db).await {
        return db_err(e);
    }
    let user = match own::user_by_email(&api.db, &email, "").await {
        Ok(u) => u,
        Err(e) => return db_err(e),
    };
    match own::start_session(&api.db, &user.id).await {
        Ok(sid) => with_cookie(
            json!({ "ok": true, "next": "/agent" }),
            &own::session_cookie_new(&sid),
        ),
        Err(e) => db_err(e),
    }
}

fn no_store(v: Value) -> Response {
    let mut r = Json(v).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// POST /api/desktop/token: a 12-hour token of the person's session, for the desktop app's tools (as a bearer).
pub async fn desktop_token(State(api): State<Api>, h: HeaderMap) -> Response {
    if !local(&api) {
        return err(404, "Desktop tokens need AUTH_MODE=local");
    }
    match own::desktop_token(&api.db, cookie(&h), bearer(&h)).await {
        Ok((token, at)) => no_store(json!({ "token": token, "expiresAt": at })),
        Err(e) => session_err(e),
    }
}

/// POST /api/desktop/handoff {next}: a one-time sign-in link (2 minutes) for the person's own browser, which then
/// starts a Google Ads, LinkedIn Ads or X sign-in there (they refuse app windows). Only those starts; desktop only.
pub async fn desktop_handoff(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    const STARTS: [&str; 3] = [
        "/api/connections/google-ads/start",
        "/api/abm/linkedin/start",
        "/api/imports/x/start",
    ];
    let m = if local(&api) {
        match own::require_company(&api.db, cookie(&h), bearer(&h), Role::Viewer).await {
            Ok(m) => m,
            Err(e) => return session_err(e),
        }
    } else {
        return err(404, "Not found");
    };
    let env_on = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty());
    if !(env_on("GTM_DESKTOP") || env_on("DESKTOP_LOCAL")) {
        return err(404, "Not found");
    }
    let next = s(&body(&b)["next"]);
    let base = url::Url::parse("http://app.invalid").expect("url");
    let ok = base.join(&next).ok().filter(|u| {
        u.host_str() == Some("app.invalid")
            && u.scheme() == "http"
            && STARTS.contains(&u.path())
            && next.chars().count() <= 300
    });
    let Some(u) = ok else {
        return err(400, "Not a sign-in");
    };
    let path = match u.query() {
        Some(q) => format!("{}?{q}", u.path()),
        None => u.path().to_owned(),
    };
    let t = own::token(24);
    if let Err(e) = sqlx::query("insert into login_links (token_hash, email, next, expires_at) values ($1, $2, $3, now() + interval '2 minutes')")
        .bind(own::sha(&t))
        .bind(m.user.email.to_lowercase())
        .bind(&path)
        .execute(&api.db)
        .await
    {
        return db_err(e);
    }
    let origin = super::origin::own_origin(&h);
    no_store(json!({ "url": format!("{origin}/auth/local/link?token={t}") }))
}

/// GET /api/account with our own sign-in: the person and the companies they can open.
pub async fn account_get(api: &Api, h: &HeaderMap) -> Response {
    let m = match own::require_company(&api.db, cookie(h), bearer(h), Role::Viewer).await {
        Ok(m) => m,
        Err(e) => return session_err(e),
    };
    let domain: String = match sqlx::query_scalar::<_, Option<String>>(
        "select domain from workspaces where id = $1::uuid",
    )
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    {
        Ok(d) => d.flatten().unwrap_or_default(),
        Err(e) => return db_err(e),
    };
    match own::listed_companies(&api.db, &m.user.id, &m.company_id).await {
        Ok(rows) => Json(json!({
            "email": m.user.email, "name": m.user.name.trim(), "current": m.company_id, "domain": domain,
            "workspaces": rows.into_iter().map(|(_, _, id, name, role)| json!({ "id": id, "name": name, "role": role })).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => db_err(e),
    }
}

/// POST /api/account {workspace} with our own sign-in: switch to it.
pub async fn account_post(api: &Api, h: &HeaderMap, b: &Bytes) -> Response {
    let id = s(&body(b)["workspace"]);
    match own::switch_company(&api.db, cookie(h), bearer(h), &id).await {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => session_err(e),
    }
}

/// POST /api/b/phone-link: a one-time sign-in link for your phone (15 minutes, one use), as a QR code to scan. Only
/// useful when this copy has an address the phone can reach (Always on); the screen says so otherwise. As the app's
/// route: the link points at the address the person is on.
pub async fn phone_link(State(api): State<Api>, h: HeaderMap) -> Response {
    let s = match super::data::company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let origin = super::origin::own_origin(&h);
    let reachable = origin.starts_with("https://")
        && !origin.contains("localhost")
        && !origin.contains("127.0.0.1");
    let t = own::token(24);
    if let Err(e) = sqlx::query("insert into login_links (token_hash, email, next, expires_at) values ($1, $2, '/agent', now() + interval '15 minutes')")
        .bind(own::sha(&t))
        .bind(s.user.email.to_lowercase())
        .execute(&api.db)
        .await
    {
        return db_err(e);
    }
    let url = format!("{origin}/auth/local/link?token={t}");
    let qr = match qrcode::QrCode::new(url.as_bytes()) {
        Ok(c) => c
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(200, 200)
            .quiet_zone(true)
            .build(),
        Err(_) => return err(500, "Couldn't make the code · try again"),
    };
    axum::Json(json!({ "url": url, "reachable": reachable, "qr": qr })).into_response()
}
