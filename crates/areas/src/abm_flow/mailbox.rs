//! Account owners' own mailboxes (Node `abm/mailbox.ts`). Node connected Outlook through Nango; Nango is gone, so each
//! owner signs in to their own Outlook or Gmail through Composio on the company's own key. One connected account per person: its id is kept on the person's row, and an email goes out through that
//! account only, so it comes from the account's owner and nobody else.
//!   Outlook: POST https://graph.microsoft.com/v1.0/me/sendMail (no message id comes back).
//!   Gmail:   POST https://gmail.googleapis.com/gmail/v1/users/me/messages/send { raw } → { id, threadId }.
//! Replies are still marked by hand ("replies": "manual"), as on Node.

use crate::abm_linkedin::{Fail, R};
use base64::Engine;
use gtm_connections::{
    composio::{Client, enc},
    keys,
    proxy::{Req, proxy_account, proxy_account_once},
    service::managed_auth_config,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const BOXES: [&str; 2] = ["outlook", "gmail"];

/// The Composio toolkit for a mailbox kind (a `COMPOSIO_TOOLKIT_OUTLOOK` / `_GMAIL` setting wins).
fn toolkit(kind: &str) -> String {
    std::env::var(format!("COMPOSIO_TOOLKIT_{}", kind.to_uppercase()))
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| kind.to_owned())
}

static BASE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Point mailboxes at another Composio address (a test's fake). Only mailboxes read it.
pub fn use_base(url: &str) {
    let _ = BASE.set(url.trim_end_matches('/').to_owned());
}

fn base() -> String {
    BASE.get().cloned().unwrap_or_else(Client::base_from_env)
}

fn app_url() -> String {
    std::env::var("APP_URL")
        .ok()
        .or_else(|| std::env::var("NEXT_PUBLIC_APP_URL").ok())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "http://localhost:3300".into())
        .trim_end_matches('/')
        .to_owned()
}

/// Mailboxes can be connected here: the company has a connections key (its own Composio key, or the server's).
pub async fn mailbox_ready(db: &PgPool, company: &str) -> bool {
    matches!(keys::for_company(db, company).await, Ok(Some(_)))
}

pub async fn mailboxes(db: &PgPool, company: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select json_build_object('user_email', user_email, 'provider', provider, 'status', status, 'connected_at', {})
           from abm_mailboxes where company_id = $1 and status <> 'revoked' order by user_email",
        crate::abm_linkedin::util::iso_sql("connected_at")
    ))
    .bind(company)
    .fetch_all(db)
    .await?)
}

async fn client(db: &PgPool, company: &str) -> R<Client> {
    let key = keys::for_company(db, company)
        .await
        .map_err(|e| Fail::abm(500, e.to_string()))?
        .ok_or_else(|| Fail::abm(409, "Mailboxes aren't set up on this server"))?;
    Ok(Client::new(&base(), &key.value))
}

/// Start connecting the signed-in person's own mailbox (`provider`: outlook, the default, or gmail). Returns the
/// sign-in link (opened in a new tab).
pub async fn connect_mailbox(db: &PgPool, company: &str, email: &str, provider: &str) -> R<Value> {
    let kind = if provider.is_empty() {
        "outlook"
    } else {
        provider
    };
    if !BOXES.contains(&kind) {
        return Err(Fail::abm(400, "Pick Outlook or Gmail"));
    }
    let c = client(db, company).await?;
    let own = std::env::var(format!("COMPOSIO_AUTH_CONFIG_{}", kind.to_uppercase()))
        .ok()
        .filter(|v| !v.is_empty());
    let auth = match own {
        Some(a) => Some(a),
        None => managed_auth_config(&c, &toolkit(kind))
            .await
            .unwrap_or_else(|e| {
                eprintln!("abm mailbox auth config: {e:?}");
                None
            }),
    };
    let Some(auth) = auth else {
        return Err(Fail::abm(502, "No sign-in link came back. Try again."));
    };
    let callback = format!(
        "{}/outbound/settings?tab=abm&mailbox={}#mailbox",
        app_url(),
        enc(kind)
    );
    let j = c
        .api(
            "POST",
            "v3",
            "/connected_accounts/link",
            Some(&json!({ "auth_config_id": auth, "user_id": company, "callback_url": callback })),
        )
        .await
        .map_err(|e| {
            eprintln!("abm mailbox link: {e:?}");
            Fail::abm(502, "No sign-in link came back. Try again.")
        })?;
    let url = j
        .get("redirect_url")
        .or_else(|| j.get("redirectUrl"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !url.starts_with("https://") {
        return Err(Fail::abm(502, "No sign-in link came back. Try again."));
    }
    let account = j
        .get("connected_account_id")
        .or_else(|| j.get("id"))
        .and_then(Value::as_str);
    sqlx::query(
        "insert into abm_mailboxes (company_id, user_email, provider, account_id, status) values ($1,$2,$3,$4,'initiated')
         on conflict (company_id, user_email) do update set provider = excluded.provider, account_id = excluded.account_id,
           status = 'initiated', connected_at = null",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .bind(kind)
    .bind(account)
    .execute(db)
    .await?;
    Ok(json!({ "url": url }))
}

/// After the sign-in: ask Composio how this person's account stands.
pub async fn refresh_mailbox(db: &PgPool, company: &str, email: &str) -> R<&'static str> {
    let row: Option<Option<String>> = sqlx::query_scalar(
        "select account_id from abm_mailboxes where company_id = $1 and user_email = $2 and status <> 'revoked'",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .fetch_optional(db)
    .await?;
    let Some(Some(account)) = row else {
        return Ok("failed");
    };
    let Ok(c) = client(db, company).await else {
        return Ok("failed");
    };
    let status = match c
        .request(
            "GET",
            "v3",
            &format!("/connected_accounts/{}", enc(&account)),
            None,
            std::time::Duration::from_secs(30),
        )
        .await
    {
        Ok((true, _, j)) => {
            // The account must be this company's: never adopt one made under another user id.
            let owner = j
                .get("user_id")
                .or_else(|| j.pointer("/user/id"))
                .and_then(Value::as_str);
            match (owner, j.get("status").and_then(Value::as_str)) {
                (Some(u), _) if u != company => "failed",
                (_, Some(s)) if s.eq_ignore_ascii_case("ACTIVE") => "active",
                (_, Some(s))
                    if ["INITIATED", "INITIALIZING"]
                        .iter()
                        .any(|x| s.eq_ignore_ascii_case(x)) =>
                {
                    "initiated"
                }
                _ => "failed",
            }
        }
        Ok((false, 404, _)) => "failed",
        _ => return Ok("initiated"),
    };
    sqlx::query(
        "update abm_mailboxes set status = $3, connected_at = case when $3 = 'active' then coalesce(connected_at, now()) else connected_at end
          where company_id = $1 and user_email = $2",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .bind(status)
    .execute(db)
    .await?;
    Ok(status)
}

pub async fn disconnect_mailbox(db: &PgPool, company: &str, email: &str) -> R<()> {
    let account: Option<Option<String>> = sqlx::query_scalar(
        "select account_id from abm_mailboxes where company_id = $1 and user_email = $2",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .fetch_optional(db)
    .await?;
    if let (Some(Some(a)), Ok(c)) = (account, client(db, company).await) {
        // Gone already is fine.
        let _ = c
            .request(
                "DELETE",
                "v3",
                &format!("/connected_accounts/{}", enc(&a)),
                None,
                std::time::Duration::from_secs(30),
            )
            .await;
    }
    sqlx::query(
        "update abm_mailboxes set status = 'revoked' where company_id = $1 and user_email = $2",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .execute(db)
    .await?;
    Ok(())
}

/// The owner's working mailbox: (provider, account id).
pub async fn active_box(db: &PgPool, company: &str, email: &str) -> R<Option<(String, String)>> {
    if email.is_empty() {
        return Ok(None);
    }
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "select provider, account_id from abm_mailboxes where company_id = $1 and user_email = $2 and status = 'active'",
    )
    .bind(company)
    .bind(email.to_lowercase())
    .fetch_optional(db)
    .await?;
    Ok(row.and_then(|(p, a)| a.map(|a| (p, a))))
}

/// One header line: no line breaks (no header injection), non-ASCII words encoded.
fn header(s: &str) -> String {
    let one: String = s.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    if one.is_ascii() {
        one
    } else {
        format!(
            "=?UTF-8?B?{}?=",
            base64::engine::general_purpose::STANDARD.encode(one.as_bytes())
        )
    }
}

/// The plain-text message Gmail sends, base64url as its `raw` wants.
pub fn gmail_raw(to: &str, subject: &str, body: &str) -> String {
    gmail_raw_with(to, subject, body, None)
}

/// The stable Message-ID of one send (from its external-action key), so a lost answer can be looked up in Sent Mail.
pub fn message_id(idem: &str) -> String {
    let clean: String = idem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("<{clean}@mail.gtmengineers.si>")
}

/// `gmail_raw` with a Message-ID header (when given).
pub fn gmail_raw_with(to: &str, subject: &str, body: &str, msg_id: Option<&str>) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(body.as_bytes());
    let lines: Vec<&str> = b64
        .as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    let msg = format!(
        "{}To: {}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        msg_id.map_or_else(String::new, |m| format!("Message-ID: {}\r\n", header(m))),
        header(to),
        header(subject),
        lines.join("\r\n")
    );
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(msg.as_bytes())
}

/// Send one plain-text email from the account owner's own mailbox → { id, threadId, via }.
pub async fn send_from(
    db: &PgPool,
    company: &str,
    owner_email: &str,
    to: &str,
    subject: &str,
    body: &str,
) -> R<Value> {
    send_from_keyed(db, company, owner_email, to, subject, body, None).await
}

/// A send error that may still have gone out (a 5xx or no answer): code `unsure`, never retried.
pub const UNSURE: &str = "unsure";

/// `send_from` with the send's stable Message-ID (Gmail keeps it; Outlook gets it as an `x-gtm-send` header). Tried
/// once: a 4xx is a definite no; anything else may have gone and comes back with code `unsure`.
pub async fn send_from_keyed(
    db: &PgPool,
    company: &str,
    owner_email: &str,
    to: &str,
    subject: &str,
    body: &str,
    msg_id: Option<&str>,
) -> R<Value> {
    let Some((kind, account)) = active_box(db, company, owner_email).await? else {
        return Err(Fail::Abm {
            status: 409,
            message: format!("Connect {owner_email}'s Outlook or Gmail first"),
            code: "no_mailbox".into(),
        });
    };
    let to: String = to.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    if !to.contains('@') {
        return Err(Fail::abm(400, "That person has no email address"));
    }
    let base = base();
    let fail = |e: gtm_connections::proxy::ProxyError| {
        eprintln!("abm mailbox send ({kind}): {} {}", e.status, e.message);
        if [401, 403, 404].contains(&e.status) {
            Fail::Abm {
                status: 409,
                message: format!("{owner_email}'s mailbox needs connecting again"),
                code: "no_mailbox".into(),
            }
        } else if (400..500).contains(&e.status) && e.status != 408 {
            Fail::abm(502, "That didn't send. Try again in a few minutes.")
        } else {
            Fail::Abm {
                status: 502,
                message: format!(
                    "This may have gone out. Check {owner_email}'s Sent folder before sending again."
                ),
                code: UNSURE.into(),
            }
        }
    };
    if kind == "gmail" {
        let r = Req {
            endpoint: "https://gmail.googleapis.com/gmail/v1/users/me/messages/send".into(),
            method: Some("POST".into()),
            body: Some(json!({ "raw": gmail_raw_with(&to, subject, body, msg_id) })),
            ..Req::default()
        };
        let j = proxy_account_once(db, &base, company, &account, &r)
            .await
            .map_err(fail)?;
        return Ok(json!({ "id": j["id"], "threadId": j["threadId"], "via": "gmail" }));
    }
    let subject: String = subject
        .chars()
        .filter(|c| *c != '\r' && *c != '\n')
        .collect();
    let mut message = json!({ "subject": subject, "body": { "contentType": "Text", "content": body }, "toRecipients": [{ "emailAddress": { "address": to } }] });
    if let Some(m) = msg_id {
        message["internetMessageHeaders"] = json!([{ "name": "x-gtm-send", "value": m }]);
    }
    let r = Req {
        endpoint: "https://graph.microsoft.com/v1.0/me/sendMail".into(),
        method: Some("POST".into()),
        body: Some(json!({ "message": message, "saveToSentItems": true })),
        ..Req::default()
    };
    proxy_account_once(db, &base, company, &account, &r)
        .await
        .map_err(fail)?;
    Ok(json!({ "id": null, "threadId": null, "via": "outlook" }))
}

/// Reconcile a Gmail send whose answer was lost: look its Message-ID up in the owner's mailbox. Some(id) when found;
/// None when not found or the mailbox can't be asked (then the person checks; not finding it proves nothing).
pub async fn find_sent_gmail(
    db: &PgPool,
    company: &str,
    owner_email: &str,
    msg_id: &str,
) -> Option<(String, Option<String>)> {
    let (kind, account) = active_box(db, company, owner_email).await.ok().flatten()?;
    if kind != "gmail" {
        return None;
    }
    let r = Req {
        endpoint: "https://gmail.googleapis.com/gmail/v1/users/me/messages".into(),
        method: Some("GET".into()),
        query: vec![("q".into(), format!("rfc822msgid:{msg_id}"))],
        ..Req::default()
    };
    let j = proxy_account(db, &base(), company, &account, &r)
        .await
        .ok()?;
    let m = j["messages"].as_array()?.first()?.clone();
    Some((
        m["id"].as_str()?.to_owned(),
        m["threadId"].as_str().map(str::to_owned),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gmail_message_is_plain_text_without_injected_headers() {
        let raw = gmail_raw("a@b.com\r\nBcc: x@y.com", "Hi ✓", "Line one\nLine two");
        let msg = String::from_utf8(
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(raw)
                .expect("b64"),
        )
        .expect("utf8");
        assert!(msg.starts_with("To: a@b.comBcc: x@y.com\r\nSubject: =?UTF-8?B?"));
        assert!(!msg.contains("\r\nBcc:"));
        let body = msg
            .split("\r\n\r\n")
            .nth(1)
            .expect("body")
            .replace("\r\n", "");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(body)
                .expect("body b64"),
            b"Line one\nLine two"
        );
    }
}
