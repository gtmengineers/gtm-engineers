//! Who is signed in. Replaces `lib/auth.ts` `liveUser`/`currentUser` and the Supabase server client.
//!
//! The browser holds Supabase's session cookie (`sb-<project ref>-auth-token`, split into `.0`, `.1`, … when long;
//! the value is JSON or `base64-` + base64url JSON). We take its access token and verify it the way supabase-js
//! `getClaims` does: locally against the project's JWKS when it signs with an asymmetric key, else by asking the Auth
//! server (`/auth/v1/user`). A verified token is remembered for 60 s (at most until it expires; at most 2,000 kept),
//! so one page load doesn't ask Supabase several times. Refreshing an expired session is the proxy's job (2.5).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, jwk::JwkSet};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
}

/// The local owner when sign-in is off (no Supabase project): local development, tests, single-user self-hosting.
pub fn local_user() -> User {
    User {
        id: "local-owner".into(),
        email: "owner@localhost".into(),
        name: "Owner".into(),
    }
}

/// The access token from the request's `Cookie` header, if a Supabase session cookie for `project_ref` is there.
pub fn access_token(cookie_header: &str, project_ref: &str) -> Option<String> {
    let base = format!("sb-{project_ref}-auth-token");
    let jar: HashMap<&str, &str> = cookie_header
        .split(';')
        .filter_map(|c| c.trim().split_once('='))
        .collect();
    let raw = match jar.get(base.as_str()) {
        Some(v) => decode_uri(v),
        None => (0..)
            .map_while(|i| {
                jar.get(format!("{base}.{i}").as_str())
                    .map(|v| decode_uri(v))
            })
            .collect::<String>(),
    };
    if raw.is_empty() {
        return None;
    }
    let json = match raw.strip_prefix("base64-") {
        Some(b) => String::from_utf8(URL_SAFE_NO_PAD.decode(b.trim_end_matches('=')).ok()?).ok()?,
        None => raw,
    };
    let v: serde_json::Value = serde_json::from_str(&json).ok()?;
    // Current format is an object; very old @supabase/ssr stored [access, refresh, ...].
    v.get("access_token")
        .or_else(|| v.get(0))
        .and_then(|t| t.as_str())
        .map(str::to_owned)
}

fn decode_uri(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(h) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(h);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Deserialize)]
struct Claims {
    sub: Option<String>,
    email: Option<String>,
    exp: Option<u64>,
    #[serde(default)]
    user_metadata: HashMap<String, serde_json::Value>,
}

fn user_from(c: &Claims) -> Option<User> {
    let email = c.email.as_deref().filter(|e| !e.is_empty())?.to_lowercase();
    let id = c.sub.clone().filter(|s| !s.is_empty())?;
    let meta = |k: &str| {
        c.user_metadata
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    let name = meta("full_name")
        .or_else(|| meta("name"))
        .unwrap_or_else(|| email.split('@').next().unwrap_or_default().to_owned());
    Some(User { id, email, name })
}

/// A Supabase project: verifies access tokens. One per process.
pub struct Supabase {
    url: String,
    anon: String,
    pub project_ref: String,
    http: reqwest::Client,
    jwks: tokio::sync::Mutex<Option<(Instant, JwkSet)>>,
    seen: Mutex<HashMap<String, (User, Instant)>>,
}

const KEEP: Duration = Duration::from_secs(60);
const JWKS_KEEP: Duration = Duration::from_secs(600);
const SEEN_MAX: usize = 2000;

impl Supabase {
    /// `NEXT_PUBLIC_SUPABASE_URL` + `NEXT_PUBLIC_SUPABASE_ANON_KEY`; both set turns sign-in on.
    pub fn new(url: &str, anon: &str) -> Self {
        let url = url.trim_end_matches('/').to_owned();
        let project_ref = url
            .split("://")
            .nth(1)
            .and_then(|h| h.split('.').next())
            .unwrap_or_default()
            .to_owned();
        let http = gtm_providers::http_builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Supabase {
            url,
            anon: anon.into(),
            project_ref,
            http,
            jwks: Default::default(),
            seen: Default::default(),
        }
    }

    /// The signed-in user for this `Cookie` header, or None (signed out, forged or expired token).
    pub async fn user(&self, cookie_header: &str) -> Option<User> {
        let token = access_token(cookie_header, &self.project_ref)?;
        if let Some(u) = self.remembered(&token) {
            return Some(u);
        }
        let (user, exp) = match self.verify_local(&token).await {
            Some(x) => x,
            None => self.verify_remote(&token).await?,
        };
        self.remember(token, &user, exp);
        Some(user)
    }

    fn remembered(&self, token: &str) -> Option<User> {
        let seen = self.seen.lock().ok()?;
        seen.get(token)
            .filter(|(_, until)| *until > Instant::now())
            .map(|(u, _)| u.clone())
    }

    fn remember(&self, token: String, user: &User, exp: Option<u64>) {
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let left = exp.map_or(KEEP, |e| Duration::from_secs(e.saturating_sub(now_unix)));
        let Ok(mut seen) = self.seen.lock() else {
            return;
        };
        if seen.len() >= SEEN_MAX {
            let now = Instant::now();
            seen.retain(|_, (_, until)| *until > now);
            if seen.len() >= SEEN_MAX {
                seen.clear();
            }
        }
        seen.insert(token, (user.clone(), Instant::now() + left.min(KEEP)));
    }

    /// Asymmetric keys (ES256/RS256/EdDSA): verify against the project's JWKS. None when the token isn't signed that
    /// way (HS256 projects) or the key isn't published, so the caller asks the Auth server instead.
    async fn verify_local(&self, token: &str) -> Option<(User, Option<u64>)> {
        let header = jsonwebtoken::decode_header(token).ok()?;
        if header.alg == Algorithm::HS256 {
            return None;
        }
        let kid = header.kid?;
        let set = self.jwks(false).await?;
        let jwk = match set.find(&kid) {
            Some(j) => j.clone(),
            None => self.jwks(true).await?.find(&kid)?.clone(), // the key was rotated
        };
        let key = DecodingKey::from_jwk(&jwk).ok()?;
        let mut v = Validation::new(header.alg);
        v.validate_aud = false;
        let data = jsonwebtoken::decode::<Claims>(token, &key, &v).ok()?;
        Some((user_from(&data.claims)?, data.claims.exp))
    }

    async fn jwks(&self, fresh: bool) -> Option<JwkSet> {
        let mut slot = self.jwks.lock().await;
        if !fresh && let Some((at, set)) = slot.as_ref().filter(|(at, _)| at.elapsed() < JWKS_KEEP)
        {
            let _ = at;
            return Some(set.clone());
        }
        let set: JwkSet = self
            .http
            .get(format!("{}/auth/v1/.well-known/jwks.json", self.url))
            .header("apikey", &self.anon)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        *slot = Some((Instant::now(), set.clone()));
        Some(set)
    }

    /// Ask the Auth server. A busy or unreachable server is not "signed out": one more try after 300 ms.
    async fn verify_remote(&self, token: &str) -> Option<(User, Option<u64>)> {
        for attempt in 0..2 {
            let res = self
                .http
                .get(format!("{}/auth/v1/user", self.url))
                .header("apikey", &self.anon)
                .bearer_auth(token)
                .send()
                .await;
            let transient = match &res {
                Err(_) => true,
                Ok(r) => r.status().is_server_error(),
            };
            if transient && attempt == 0 {
                tokio::time::sleep(Duration::from_millis(300)).await;
                continue;
            }
            let r = res.ok()?.error_for_status().ok()?;
            let u: serde_json::Value = r.json().await.ok()?;
            let c = Claims {
                sub: u.get("id").and_then(|v| v.as_str()).map(str::to_owned),
                email: u.get("email").and_then(|v| v.as_str()).map(str::to_owned),
                exp: unverified_exp(token),
                user_metadata: serde_json::from_value(
                    u.get("user_metadata").cloned().unwrap_or_default(),
                )
                .unwrap_or_default(),
            };
            return Some((user_from(&c)?, c.exp));
        }
        None
    }
}

/// `exp` from a token the Auth server has just accepted (only used to bound the 60 s memory).
fn unverified_exp(token: &str) -> Option<u64> {
    let body = token.split('.').nth(1)?;
    let v: serde_json::Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body).ok()?).ok()?;
    v.get("exp")?.as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_base64_and_chunked_cookies() {
        let json = r#"{"access_token":"tok.en.x","refresh_token":"r"}"#;
        let plain = format!(
            "a=1; sb-abc-auth-token={}",
            json.replace('"', "%22").replace(',', "%2C")
        );
        assert_eq!(access_token(&plain, "abc").as_deref(), Some("tok.en.x"));
        let b64 = format!("sb-abc-auth-token=base64-{}", URL_SAFE_NO_PAD.encode(json));
        assert_eq!(access_token(&b64, "abc").as_deref(), Some("tok.en.x"));
        let (x, y) = b64.split_at(30);
        let chunked = format!(
            "sb-abc-auth-token.0={}; sb-abc-auth-token.1={y}",
            &x["sb-abc-auth-token=".len()..]
        );
        assert_eq!(access_token(&chunked, "abc").as_deref(), Some("tok.en.x"));
        assert_eq!(access_token("sb-other-auth-token=x", "abc"), None);
        assert_eq!(access_token("", "abc"), None);
    }

    #[test]
    fn user_from_claims_like_node() {
        let c: Claims = serde_json::from_str(
            r#"{"sub":"u1","email":"Ann@X.com","user_metadata":{"name":"Ann B"}}"#,
        )
        .expect("json");
        assert_eq!(
            user_from(&c),
            Some(User {
                id: "u1".into(),
                email: "ann@x.com".into(),
                name: "Ann B".into()
            })
        );
        let c: Claims = serde_json::from_str(r#"{"sub":"u1","email":"bo@x.com"}"#).expect("json");
        assert_eq!(user_from(&c).map(|u| u.name).as_deref(), Some("bo"));
        let c: Claims = serde_json::from_str(r#"{"sub":"u1"}"#).expect("json");
        assert_eq!(user_from(&c), None);
    }

    #[test]
    fn project_ref_from_url() {
        assert_eq!(
            Supabase::new("https://abcd1234.supabase.co/", "k").project_ref,
            "abcd1234"
        );
    }
}
