//! The team, managed from Settings › Members (Node `pipeline/access.ts`, the team half): members, email invites,
//! single-use invite links, role/card/access changes, removal, and joining by company domain.

use serde_json::{Value, json};
use sqlx::PgPool;

const FREE_MAIL: [&str; 28] = [
    "gmail.com",
    "googlemail.com",
    "yahoo.com",
    "ymail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "msn.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "gmx.com",
    "gmx.de",
    "mail.com",
    "zoho.com",
    "yandex.com",
    "yandex.ru",
    "qq.com",
    "163.com",
    "126.com",
    "rediffmail.com",
    "fastmail.com",
    "hey.com",
    "tutanota.com",
    "pm.me",
];

/// A message shown as is (Node threw `new Error(...)`, answered 400), or a database failure.
#[derive(Debug)]
pub enum TeamError {
    Say(String),
    Db(sqlx::Error),
}
impl From<sqlx::Error> for TeamError {
    fn from(e: sqlx::Error) -> Self {
        TeamError::Db(e)
    }
}
fn say(m: &str) -> TeamError {
    TeamError::Say(m.into())
}
pub type R<T> = Result<T, TeamError>;

pub fn norm_email(e: &str) -> String {
    e.trim().to_lowercase()
}
pub fn is_free_mail(domain: &str) -> bool {
    FREE_MAIL.contains(&domain.to_lowercase().as_str())
}
/// `^[^@\s]{1,64}@[^@\s]+\.[^@\s]{2,}$`, at most 254 characters.
pub fn valid_email(e: &str) -> bool {
    let e = norm_email(e);
    if e.chars().count() > 254 || e.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, rest)) = e.split_once('@') else {
        return false;
    };
    if local.is_empty() || local.chars().count() > 64 || rest.contains('@') {
        return false;
    }
    // Greedy `[^@\s]+\.` then 2+ characters: some dot with at least one character before and two after.
    rest.char_indices()
        .any(|(i, c)| c == '.' && i > 0 && rest[i + 1..].chars().count() >= 2)
}
pub fn hash_token(t: &str) -> String {
    gtm_auth::compat::hash_token(t)
}
pub fn new_token() -> String {
    use base64::Engine;
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("random bytes");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

pub async fn list_members(db: &PgPool, ws: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(m) from members m where workspace_id::text = $1
          order by case role when 'owner' then 0 when 'admin' then 1 else 2 end, email",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

pub async fn list_invites(db: &PgPool, ws: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(i) from (select id, email, role, card, access, expires_at, used_at, used_by, revoked, created_by, created_at, email_error from invites
          where workspace_id::text = $1 and not revoked and (used_at is null or used_at > now() - interval '30 days') order by created_at desc) i",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

/// Invite one email. The row exists before they sign in, so their first sign-in lands in this company.
pub async fn invite_email(
    db: &PgPool,
    ws: &str,
    email: &str,
    role: &str,
    card: Option<&str>,
    access: &Value,
    by: &str,
) -> R<String> {
    let e = norm_email(email);
    if !valid_email(&e) {
        return Err(say("That email doesn't look right"));
    }
    let on: Option<i32> =
        sqlx::query_scalar("select 1 from members where workspace_id::text = $1 and email = $2")
            .bind(ws)
            .bind(&e)
            .fetch_optional(db)
            .await?;
    if on.is_some() {
        return Err(say("Already on the team"));
    }
    sqlx::query("update invites set revoked = true where workspace_id::text = $1 and email = $2 and used_at is null")
        .bind(ws)
        .bind(&e)
        .execute(db)
        .await?;
    let token = new_token();
    sqlx::query(
        "insert into invites (workspace_id, email, role, card, access, token_hash, expires_at, created_by)
         values ($1::uuid, $2, $3, $4, $5, $6, now() + interval '14 days', $7)",
    )
    .bind(ws)
    .bind(&e)
    .bind(role)
    .bind(card)
    .bind(access)
    .bind(hash_token(&token))
    .bind(by)
    .execute(db)
    .await?;
    Ok(token)
}

/// A single-use link with a role. The raw token is returned once and never stored. (token, expires_at)
pub async fn create_invite_link(
    db: &PgPool,
    ws: &str,
    role: &str,
    card: Option<&str>,
    access: &Value,
    by: &str,
) -> R<(String, Value)> {
    let token = new_token();
    let at: Value = sqlx::query_scalar(
        "insert into invites (workspace_id, email, role, card, access, token_hash, expires_at, created_by)
         values ($1::uuid, null, $2, $3, $4, $5, now() + interval '7 days', $6) returning to_jsonb(expires_at)",
    )
    .bind(ws)
    .bind(role)
    .bind(card)
    .bind(access)
    .bind(hash_token(&token))
    .bind(by)
    .fetch_one(db)
    .await?;
    Ok((token, at))
}

pub async fn revoke_invite(db: &PgPool, ws: &str, id: &str) -> R<()> {
    sqlx::query(
        "update invites set revoked = true where workspace_id::text = $1 and id::text = $2",
    )
    .bind(ws)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Default)]
pub struct Patch {
    pub role: Option<String>,
    pub card: Option<Option<String>>,
    pub access: Option<Value>,
    pub name: Option<String>,
}

pub async fn update_member(db: &PgPool, ws: &str, email: &str, p: &Patch) -> R<()> {
    let e = norm_email(email);
    let role: Option<String> =
        sqlx::query_scalar("select role from members where workspace_id::text = $1 and email = $2")
            .bind(ws)
            .bind(&e)
            .fetch_optional(db)
            .await?;
    let Some(role) = role else {
        return Err(say("Not on the team"));
    };
    if role == "owner" && p.role.as_deref().is_some_and(|r| r != "owner") {
        return Err(say("An owner's role can't change here"));
    }
    if p.role.as_deref() == Some("owner") {
        return Err(say("Ownership moves in Settings › Organization"));
    }
    // Node: `card ?? null` into coalesce, so a cleared card keeps the old one, as there.
    sqlx::query(
        "update members set role = coalesce($3, role), card = coalesce($4, card), access = coalesce($5, access), name = coalesce($6, name)
          where workspace_id::text = $1 and email = $2",
    )
    .bind(ws)
    .bind(&e)
    .bind(&p.role)
    .bind(p.card.clone().flatten())
    .bind(&p.access)
    .bind(&p.name)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove_member(db: &PgPool, ws: &str, email: &str) -> R<()> {
    let e = norm_email(email);
    let role: Option<String> =
        sqlx::query_scalar("select role from members where workspace_id::text = $1 and email = $2")
            .bind(ws)
            .bind(&e)
            .fetch_optional(db)
            .await?;
    match role.as_deref() {
        None => Ok(()),
        Some("owner") => Err(say("An owner can't be removed")),
        Some(_) => {
            sqlx::query("delete from members where workspace_id::text = $1 and email = $2")
                .bind(ws)
                .bind(&e)
                .execute(db)
                .await?;
            Ok(())
        }
    }
}

pub async fn set_domain_join(db: &PgPool, ws: &str, on: bool) -> R<()> {
    let domain: Option<String> =
        sqlx::query_scalar("select domain from workspaces where id::text = $1")
            .bind(ws)
            .fetch_one(db)
            .await?;
    if on
        && domain
            .as_deref()
            .is_none_or(|d| d.is_empty() || is_free_mail(d))
    {
        return Err(say("Set a company domain first (not a free email domain)"));
    }
    sqlx::query("update workspaces set domain_join = $2 where id::text = $1")
        .bind(ws)
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}

/// The company's domain and whether people on it may join.
pub async fn domain(db: &PgPool, ws: &str) -> R<Value> {
    let r: Option<(Option<String>, Option<bool>)> =
        sqlx::query_as("select domain, domain_join from workspaces where id::text = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?;
    let (d, j) = r.unwrap_or((None, None));
    Ok(json!({ "domain": d.unwrap_or_default(), "domain_join": j.unwrap_or(false) }))
}

/// What happened to an invite's email: None = it went out; otherwise why not (kept for the hover).
pub async fn mark_invite_email(db: &PgPool, ws: &str, token: &str, error: Option<&str>) {
    let _ = sqlx::query(
        "update invites set email_error = $3 where workspace_id::text = $1 and token_hash = $2",
    )
    .bind(ws)
    .bind(hash_token(token))
    .bind(error.map(|e| e.chars().take(300).collect::<String>()))
    .execute(db)
    .await;
}

/// An open invite: email, role, card, access, email error.
type InviteRow = (
    Option<String>,
    String,
    Option<String>,
    Option<Value>,
    Option<String>,
);

/// A fresh join link for an email invite whose email didn't arrive: same person, role and access; the old link stops.
pub async fn relink_invite(db: &PgPool, ws: &str, id: &str, by: &str) -> R<String> {
    let row: Option<InviteRow> = sqlx::query_as(
        "select email, role, card, access, email_error from invites where workspace_id::text = $1 and id::text = $2 and used_at is null and not revoked",
    )
    .bind(ws)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((Some(email), role, card, access, email_error)) = row else {
        return Err(say("That invite is no longer open"));
    };
    sqlx::query(
        "update invites set revoked = true where workspace_id::text = $1 and id::text = $2",
    )
    .bind(ws)
    .bind(id)
    .execute(db)
    .await?;
    let token = new_token();
    sqlx::query(
        "insert into invites (workspace_id, email, role, card, access, token_hash, expires_at, created_by, email_error)
         values ($1::uuid, $2, $3, $4, $5, $6, now() + interval '14 days', $7, $8)",
    )
    .bind(ws)
    .bind(email)
    .bind(role)
    .bind(card)
    .bind(access.unwrap_or_else(|| serde_json::json!({})))
    .bind(hash_token(&token))
    .bind(by)
    .bind(email_error)
    .execute(db)
    .await?;
    Ok(token)
}

/// The agents an invite can open, in Settings order, with their names.
const AGENT_NAMES: [(&str, &str); 8] = [
    ("search", "Search & AI"),
    ("social", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("outbound", "Outbound"),
    ("abm", "ABM"),
    ("creatives", "Creatives"),
    ("pr", "PR & Media"),
    ("ads", "Ads"),
];

/// Our team invite email, plain text: who invited them, where, what they'll be able to do, the link and its expiry.
pub struct TeamInvite<'a> {
    pub workspace: &'a str,
    pub by: &'a str,
    pub by_name: &'a str,
    pub role: &'a str,
    pub access: &'a Value,
    pub join_url: &'a str,
    /// "December 21" (America/New_York).
    pub expires: &'a str,
}
pub fn team_invite_email(a: &TeamInvite) -> (String, String) {
    let who = if a.by_name.is_empty() {
        a.by.to_owned()
    } else {
        format!("{} ({})", a.by_name, a.by)
    };
    let verb = |l: &str| match l {
        "approve" => "work in and approve",
        "edit" => "work in (not approve)",
        _ => "see",
    };
    let can: Vec<String> = AGENT_NAMES
        .iter()
        .filter_map(|(k, name)| {
            let l = a.access[*k]
                .as_str()
                .filter(|l| !l.is_empty() && *l != "none")?;
            Some(format!("- {name}: {}", verb(l)))
        })
        .collect();
    let admin = a.role == "admin" || a.role == "owner";
    let mut lines = vec![
        format!(
            "{who} invited you to join {} on GTM Engineers, where AI agents do the company's go-to-market work and people approve it.",
            a.workspace
        ),
        String::new(),
    ];
    if !can.is_empty() {
        lines.push("You'll be able to:".into());
        lines.extend(can);
        if admin {
            lines.push("- Manage the team and settings".into());
        }
    } else if admin {
        lines.push("You'll be an admin: every agent, the team and settings.".into());
    }
    lines.extend([
        String::new(),
        format!("Join: {}", a.join_url),
        String::new(),
        format!("The link works once and stops working on {}. Already have a sign-in? The link takes you to sign in.", a.expires),
        "If you weren't expecting this, you can ignore this email.".into(),
    ]);
    let subject = format!(
        "{} invited you to {} on GTM Engineers",
        if a.by_name.is_empty() {
            a.by
        } else {
            a.by_name
        },
        a.workspace
    );
    (subject, lines.join("\n"))
}

// ---- Sign-in: who may come in, and to which company (Node `pipeline/access.ts`, the sign-in half) ------------------

fn domain_of(email: &str) -> String {
    norm_email(email).split('@').nth(1).unwrap_or("").to_owned()
}

async fn has_membership(db: &PgPool, email: &str) -> R<bool> {
    Ok(sqlx::query_scalar::<_, i32>(
        "select 1 from members m join workspaces w on w.id = m.workspace_id
          where m.email = $1 and w.status = 'approved' and not w.paused limit 1",
    )
    .bind(norm_email(email))
    .fetch_optional(db)
    .await?
    .is_some())
}

/// The live invite behind a link token in an approved, running company: (invite id, its email).
async fn invite_by_token(db: &PgPool, token: &str) -> R<Option<(String, Option<String>)>> {
    if token.is_empty() {
        return Ok(None);
    }
    Ok(sqlx::query_as(
        "select i.id::text, i.email from invites i join workspaces w on w.id = i.workspace_id
          where i.token_hash = $1 and i.used_at is null and not i.revoked and i.expires_at > now()
            and w.status = 'approved' and not w.paused",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?)
}

async fn domain_workspace(db: &PgPool, email: &str) -> R<Option<String>> {
    let d = domain_of(email);
    if d.is_empty() || is_free_mail(&d) {
        return Ok(None);
    }
    Ok(sqlx::query_scalar(
        "select id::text from workspaces where domain = $1 and domain_join and status = 'approved' and not paused
          order by created_at limit 1",
    )
    .bind(d)
    .fetch_optional(db)
    .await?)
}

/// Before sending a sign-in link: is this email allowed in at all?
pub async fn can_sign_in(db: &PgPool, email: &str, invite_token: Option<&str>) -> R<bool> {
    let e = norm_email(email);
    if !valid_email(&e) {
        return Ok(false);
    }
    if has_membership(db, &e).await? {
        return Ok(true);
    }
    let pending: Option<i32> = sqlx::query_scalar(
        "select 1 from invites i join workspaces w on w.id = i.workspace_id
          where i.email = $1 and i.used_at is null and not i.revoked and i.expires_at > now()
            and w.status = 'approved' and not w.paused limit 1",
    )
    .bind(&e)
    .fetch_optional(db)
    .await?;
    if pending.is_some() {
        return Ok(true);
    }
    if let Some((_, for_email)) = invite_by_token(db, invite_token.unwrap_or("")).await?
        && for_email.as_deref().is_none_or(|x| x == e)
    {
        return Ok(true);
    }
    Ok(domain_workspace(db, &e).await?.is_some())
}

/// After sign-in: make sure the person is a member somewhere, accepting an invite or a company-domain join on the
/// way. Their membership (most recently used), or None when no company has approved them (the caller signs them out).
pub async fn resolve_member(
    db: &PgPool,
    user_id: &str,
    email: &str,
    invite_token: Option<&str>,
) -> R<Option<Value>> {
    let e = norm_email(email);
    let mut tx = db.begin().await?;
    // A link invite carried through sign-in wins: it may add them to a second company.
    let link: Option<(String, Option<String>)> = match invite_token.filter(|t| !t.is_empty()) {
        Some(t) => sqlx::query_as(
            "select id::text, email from invites where token_hash = $1 and used_at is null and not revoked
               and expires_at > now() for update",
        )
        .bind(hash_token(t))
        .fetch_optional(&mut *tx)
        .await?,
        None => None,
    };
    let invite_id: Option<String> = match link {
        Some((id, for_email)) if for_email.as_deref().is_none_or(|x| x == e) => Some(id),
        _ => sqlx::query_scalar(
            "select id::text from invites where email = $1 and used_at is null and not revoked and expires_at > now()
              order by created_at desc limit 1 for update",
        )
        .bind(&e)
        .fetch_optional(&mut *tx)
        .await?,
    };
    if let Some(id) = invite_id {
        sqlx::query(
            "insert into members (workspace_id, email, user_id, role, card, access, invited_at, joined_at, last_active)
             select workspace_id, $2, $3::uuid, role, card, coalesce(access, '{}'::jsonb), created_at, now(), now() from invites where id::text = $1
             on conflict (workspace_id, email) do update set user_id = excluded.user_id,
               joined_at = coalesce(members.joined_at, now()), last_active = now()",
        )
        .bind(&id)
        .bind(&e)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("update invites set used_at = now(), used_by = $2 where id::text = $1")
            .bind(&id)
            .bind(&e)
            .execute(&mut *tx)
            .await?;
    } else {
        let has: Option<i32> = sqlx::query_scalar("select 1 from members where email = $1 limit 1")
            .bind(&e)
            .fetch_optional(&mut *tx)
            .await?;
        let d = domain_of(&e);
        if has.is_none() && !d.is_empty() && !is_free_mail(&d) {
            let w: Option<String> = sqlx::query_scalar(
                "select id::text from workspaces where domain = $1 and domain_join and status = 'approved' and not paused
                  order by created_at limit 1",
            )
            .bind(&d)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(w) = w {
                sqlx::query(
                    "insert into members (workspace_id, email, user_id, role, card, access, joined_at, last_active)
                     values ($1::uuid, $2, $3::uuid, 'member', 'viewer', $4, now(), now()) on conflict do nothing",
                )
                .bind(&w)
                .bind(&e)
                .bind(user_id)
                .bind(json!({ "search": "view", "social": "view", "newsletter": "view", "outbound": "view", "creatives": "view" }))
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    sqlx::query(
        "update members set user_id = $2::uuid, joined_at = coalesce(joined_at, now()), last_active = now() where email = $1",
    )
    .bind(&e)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    let row: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(m) || jsonb_build_object('company_name', w.name, 'company_status', w.status)
           from members m join workspaces w on w.id = m.workspace_id
          where m.email = $1 and w.status = 'approved' and not w.paused
          order by m.last_active desc nulls last limit 1",
    )
    .bind(&e)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row)
}

/// (email, company, revoked, used, expired, company status, paused)
type PeekRow = (Option<String>, String, bool, bool, bool, String, bool);

/// Who a link is for, without spending it (the /join page shows this before sign-in).
pub async fn peek_invite(db: &PgPool, token: &str) -> R<Value> {
    let row: Option<PeekRow> = sqlx::query_as(
        "select i.email, w.name, i.revoked, i.used_at is not null, i.expires_at < now(), w.status, w.paused
           from invites i join workspaces w on w.id = i.workspace_id where i.token_hash = $1",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?;
    let no = |r: &str| json!({ "ok": false, "reason": r });
    Ok(match row {
        None => no("This invite link isn't valid"),
        Some((_, _, true, ..)) => no("This invite was turned off"),
        Some((_, _, _, true, ..)) => no("This invite has already been used"),
        Some((_, _, _, _, true, ..)) => no("This invite has expired"),
        Some((_, _, _, _, _, status, paused)) if status != "approved" || paused => {
            no("This company isn't active right now")
        }
        Some((email, company, ..)) => json!({ "ok": true, "company": company, "email": email }),
    })
}

/// The invite behind a join link, for setting up the account (not spent here; `resolve_member` spends it):
/// (its email, the company name).
pub async fn invite_for_join(db: &PgPool, token: &str) -> R<Option<(Option<String>, String)>> {
    Ok(sqlx::query_as(
        "select i.email, w.name from invites i join workspaces w on w.id = i.workspace_id
          where i.token_hash = $1 and i.used_at is null and not i.revoked and i.expires_at > now()
            and w.status = 'approved' and not w.paused",
    )
    .bind(hash_token(token))
    .fetch_optional(db)
    .await?)
}

/// A known user id for this email (members remember it after the first sign-in).
pub async fn known_user_id(db: &PgPool, email: &str) -> R<Option<String>> {
    Ok(sqlx::query_scalar(
        "select user_id::text from members where email = $1 and user_id is not null limit 1",
    )
    .bind(norm_email(email))
    .fetch_optional(db)
    .await?)
}

/// Fill a new member's name once (never overwrite one they chose).
pub async fn name_if_blank(db: &PgPool, ws: &str, email: &str, name: &str) -> R<()> {
    sqlx::query(
        "update members set name = $3 where workspace_id::text = $1 and email = $2 and coalesce(name, '') = ''",
    )
    .bind(ws)
    .bind(norm_email(email))
    .bind(name)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emails_like_node() {
        // Node: /^[^@\s]{1,64}@[^@\s]+\.[^@\s]{2,}$/ on the trimmed, lower-cased email, at most 254 long.
        for (e, ok) in [
            ("a@b.co", true),
            (" Ann@Fernway.COM ", true),
            ("a@b.c", false),
            ("a@.co", false),
            ("a@b..co", true),
            ("@b.co", false),
            ("a@b@c.co", false),
            ("a b@c.co", false),
            ("a@b.co.", true),
            ("a@bco", false),
        ] {
            assert_eq!(valid_email(e), ok, "{e}");
        }
        assert!(!valid_email(&format!("{}@b.co", "a".repeat(65))));
        assert!(is_free_mail("GMail.com") && !is_free_mail("fernway.com"));
        assert_eq!(new_token().len(), 32);
    }
}
