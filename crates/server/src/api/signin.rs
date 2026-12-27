//! Sign-in routes (Node `app/api/access/{join,link,otp,password}`, `app/auth/callback`, `app/join/accept`,
//! `app/signout`): Supabase Auth through `gtm_auth::gotrue`, the session written as `@supabase/ssr`'s cookie, and the
//! approval check after every sign-in (an invite, a membership, or the company's verified domain; anyone else is
//! signed straight out with "not approved yet").

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::access as acc;
use gtm_auth::gotrue::{GoTrue, user_of};
use serde_json::{Value, json};
use std::collections::HashMap;

const INVITE_COOKIE: &str = "gtm_invite";
const OFF: &str = "Sign-in isn't switched on here";
const TOO_MANY: &str = "Too many tries. Wait a few minutes and try again.";

fn err(status: u16, msg: &str) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        Json(json!({ "error": msg })),
    )
        .into_response()
}

fn cookie_header(h: &HeaderMap) -> String {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join("; ")
}

fn cookie(h: &HeaderMap, name: &str) -> Option<String> {
    cookie_header(h)
        .split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
        .filter(|v| !v.is_empty())
}

/// Where links point: APP_URL, else this request's own origin (Node `appOrigin`).
fn origin(h: &HeaderMap) -> String {
    if let Some(u) = std::env::var("APP_URL").ok().filter(|v| !v.is_empty()) {
        return u.trim_end_matches('/').to_owned();
    }
    let proto = h
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    let host = h
        .get("x-forwarded-host")
        .or_else(|| h.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:3300");
    format!("{proto}://{host}")
}

fn secure(h: &HeaderMap) -> bool {
    origin(h).starts_with("https://")
}

/// The client's IP for rate limits (Node `clientIp`, lib/client-ip.ts: only the trusted proxy's header).
fn client_ip(h: &HeaderMap) -> String {
    super::routes_more::client_ip(h)
}

/// Only same-site paths: "/home", never "//evil.com" or "https://…" (Node `safeNext`).
pub fn safe_next(n: Option<&str>) -> String {
    match n {
        Some(n) if n.starts_with('/') && !n.starts_with("//") && !n.contains('\\') => {
            n.chars().take(300).collect()
        }
        _ => "/home".into(),
    }
}

fn body(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}

fn s(v: &Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_default()
}

fn clear_invite(secure: bool) -> String {
    format!(
        "{INVITE_COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax{}",
        if secure { "; Secure" } else { "" }
    )
}

/// A JSON answer with Set-Cookie lines.
fn with_cookies(status: StatusCode, v: Value, cookies: Vec<String>) -> Response {
    let mut r = (status, Json(v)).into_response();
    for c in cookies {
        if let Ok(hv) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    r
}

fn redirect(to: &str, status: StatusCode, cookies: Vec<String>) -> Response {
    let mut r = status.into_response();
    if let Ok(hv) = HeaderValue::from_str(to) {
        r.headers_mut().insert(header::LOCATION, hv);
    }
    for c in cookies {
        if let Ok(hv) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    r
}

fn gt(api: &Api) -> Option<&GoTrue> {
    if api.auth.on() {
        api.gotrue.as_ref()
    } else {
        None
    }
}

async fn limited(api: &Api, key: &str, window_ms: i64, max: i64) -> bool {
    gtm_areas::site::store::over_limit(&api.db, key, window_ms, max).await
}

/// After a sign-in: the approval check. Some((workspace, cookies)) with the session cookies; None when no company has
/// approved them (their session is ended at Supabase too).
async fn approve(
    api: &Api,
    g: &GoTrue,
    h: &HeaderMap,
    session: &Value,
    invite: Option<&str>,
) -> Result<Option<(Value, Vec<String>)>, Response> {
    let Some((id, email)) = user_of(session) else {
        return Ok(None);
    };
    let member = acc::resolve_member(&api.db, &id, &email, invite)
        .await
        .map_err(|e| {
            eprintln!("sign-in resolve: {e:?}");
            err(503, "That didn't work. Try again in a minute.")
        })?;
    match member {
        Some(m) => Ok(Some((
            m,
            g.session_cookies(session, &cookie_header(h), secure(h)),
        ))),
        None => {
            if let Some(t) = session.get("access_token").and_then(Value::as_str) {
                g.logout(t).await;
            }
            Ok(None)
        }
    }
}

/// POST /api/access/password { email, password, next } → { ok, next }.
pub async fn password(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let Some(g) = gt(&api) else {
        return err(400, OFF);
    };
    let b = body(&b);
    let email = acc::norm_email(&s(&b["email"]));
    let pw: String = s(&b["password"]).chars().take(200).collect();
    let ip = client_ip(&h);
    if limited(&api, &format!("pw-ip:{ip}"), 3_600_000, 20).await
        || limited(&api, &format!("pw-email:{email}"), 3_600_000, 10).await
    {
        return err(429, TOO_MANY);
    }
    if email.is_empty() || pw.is_empty() {
        return err(401, "Wrong email or password");
    }
    let Ok(session) = g.password(&email, &pw).await else {
        return err(401, "Wrong email or password");
    };
    let invite = cookie(&h, INVITE_COOKIE);
    let sec = secure(&h);
    match approve(&api, g, &h, &session, invite.as_deref()).await {
        Err(r) => r,
        Ok(None) => with_cookies(
            StatusCode::FORBIDDEN,
            json!({ "error": "not_approved" }),
            vec![clear_invite(sec)],
        ),
        Ok(Some((_, mut c))) => {
            c.push(clear_invite(sec));
            with_cookies(
                StatusCode::OK,
                json!({ "ok": true, "next": safe_next(b["next"].as_str()) }),
                c,
            )
        }
    }
}

/// POST /api/access/link { email, next } → { ok }: the sign-in email (link + code), only for people allowed in.
pub async fn link(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let Some(g) = gt(&api) else {
        return err(400, OFF);
    };
    let b = body(&b);
    let email = acc::norm_email(&s(&b["email"]));
    if !acc::valid_email(&email) {
        return err(400, "That email doesn't look right");
    }
    let ip = client_ip(&h);
    if limited(&api, &format!("signin-ip:{ip}"), 3_600_000, 20).await
        || limited(&api, &format!("signin-email:{email}"), 3_600_000, 5).await
    {
        return err(429, TOO_MANY);
    }
    let invite = cookie(&h, INVITE_COOKIE);
    match acc::can_sign_in(&api.db, &email, invite.as_deref()).await {
        Ok(true) => {}
        Ok(false) => return err(403, "not_approved"),
        Err(e) => {
            eprintln!("sign-in check: {e:?}");
            return err(503, "That didn't work. Try again in a minute.");
        }
    }
    let next = safe_next(b["next"].as_str());
    let redirect_to = format!(
        "{}/auth/callback?next={}",
        origin(&h),
        url::form_urlencoded::byte_serialize(next.as_bytes()).collect::<String>()
    );
    match g.send_link(&email, &redirect_to).await {
        Ok(verifier) => with_cookies(
            StatusCode::OK,
            json!({ "ok": true }),
            vec![g.verifier_cookie(&verifier, secure(&h))],
        ),
        Err(e) => {
            eprintln!("sign-in link: {} {}", e.status, e.message);
            err(502, "We couldn't send the link. Try again in a minute.")
        }
    }
}

/// POST /api/access/otp { email, code, next } → { next }: the 6-digit code from the email.
pub async fn otp(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let Some(g) = gt(&api) else {
        return err(400, OFF);
    };
    let b = body(&b);
    let email = acc::norm_email(&s(&b["email"]));
    let code: String = match &b["code"] {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        v => v.to_string(),
    }
    .chars()
    .filter(char::is_ascii_digit)
    .collect();
    if !acc::valid_email(&email) || code.len() < 6 {
        return err(400, "Type the code from the email");
    }
    if limited(&api, &format!("signin-code:{}", client_ip(&h)), 900_000, 10).await
        || limited(&api, &format!("signin-code-email:{email}"), 900_000, 8).await
    {
        return err(429, "Too many tries. Wait a few minutes.");
    }
    let Ok(session) = g.verify_code(&email, &code).await else {
        return err(400, "That code is wrong or has expired. Send a new one.");
    };
    let invite = cookie(&h, INVITE_COOKIE);
    let sec = secure(&h);
    match approve(&api, g, &h, &session, invite.as_deref()).await {
        Err(r) => r,
        Ok(None) => with_cookies(
            StatusCode::FORBIDDEN,
            json!({ "error": "not_approved" }),
            vec![clear_invite(sec)],
        ),
        Ok(Some((_, mut c))) => {
            c.push(clear_invite(sec));
            with_cookies(
                StatusCode::OK,
                json!({ "next": safe_next(b["next"].as_str()) }),
                c,
            )
        }
    }
}

/// POST /api/access/join { t, email?, name?, password, code? }: from a join link. Without a code: make (or confirm)
/// the account and email a code → { code_sent, email }. With the code: set the password, sign in → { ok, next }.
pub async fn join(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let Some(g) = gt(&api) else {
        return err(400, OFF);
    };
    if limited(&api, &format!("join-ip:{}", client_ip(&h)), 3_600_000, 20).await {
        return err(429, TOO_MANY);
    }
    let b = body(&b);
    let t = b["t"].as_str().unwrap_or("");
    let name: String = s(&b["name"]).trim().chars().take(80).collect();
    let pw = b["password"].as_str().unwrap_or("");
    let code: String = match &b["code"] {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        v => v.to_string(),
    }
    .chars()
    .filter(char::is_ascii_digit)
    .collect();
    let expired = "This link has expired or was already used · ask for a new one";
    let token_ok = (20..=64).contains(&t.len())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let inv = if token_ok {
        match acc::invite_for_join(&api.db, t).await {
            Ok(x) => x,
            Err(e) => {
                eprintln!("join: {e:?}");
                return err(503, "That didn't work. Try again in a minute.");
            }
        }
    } else {
        None
    };
    let Some((inv_email, _company)) = inv else {
        return err(400, expired);
    };
    let email = inv_email
        .clone()
        .unwrap_or_else(|| acc::norm_email(&s(&b["email"])));
    if !acc::valid_email(&email) {
        return err(400, "Type your work email");
    }
    if pw.chars().count() < 8 {
        return err(400, "Use at least 8 characters for your password");
    }
    if !g.has_admin() {
        return err(400, OFF);
    }
    // Never touch an account someone has signed in to: they sign in (their own password or an emailed code) to join.
    let acct = match acc::known_user_id(&api.db, &email).await {
        Ok(Some(id)) => Some((id, true)),
        Ok(None) => g.admin_find_user(&email).await.unwrap_or_else(|e| {
            eprintln!("join find: {} {}", e.status, e.message);
            None
        }),
        Err(_) => None,
    };
    if acct.as_ref().is_some_and(|a| a.1) {
        return err(409, "exists");
    }
    if code.is_empty() {
        if limited(&api, &format!("join-email:{email}"), 3_600_000, 5).await {
            return err(429, TOO_MANY);
        }
        if let Err(e) = g
            .admin_confirm(&email, acct.as_ref().map(|a| a.0.as_str()), &name)
            .await
        {
            eprintln!("[join] account {}", e.message);
            return err(502, "We couldn't start your account · try again");
        }
        if let Err(e) = g.send_code(&email).await {
            eprintln!("[join] code {} {}", e.status, e.message);
            return err(502, "We couldn't send the code. Try again in a minute.");
        }
        return (
            StatusCode::OK,
            Json(json!({ "code_sent": true, "email": email })),
        )
            .into_response();
    }
    if code.len() < 6 {
        return err(400, "Type the code from the email");
    }
    if limited(&api, &format!("join-code:{email}"), 900_000, 10).await {
        return err(429, "Too many tries. Wait a few minutes.");
    }
    let Ok(session) = g.verify_code(&email, &code).await else {
        return err(400, "That code is wrong or has expired. Send a new one.");
    };
    let token = session["access_token"].as_str().unwrap_or("").to_owned();
    if let Err(e) = g.update_password(&token, pw, &name).await {
        g.logout(&token).await;
        return err(
            400,
            if e.message.to_lowercase().contains("password") {
                "Pick a stronger password"
            } else {
                "We couldn't set your password · try again"
            },
        );
    }
    match approve(&api, g, &h, &session, Some(t)).await {
        Err(r) => r,
        Ok(None) => {
            g.logout(&token).await;
            err(400, expired)
        }
        Ok(Some((m, c))) => {
            if !name.is_empty() {
                let ws = m["workspace_id"].as_str().unwrap_or("");
                let _ = acc::name_if_blank(&api.db, ws, &email, &name).await;
            }
            with_cookies(StatusCode::OK, json!({ "ok": true, "next": "/home" }), c)
        }
    }
}

/// GET /auth/callback: the email link (code or token hash), or a session the browser already holds (?verified=1).
pub async fn callback(
    State(api): State<Api>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let o = origin(&h);
    let sec = secure(&h);
    let Some(g) = gt(&api) else {
        return redirect(&format!("{o}/home"), StatusCode::TEMPORARY_REDIRECT, vec![]);
    };
    let jar = cookie_header(&h);
    let got = if let Some(code) = q.get("code").filter(|c| !c.is_empty()) {
        match g.verifier_from(&jar) {
            Some(v) => g.exchange(code, &v).await.ok(),
            None => None,
        }
    } else if let (Some(th), Some(kind)) = (q.get("token_hash"), q.get("type")) {
        g.verify_hash(th, kind).await.ok()
    } else if q.get("verified").map(String::as_str) == Some("1") {
        // The browser already holds the session: check it with the Auth server and keep it as is.
        match g.access_token(&jar) {
            Some(t) => g
                .user(&t)
                .await
                .ok()
                .map(|u| json!({ "user": u, "keep": true })),
            None => None,
        }
    } else {
        None
    };
    let mut clear = vec![g.clear_verifier(sec)];
    let Some(session) = got else {
        return redirect(
            &format!("{o}/signin?e=link"),
            StatusCode::TEMPORARY_REDIRECT,
            clear,
        );
    };
    let invite = cookie(&h, INVITE_COOKIE);
    clear.push(clear_invite(sec));
    let keep = session.get("keep").is_some();
    let approved = if keep {
        let Some((id, email)) = user_of(&session) else {
            return redirect(
                &format!("{o}/signin?e=link"),
                StatusCode::TEMPORARY_REDIRECT,
                clear,
            );
        };
        match acc::resolve_member(&api.db, &id, &email, invite.as_deref()).await {
            Ok(Some(_)) => Ok(Some(vec![])),
            Ok(None) => {
                if let Some(t) = g.access_token(&jar) {
                    g.logout(&t).await;
                }
                clear.extend(g.clear_cookies(&jar, sec));
                Ok(None)
            }
            Err(_) => Err(()),
        }
    } else {
        match approve(&api, g, &h, &session, invite.as_deref()).await {
            Ok(Some((_, c))) => Ok(Some(c)),
            Ok(None) => Ok(None),
            Err(_) => Err(()),
        }
    };
    match approved {
        Ok(Some(c)) => {
            clear.extend(c);
            redirect(
                &format!("{o}{}", safe_next(q.get("next").map(String::as_str))),
                StatusCode::TEMPORARY_REDIRECT,
                clear,
            )
        }
        Ok(None) => redirect(
            &format!("{o}/signin?e=not_approved"),
            StatusCode::TEMPORARY_REDIRECT,
            clear,
        ),
        Err(()) => redirect(
            &format!("{o}/signin?e=link"),
            StatusCode::TEMPORARY_REDIRECT,
            clear,
        ),
    }
}

/// GET /join/accept?t=…[&peek=1]: who an invite is for, or carry it through sign-in in a short-lived cookie.
pub async fn join_accept(
    State(api): State<Api>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let o = origin(&h);
    let t = q.get("t").map(String::as_str).unwrap_or("");
    let peek = q.get("peek").is_some_and(|p| !p.is_empty());
    let token_ok = (20..=64).contains(&t.len())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !token_ok {
        return if peek {
            Json(json!({ "ok": false, "reason": "This invite link isn't valid" })).into_response()
        } else {
            redirect(&format!("{o}/join"), StatusCode::TEMPORARY_REDIRECT, vec![])
        };
    }
    let p = match acc::peek_invite(&api.db, t).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("join peek: {e:?}");
            return err(503, "That didn't work. Try again in a minute.");
        }
    };
    if peek {
        return Json(p).into_response();
    }
    let enc = |x: &str| url::form_urlencoded::byte_serialize(x.as_bytes()).collect::<String>();
    if p["ok"] != json!(true) {
        return redirect(
            &format!("{o}/join?t={}", enc(t)),
            StatusCode::TEMPORARY_REDIRECT,
            vec![],
        );
    }
    let to = match p["email"].as_str() {
        Some(e) => format!("{o}/signin?email={}", enc(e)),
        None => format!("{o}/signin"),
    };
    let https = secure(&h);
    redirect(
        &to,
        StatusCode::TEMPORARY_REDIRECT,
        vec![format!(
            "{INVITE_COOKIE}={t}; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax{}",
            if https { "; Secure" } else { "" }
        )],
    )
}

/// GET|POST /signout: end the session and go back to the sign-in page.
pub async fn signout(State(api): State<Api>, h: HeaderMap) -> Response {
    let o = origin(&h);
    let mut c = vec![];
    if let Some(g) = gt(&api) {
        let jar = cookie_header(&h);
        if let Some(t) = g.access_token(&jar) {
            g.logout(&t).await;
        }
        c = g.clear_cookies(&jar, secure(&h));
    }
    redirect(&format!("{o}/signin"), StatusCode::SEE_OTHER, c)
}

#[cfg(test)]
mod tests {
    use super::safe_next;
    #[test]
    fn next_paths_stay_on_site() {
        assert_eq!(safe_next(Some("/abm?x=1")), "/abm?x=1");
        for bad in ["//evil.com", "https://evil.com", "/\\evil", "home"] {
            assert_eq!(safe_next(Some(bad)), "/home", "{bad}");
        }
        assert_eq!(safe_next(None), "/home");
    }
}
