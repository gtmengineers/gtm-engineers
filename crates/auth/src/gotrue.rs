//! Signing in through Supabase Auth's REST API, and writing the session cookie the way `@supabase/ssr` does, so a
//! session made here reads in Node and one made in Node reads here (`session::access_token`). Replaces what the
//! Node routes did with `supabaseServer()` / `supabaseAdmin()`: password and email-code sign-in, the email link
//! (PKCE: the verifier rides in its own cookie until `/auth/callback` swaps the code), sign-out, and the admin calls a
//! join link needs (find, create or update a user).
//!
//! Cookie format (`@supabase/ssr` ≥ 0.5): `sb-<project ref>-auth-token` = `base64-` + base64url(JSON session), split
//! into `.0`, `.1`, … past 3,180 characters; Path=/, SameSite=Lax, not HttpOnly, 400 days. The PKCE verifier is
//! `sb-<ref>-auth-token-code-verifier` = `base64-` + base64url(JSON string).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;

const CHUNK: usize = 3180;
const MAX_AGE: u64 = 400 * 24 * 60 * 60;

/// A failed call: the Auth server's status (0 when it couldn't be reached) and its message, for logs.
#[derive(Debug, Clone)]
pub struct AuthFail {
    pub status: u16,
    pub message: String,
}

#[derive(Clone)]
pub struct GoTrue {
    url: String,
    anon: String,
    service: Option<String>,
    pub project_ref: String,
    http: reqwest::Client,
}

impl GoTrue {
    pub fn new(url: &str, anon: &str, service: Option<&str>) -> Self {
        let url = url.trim_end_matches('/').to_owned();
        let project_ref = url
            .split("://")
            .nth(1)
            .and_then(|h| h.split('.').next())
            .unwrap_or_default()
            .to_owned();
        GoTrue {
            url,
            anon: anon.into(),
            service: service.filter(|s| !s.is_empty()).map(str::to_owned),
            project_ref,
            http: gtm_providers::http_builder()
                .timeout(Duration::from_secs(15))
                .build()
                .unwrap_or_default(),
        }
    }

    /// `NEXT_PUBLIC_SUPABASE_URL` + `NEXT_PUBLIC_SUPABASE_ANON_KEY` (+ `SUPABASE_SERVICE_ROLE_KEY` for admin calls).
    pub fn from_env() -> Option<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (url, anon) = (
            get("NEXT_PUBLIC_SUPABASE_URL")?,
            get("NEXT_PUBLIC_SUPABASE_ANON_KEY")?,
        );
        Some(Self::new(
            &url,
            &anon,
            get("SUPABASE_SERVICE_ROLE_KEY").as_deref(),
        ))
    }

    pub fn has_admin(&self) -> bool {
        self.service.is_some()
    }

    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        bearer: Option<&str>,
        apikey: &str,
        body: Option<&Value>,
    ) -> Result<Value, AuthFail> {
        let mut req = self
            .http
            .request(method, format!("{}/auth/v1{path}", self.url))
            .query(query)
            .header("apikey", apikey)
            .bearer_auth(bearer.unwrap_or(apikey));
        if let Some(b) = body {
            req = req.json(b);
        }
        let res = req.send().await.map_err(|e| AuthFail {
            status: 0,
            message: e.to_string(),
        })?;
        let status = res.status().as_u16();
        let j: Value = res.json().await.unwrap_or(Value::Null);
        if status >= 400 {
            let message = j
                .get("msg")
                .or_else(|| j.get("error_description"))
                .or_else(|| j.get("message"))
                .or_else(|| j.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(200)
                .collect();
            return Err(AuthFail { status, message });
        }
        Ok(j)
    }

    fn admin_key(&self) -> Result<&str, AuthFail> {
        self.service.as_deref().ok_or(AuthFail {
            status: 0,
            message: "no service-role key".into(),
        })
    }

    /// Email + password → the session.
    pub async fn password(&self, email: &str, password: &str) -> Result<Value, AuthFail> {
        let j = self
            .call(
                reqwest::Method::POST,
                "/token",
                &[("grant_type", "password")],
                None,
                &self.anon,
                Some(&json!({ "email": email, "password": password })),
            )
            .await?;
        session(j)
    }

    /// Send the sign-in email (link + 6-digit code). The link comes back to `redirect` with `?code=`; keep the
    /// returned verifier in its cookie for `exchange`.
    pub async fn send_link(&self, email: &str, redirect: &str) -> Result<String, AuthFail> {
        let mut raw = [0u8; 56];
        getrandom::fill(&mut raw).map_err(|e| AuthFail {
            status: 0,
            message: e.to_string(),
        })?;
        let verifier = crate::compat::hex(&raw);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        self.call(
            reqwest::Method::POST,
            "/otp",
            &[("redirect_to", redirect)],
            None,
            &self.anon,
            Some(&json!({ "email": email, "data": {}, "create_user": true, "code_challenge": challenge, "code_challenge_method": "s256" })),
        )
        .await?;
        Ok(verifier)
    }

    /// The 6-digit code from the email → the session.
    pub async fn verify_code(&self, email: &str, code: &str) -> Result<Value, AuthFail> {
        let j = self
            .call(
                reqwest::Method::POST,
                "/verify",
                &[],
                None,
                &self.anon,
                Some(&json!({ "email": email, "token": code, "type": "email" })),
            )
            .await?;
        session(j)
    }

    /// An email link's `token_hash` + `type` → the session.
    pub async fn verify_hash(&self, token_hash: &str, kind: &str) -> Result<Value, AuthFail> {
        let j = self
            .call(
                reqwest::Method::POST,
                "/verify",
                &[],
                None,
                &self.anon,
                Some(&json!({ "token_hash": token_hash, "type": kind })),
            )
            .await?;
        session(j)
    }

    /// The link's `code` + the verifier from its cookie → the session.
    pub async fn exchange(&self, code: &str, verifier: &str) -> Result<Value, AuthFail> {
        let j = self
            .call(
                reqwest::Method::POST,
                "/token",
                &[("grant_type", "pkce")],
                None,
                &self.anon,
                Some(&json!({ "auth_code": code, "code_verifier": verifier })),
            )
            .await?;
        session(j)
    }

    /// The user behind an access token (a session the browser already holds).
    pub async fn user(&self, access_token: &str) -> Result<Value, AuthFail> {
        self.call(
            reqwest::Method::GET,
            "/user",
            &[],
            Some(access_token),
            &self.anon,
            None,
        )
        .await
    }

    /// End the session everywhere (supabase-js `signOut()` default scope). Best effort.
    pub async fn logout(&self, access_token: &str) {
        let _ = self
            .call(
                reqwest::Method::POST,
                "/logout",
                &[("scope", "global")],
                Some(access_token),
                &self.anon,
                None,
            )
            .await;
    }

    /// A user id by email (admin): at most 20 pages of 1,000, as Node did.
    pub async fn admin_find(&self, email: &str) -> Result<Option<String>, AuthFail> {
        let key = self.admin_key()?.to_owned();
        for page in 1..=20 {
            let p = page.to_string();
            let j = self
                .call(
                    reqwest::Method::GET,
                    "/admin/users",
                    &[("page", &p), ("per_page", "1000")],
                    Some(&key),
                    &key,
                    None,
                )
                .await?;
            let users = j
                .get("users")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(u) = users.iter().find(|u| {
                u.get("email")
                    .and_then(Value::as_str)
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
            }) {
                return Ok(u.get("id").and_then(Value::as_str).map(str::to_owned));
            }
            if users.len() < 1000 {
                break;
            }
        }
        Ok(None)
    }

    /// A user by email (admin): its id and whether anyone has signed in to it yet. At most 20 pages of 1,000.
    pub async fn admin_find_user(&self, email: &str) -> Result<Option<(String, bool)>, AuthFail> {
        let key = self.admin_key()?.to_owned();
        for page in 1..=20 {
            let p = page.to_string();
            let j = self
                .call(
                    reqwest::Method::GET,
                    "/admin/users",
                    &[("page", &p), ("per_page", "1000")],
                    Some(&key),
                    &key,
                    None,
                )
                .await?;
            let users = j
                .get("users")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(u) = users.iter().find(|u| {
                u.get("email")
                    .and_then(Value::as_str)
                    .is_some_and(|e| e.eq_ignore_ascii_case(email))
            }) {
                let id = u.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
                let used = u
                    .get("last_sign_in_at")
                    .is_some_and(|v| !v.is_null() && v != "");
                return Ok(Some((id, used)));
            }
            if users.len() < 1000 {
                break;
            }
        }
        Ok(None)
    }

    /// Make a confirmed account with no password (admin); `id` given: confirm that account's email instead.
    pub async fn admin_confirm(
        &self,
        email: &str,
        id: Option<&str>,
        name: &str,
    ) -> Result<(), AuthFail> {
        let key = self.admin_key()?.to_owned();
        let (method, path, body) = match id {
            Some(id) => (
                reqwest::Method::PUT,
                format!("/admin/users/{}", seg(id)),
                json!({ "email_confirm": true }),
            ),
            None => {
                let meta = if name.is_empty() {
                    json!({})
                } else {
                    json!({ "name": name })
                };
                (
                    reqwest::Method::POST,
                    "/admin/users".to_owned(),
                    json!({ "email": email, "email_confirm": true, "user_metadata": meta }),
                )
            }
        };
        self.call(method, &path, &[], Some(&key), &key, Some(&body))
            .await
            .map(|_| ())
    }

    /// Email a 6-digit code to an account that already exists (never makes one).
    pub async fn send_code(&self, email: &str) -> Result<(), AuthFail> {
        self.call(
            reqwest::Method::POST,
            "/otp",
            &[],
            None,
            &self.anon,
            Some(&json!({ "email": email, "data": {}, "create_user": false })),
        )
        .await
        .map(|_| ())
    }

    /// The signed-in person sets their own password (and name) with their session.
    pub async fn update_password(
        &self,
        access_token: &str,
        password: &str,
        name: &str,
    ) -> Result<(), AuthFail> {
        let mut body = json!({ "password": password });
        if !name.is_empty() {
            body["data"] = json!({ "name": name });
        }
        self.call(
            reqwest::Method::PUT,
            "/user",
            &[],
            Some(access_token),
            &self.anon,
            Some(&body),
        )
        .await
        .map(|_| ())
    }

    pub async fn admin_set_password(
        &self,
        id: &str,
        password: &str,
        name: &str,
    ) -> Result<(), AuthFail> {
        let key = self.admin_key()?.to_owned();
        let mut body = json!({ "password": password, "email_confirm": true });
        if !name.is_empty() {
            body["user_metadata"] = json!({ "name": name });
        }
        self.call(
            reqwest::Method::PUT,
            &format!("/admin/users/{}", seg(id)),
            &[],
            Some(&key),
            &key,
            Some(&body),
        )
        .await
        .map(|_| ())
    }

    pub async fn admin_create(
        &self,
        email: &str,
        password: &str,
        name: &str,
    ) -> Result<(), AuthFail> {
        let key = self.admin_key()?.to_owned();
        let meta = if name.is_empty() {
            json!({})
        } else {
            json!({ "name": name })
        };
        self.call(
            reqwest::Method::POST,
            "/admin/users",
            &[],
            Some(&key),
            &key,
            Some(&json!({ "email": email, "password": password, "email_confirm": true, "user_metadata": meta })),
        )
        .await
        .map(|_| ())
    }

    pub fn cookie_name(&self) -> String {
        format!("sb-{}-auth-token", self.project_ref)
    }

    /// Set-Cookie lines that store `session`, clearing chunks of an older, longer one found in `cookie_header`.
    pub fn session_cookies(
        &self,
        session: &Value,
        cookie_header: &str,
        secure: bool,
    ) -> Vec<String> {
        let base = self.cookie_name();
        let value = format!("base64-{}", URL_SAFE_NO_PAD.encode(session.to_string()));
        let parts: Vec<String> = if value.len() <= CHUNK {
            vec![value]
        } else {
            value
                .as_bytes()
                .chunks(CHUNK)
                .map(|c| String::from_utf8_lossy(c).into_owned())
                .collect()
        };
        let mut out = vec![];
        let names: Vec<String> = if parts.len() == 1 {
            vec![base.clone()]
        } else {
            (0..parts.len()).map(|i| format!("{base}.{i}")).collect()
        };
        for (n, v) in names.iter().zip(&parts) {
            out.push(set(n, v, MAX_AGE, secure));
        }
        for old in present(cookie_header, &base) {
            if !names.contains(&old) {
                out.push(set(&old, "", 0, secure));
            }
        }
        out
    }

    /// Set-Cookie lines that remove the session (every chunk present, and the base name).
    pub fn clear_cookies(&self, cookie_header: &str, secure: bool) -> Vec<String> {
        let base = self.cookie_name();
        let mut names = present(cookie_header, &base);
        if !names.contains(&base) {
            names.push(base);
        }
        names.iter().map(|n| set(n, "", 0, secure)).collect()
    }

    pub fn verifier_cookie(&self, verifier: &str, secure: bool) -> String {
        let v = format!(
            "base64-{}",
            URL_SAFE_NO_PAD.encode(Value::String(verifier.into()).to_string())
        );
        set(
            &format!("{}-code-verifier", self.cookie_name()),
            &v,
            MAX_AGE,
            secure,
        )
    }

    pub fn clear_verifier(&self, secure: bool) -> String {
        set(
            &format!("{}-code-verifier", self.cookie_name()),
            "",
            0,
            secure,
        )
    }

    /// The PKCE verifier from the request's cookies (written here or by supabase-js).
    pub fn verifier_from(&self, cookie_header: &str) -> Option<String> {
        let name = format!("{}-code-verifier", self.cookie_name());
        let raw = cookie_header
            .split(';')
            .filter_map(|c| c.trim().split_once('='))
            .find(|(k, _)| *k == name)?
            .1;
        let raw = percent_decode(raw);
        let text = match raw.strip_prefix("base64-") {
            Some(b) => {
                String::from_utf8(URL_SAFE_NO_PAD.decode(b.trim_end_matches('=')).ok()?).ok()?
            }
            None => raw,
        };
        let v = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or(text);
        // supabase-js marks a password-recovery verifier with "/PASSWORD_RECOVERY".
        let v = v.split('/').next().unwrap_or("").to_owned();
        (!v.is_empty()).then_some(v)
    }

    /// The access token in the request's session cookie (to sign it out).
    pub fn access_token(&self, cookie_header: &str) -> Option<String> {
        crate::session::access_token(cookie_header, &self.project_ref)
    }
}

/// A session reply; supabase-js adds `expires_at` when the server leaves it out.
fn session(mut j: Value) -> Result<Value, AuthFail> {
    if j.get("access_token").and_then(Value::as_str).is_none() {
        return Err(AuthFail {
            status: 0,
            message: "no session came back".into(),
        });
    }
    if j.get("expires_at").is_none_or(Value::is_null) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let left = j.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
        j["expires_at"] = json!(now + left);
    }
    Ok(j)
}

/// The session's user email and id.
pub fn user_of(session: &Value) -> Option<(String, String)> {
    let u = session.get("user").unwrap_or(session);
    Some((
        u.get("id")?.as_str()?.to_owned(),
        u.get("email")?.as_str()?.to_owned(),
    ))
}

fn set(name: &str, value: &str, max_age: u64, secure: bool) -> String {
    format!(
        "{name}={value}; Path=/; Max-Age={max_age}; SameSite=Lax{}",
        if secure { "; Secure" } else { "" }
    )
}

/// Session cookie names in the request: the base name and its chunks.
fn present(cookie_header: &str, base: &str) -> Vec<String> {
    cookie_header
        .split(';')
        .filter_map(|c| c.trim().split_once('=').map(|(k, _)| k.to_owned()))
        .filter(|k| {
            k == base
                || k.strip_prefix(base)
                    .and_then(|r| r.strip_prefix('.'))
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .collect()
}

fn seg(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={}", s.replace('+', "%2B")).as_bytes())
        .next()
        .map_or_else(|| s.to_owned(), |(_, v)| v.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_cookie_reads_back_and_chunks() {
        let g = GoTrue::new("https://abcd.supabase.co", "anon", None);
        let s = json!({ "access_token": "tok", "refresh_token": "r", "user": { "id": "u1", "email": "a@b.co" } });
        let c = g.session_cookies(
            &s,
            "sb-abcd-auth-token.0=x; sb-abcd-auth-token.1=y; other=1",
            true,
        );
        assert!(c[0].starts_with("sb-abcd-auth-token=base64-"), "{c:?}");
        assert!(c[0].ends_with("; Path=/; Max-Age=34560000; SameSite=Lax; Secure"));
        assert_eq!(
            &c[1..],
            [
                "sb-abcd-auth-token.0=; Path=/; Max-Age=0; SameSite=Lax; Secure",
                "sb-abcd-auth-token.1=; Path=/; Max-Age=0; SameSite=Lax; Secure"
            ]
        );
        let header = c[0].split(';').next().expect("pair");
        assert_eq!(
            crate::session::access_token(header, "abcd").as_deref(),
            Some("tok")
        );

        let big = json!({ "access_token": "t".repeat(4000), "user": {} });
        let c = g.session_cookies(&big, "sb-abcd-auth-token=old", false);
        assert_eq!(c.len(), 3, "{c:?}");
        assert!(c[0].starts_with("sb-abcd-auth-token.0=base64-"));
        assert!(c[1].starts_with("sb-abcd-auth-token.1="));
        assert_eq!(c[2], "sb-abcd-auth-token=; Path=/; Max-Age=0; SameSite=Lax");
        let jar = c[..2]
            .iter()
            .map(|l| l.split(';').next().expect("pair"))
            .collect::<Vec<_>>()
            .join("; ");
        assert_eq!(
            crate::session::access_token(&jar, "abcd").map(|t| t.len()),
            Some(4000)
        );
    }

    #[test]
    fn verifier_cookie_round_trips_and_reads_supabase_js() {
        let g = GoTrue::new("https://abcd.supabase.co", "anon", None);
        let line = g.verifier_cookie("v123", false);
        let pair = line.split(';').next().expect("pair");
        assert_eq!(g.verifier_from(pair).as_deref(), Some("v123"));
        // supabase-js: JSON string, recovery suffix.
        let js = format!(
            "sb-abcd-auth-token-code-verifier=base64-{}",
            URL_SAFE_NO_PAD.encode("\"v9/PASSWORD_RECOVERY\"")
        );
        assert_eq!(g.verifier_from(&js).as_deref(), Some("v9"));
        assert_eq!(g.verifier_from("x=1"), None);
    }
}
