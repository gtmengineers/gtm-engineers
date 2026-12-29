//! Our own sign-in (AUTH_MODE=local), the chat-first app's `lib/session.ts`: an email link or the desktop app's pairing
//! code starts a session; the browser keeps `gtm_sid` (only its sha256 is stored) and the session names the company the
//! person works in. A person's role on a company comes from `memberships` (a company role wins over its group's).
//! Roles: owner (everything) > editor (changes, runs) > viewer (looks). Error texts and codes are the app's exactly.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use gtm_db::PgPool;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;

const SID_COOKIE: &str = "gtm_sid";

/// The session cookie's name. Browsers share cookies between ports of one address, so a second copy of the desktop app
/// (its own data folder) names its own (GTM_SID_COOKIE), or opening it would sign the first one out.
fn sid_cookie() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        std::env::var("GTM_SID_COOKIE")
            .ok()
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
            .unwrap_or_else(|| SID_COOKIE.to_owned())
    })
}
const SESSION_DAYS: i32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer,
    Editor,
    Owner,
}
impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "owner" => Some(Role::Owner),
            "editor" => Some(Role::Editor),
            "viewer" => Some(Role::Viewer),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Editor => "editor",
            Role::Viewer => "viewer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionUser {
    pub id: String,
    pub email: String,
    pub name: String,
}
#[derive(Debug, Clone)]
pub struct Session {
    pub user: SessionUser,
    pub company_id: Option<String>,
    /// The stored hash (the app's `sessionId`).
    pub id_hash: String,
}
#[derive(Debug, Clone)]
pub struct CompanySession {
    pub user: SessionUser,
    pub company_id: String,
    pub role: Role,
    pub session_id: Option<String>,
}

/// The app's `SessionError`: 401 sign in, 403 no access, 503 not set up; 500 a database failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionError {
    pub status: u16,
    pub message: String,
}
impl SessionError {
    pub fn new(status: u16, message: &str) -> Self {
        SessionError {
            status,
            message: message.into(),
        }
    }
    fn db(_: sqlx::Error) -> Self {
        SessionError::new(500, "Couldn't check your sign-in · try again")
    }
    /// The app's `sessionResponse` body: `signIn` only on a 401.
    pub fn body(&self) -> Value {
        if self.status == 401 {
            json!({ "error": self.message, "signIn": "/auth/local" })
        } else {
            json!({ "error": self.message })
        }
    }
}

pub fn sha(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
/// A random token, base64url (the app's `token(bytes)`).
pub fn token(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("random");
    URL_SAFE_NO_PAD.encode(b)
}

/// `Set-Cookie` for the session (an empty value with max age 0 signs out). Secure in production on https.
pub fn session_cookie(value: &str, max_age: i64) -> String {
    let secure = std::env::var("NODE_ENV").as_deref() == Ok("production")
        && std::env::var("APP_URL").is_ok_and(|u| u.starts_with("https"));
    format!(
        "{}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{}",
        sid_cookie(),
        if secure { "; Secure" } else { "" }
    )
}
pub fn session_cookie_new(value: &str) -> String {
    session_cookie(value, i64::from(SESSION_DAYS) * 86400)
}

fn cookie_of<'a>(cookie_header: &'a str, name: &str) -> Option<&'a str> {
    cookie_header
        .split(';')
        .map(str::trim)
        .filter_map(|c| c.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}
/// The session token a request carries: a desktop bearer token, else the cookie.
pub fn sid_of(cookie_header: &str, authorization: &str) -> Option<String> {
    let bearer = authorization
        .strip_prefix("Bearer")
        .filter(|r| r.starts_with(char::is_whitespace))
        .map(str::trim_start)
        .filter(|t| {
            t.len() >= 20
                && t.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
    let sid = bearer.or_else(|| cookie_of(cookie_header, sid_cookie()))?;
    (sid.len() >= 20).then(|| sid.to_owned())
}

/// Each company this person can open, by group, with their role: (group id, group name, company id, name, role).
pub async fn companies_for(
    db: &PgPool,
    user_id: &str,
) -> Result<Vec<(Option<String>, Option<String>, String, String, String)>, sqlx::Error> {
    let rows = sqlx::query(
        "with roles as (
           select w.id as company_id, m.role, 1 as pri from memberships m join workspaces w on w.id = m.scope_id where m.user_id = $1::uuid and m.scope = 'company'
           union all
           select w.id, m.role, 2 from memberships m join workspaces w on w.group_id = m.scope_id where m.user_id = $1::uuid and m.scope = 'group'
         ), best as (select distinct on (company_id) company_id, role from roles order by company_id, pri)
         select g.id::text as group_id, g.name as group_name, w.id::text as company_id, w.name as company_name, b.role
           from best b join workspaces w on w.id = b.company_id left join company_groups g on g.id = w.group_id
          order by g.name nulls last, w.name",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get("group_id"),
                r.get("group_name"),
                r.get("company_id"),
                r.get("company_name"),
                r.get("role"),
            )
        })
        .collect())
}

pub async fn role_on(
    db: &PgPool,
    user_id: &str,
    company_id: &str,
) -> Result<Option<Role>, sqlx::Error> {
    if uuid_like(company_id).is_none() {
        return Ok(None);
    }
    let r: Option<String> = sqlx::query_scalar(
        "select role from (
           select m.role, 1 as pri from memberships m where m.user_id = $1::uuid and m.scope = 'company' and m.scope_id = $2::uuid
           union all
           select m.role, 2 from memberships m join workspaces w on w.group_id = m.scope_id where m.user_id = $1::uuid and m.scope = 'group' and w.id = $2::uuid
         ) x order by pri limit 1",
    )
    .bind(user_id)
    .bind(company_id)
    .fetch_optional(db)
    .await?;
    Ok(r.as_deref().and_then(Role::parse))
}
fn uuid_like(s: &str) -> Option<&str> {
    (s.len() == 36 && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')).then_some(s)
}

/// The name a company added from the company menu has until its website is read.
pub const NEW_COMPANY: &str = "New company";

/// Companies this person added and left before set-up: still called [`NEW_COMPANY`], no website, set-up neither
/// finished nor skipped, nothing said in any chat. They're kept out of the company menu (unless open now) and off the
/// company a new session starts in; "Add a company" opens the last one again instead of making another.
pub async fn unfinished_companies(db: &PgPool, user_id: &str) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select w.id::text from workspaces w join memberships m on m.scope = 'company' and m.scope_id = w.id
          where m.user_id = $1::uuid and m.role = 'owner' and w.name = $2 and coalesce(w.domain, '') = ''
            and not exists (select 1 from chat_message c where c.company_id = w.id)
            and not exists (select 1 from wh.records r where r.company_id = w.id
                             and r.kind = 'setup.chief.welcome' and r.doc->'value'->>'done' = 'true')
          order by w.created_at desc",
    )
    .bind(user_id)
    .bind(NEW_COMPANY)
    .fetch_all(db)
    .await
}

/// The companies a person picks from: [`companies_for`] without the ones left before set-up, except the one open now.
pub async fn listed_companies(
    db: &PgPool,
    user_id: &str,
    current: &str,
) -> Result<Vec<(Option<String>, Option<String>, String, String, String)>, sqlx::Error> {
    let left = unfinished_companies(db, user_id).await?;
    Ok(companies_for(db, user_id)
        .await?
        .into_iter()
        .filter(|c| c.2 == current || !left.contains(&c.2))
        .collect())
}

/// Start a session for a person, working in their first company. Returns the token for the cookie.
pub async fn start_session(db: &PgPool, user_id: &str) -> Result<String, sqlx::Error> {
    let sid = token(32);
    let left = unfinished_companies(db, user_id).await?;
    let all = companies_for(db, user_id).await?;
    let first = all
        .iter()
        .find(|c| !left.contains(&c.2))
        .or(all.first())
        .map(|c| c.2.clone());
    sqlx::query("insert into sessions (id_hash, user_id, company_id, expires_at) values ($1, $2::uuid, $3::uuid, now() + make_interval(days => $4))")
        .bind(sha(&sid))
        .bind(user_id)
        .bind(first)
        .bind(SESSION_DAYS)
        .execute(db)
        .await?;
    sqlx::query("update users set last_seen = now() where id = $1::uuid")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(sid)
}
pub async fn end_session(db: &PgPool, cookie_header: &str) -> Result<(), sqlx::Error> {
    if let Some(sid) = cookie_of(cookie_header, sid_cookie()) {
        sqlx::query("delete from sessions where id_hash = $1")
            .bind(sha(sid))
            .execute(db)
            .await?;
    }
    Ok(())
}

/// The signed-in person and their session, or None.
pub async fn session_of(
    db: &PgPool,
    cookie_header: &str,
    authorization: &str,
) -> Result<Option<Session>, sqlx::Error> {
    let Some(sid) = sid_of(cookie_header, authorization) else {
        return Ok(None);
    };
    let r = sqlx::query(
        "update sessions s set last_seen = now() from users u where s.id_hash = $1 and s.expires_at > now() and u.id = s.user_id
         returning u.id::text as id, u.email, u.name, s.company_id::text as company_id, s.id_hash",
    )
    .bind(sha(&sid))
    .fetch_optional(db)
    .await?;
    Ok(r.map(|r| Session {
        user: SessionUser {
            id: r.get("id"),
            email: r.get("email"),
            name: r.get("name"),
        },
        company_id: r.get("company_id"),
        id_hash: r.get("id_hash"),
    }))
}

/// The company this request works in and the person's role on it (the app's `requireCompany`).
pub async fn require_company(
    db: &PgPool,
    cookie_header: &str,
    authorization: &str,
    need: Role,
) -> Result<CompanySession, SessionError> {
    let s = session_of(db, cookie_header, authorization)
        .await
        .map_err(SessionError::db)?
        .ok_or_else(|| SessionError::new(401, "Sign in first"))?;
    let Some(company_id) = s.company_id.clone() else {
        return Err(SessionError::new(
            403,
            "You're not in a company yet · ask its owner to add you",
        ));
    };
    let role = role_on(db, &s.user.id, &company_id)
        .await
        .map_err(SessionError::db)?
        .ok_or_else(|| SessionError::new(403, "You no longer have access to this company"))?;
    if role < need {
        return Err(SessionError::new(
            403,
            if need == Role::Owner {
                "Only an owner can do this"
            } else {
                "You can look but not change things here"
            },
        ));
    }
    Ok(CompanySession {
        user: s.user,
        company_id,
        role,
        session_id: Some(s.id_hash),
    })
}

/// Work in another company (the switcher): only one the person has a role on.
pub async fn switch_company(
    db: &PgPool,
    cookie_header: &str,
    authorization: &str,
    company_id: &str,
) -> Result<Role, SessionError> {
    let s = session_of(db, cookie_header, authorization)
        .await
        .map_err(SessionError::db)?
        .ok_or_else(|| SessionError::new(401, "Sign in first"))?;
    let role = role_on(db, &s.user.id, company_id)
        .await
        .map_err(SessionError::db)?
        .ok_or_else(|| SessionError::new(403, "You don't have access to that company"))?;
    sqlx::query("update sessions set company_id = $2::uuid where id_hash = $1")
        .bind(&s.id_hash)
        .bind(company_id)
        .execute(db)
        .await
        .map_err(SessionError::db)?;
    Ok(role)
}

/// A person by email, made on first sign-in.
pub async fn user_by_email(
    db: &PgPool,
    email: &str,
    name: &str,
) -> Result<SessionUser, sqlx::Error> {
    let r = sqlx::query(
        "insert into users (email, name) values ($1, $2) on conflict (email) do update set name = case when users.name = '' then excluded.name else users.name end returning id::text as id, email, name",
    )
    .bind(email.trim().to_lowercase())
    .bind(name)
    .fetch_one(db)
    .await?;
    Ok(SessionUser {
        id: r.get("id"),
        email: r.get("email"),
        name: r.get("name"),
    })
}

/// A desktop token for the signed-in person: a new session of theirs (12 hours), same company.
pub async fn desktop_token(
    db: &PgPool,
    cookie_header: &str,
    authorization: &str,
) -> Result<(String, String), SessionError> {
    let s = session_of(db, cookie_header, authorization)
        .await
        .map_err(SessionError::db)?
        .ok_or_else(|| SessionError::new(401, "Sign in first"))?;
    let t = token(32);
    let at: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar(
        "insert into sessions (id_hash, user_id, company_id, expires_at) select $1, s.user_id, s.company_id, now() + interval '12 hours' from sessions s where s.id_hash = $2 returning expires_at",
    )
    .bind(sha(&t))
    .bind(&s.id_hash)
    .fetch_optional(db)
    .await
    .map_err(SessionError::db)?;
    let at = at.ok_or_else(|| SessionError::new(401, "Sign in first"))?;
    Ok((t, at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)))
}

/// The agents a new company gets (the app's `AGENT_KEYS`).
pub const AGENT_KEYS: [&str; 8] = [
    "search",
    "social",
    "newsletter",
    "outbound",
    "creatives",
    "webinars",
    "pr",
    "abm",
];

/// Only a path inside this app (the app's `safeNext`): no backslashes, control characters or spaces; at most 300.
pub fn safe_next(n: Option<&str>, fallback: &str) -> String {
    let Some(n) = n else {
        return fallback.into();
    };
    if !n.starts_with('/') || n.chars().count() > 300 {
        return fallback.into();
    }
    if n.chars()
        .any(|c| c == '\\' || (c as u32) <= 0x20 || c as u32 == 0x7f)
    {
        return fallback.into();
    }
    match url::Url::parse("https://app.invalid").and_then(|b| b.join(n)) {
        Ok(u)
            if u.host_str() == Some("app.invalid")
                && u.scheme() == "https"
                && u.port().is_none() =>
        {
            let mut out = u.path().to_owned();
            if let Some(q) = u.query() {
                out.push('?');
                out.push_str(q);
            }
            if let Some(f) = u.fragment() {
                out.push('#');
                out.push_str(f);
            }
            out
        }
        _ => fallback.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_is_only_a_path_here() {
        assert_eq!(safe_next(Some("/agent?x=1#y"), "/agent"), "/agent?x=1#y");
        for bad in [
            "//evil.com",
            "https://evil.com",
            "/\\evil",
            "/\tevil",
            "agent",
            "/a b",
        ] {
            assert_eq!(safe_next(Some(bad), "/agent"), "/agent", "{bad:?}");
        }
        assert_eq!(safe_next(None, "/agent"), "/agent");
        assert_eq!(safe_next(Some("/a/../b"), "/agent"), "/b");
    }
    #[test]
    fn bearer_or_cookie() {
        let t = "a".repeat(30);
        assert_eq!(sid_of("", &format!("Bearer {t}")), Some(t.clone()));
        assert_eq!(sid_of(&format!("x=1; gtm_sid={t}"), ""), Some(t.clone()));
        assert_eq!(sid_of("gtm_sid=short", ""), None);
        assert_eq!(sid_of("", "Bearer short"), None);
        assert_eq!(sid_of("", &format!("Bearer {t}!")), None);
    }
    #[test]
    fn roles_rank() {
        assert!(Role::Owner > Role::Editor && Role::Editor > Role::Viewer);
        assert_eq!(
            SessionError::new(401, "Sign in first").body(),
            json!({"error":"Sign in first","signIn":"/auth/local"})
        );
    }
}
