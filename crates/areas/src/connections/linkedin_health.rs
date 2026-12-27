//! "Connected" means LinkedIn answered (Node `pipeline/connections/linkedin-health.ts`). The connector's own
//! status can say ACTIVE while LinkedIn answers every call with 401, so the screens said Connected and posts failed on
//! the morning they were due. Every hour we ask LinkedIn who this is; a refusal marks the connection expired with a
//! plain reason (LinkedIn's own words kept for Admin), emails once, and holds the posts. When LinkedIn accepts it again
//! (or they reconnect), posts that failed for that reason go out by themselves.

use super::Conns;
use super::linkedin::{FOUNDER, LiProxy, parse_me};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const HOUR_MS: i64 = 3_600_000;

fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
fn ms_of(iso: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|d| d.timestamp_millis())
}

/// LinkedIn (or the connector) saying the sign-in itself isn't accepted, as opposed to a slow or busy answer.
pub fn refused_msg(m: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b401\b|AUTHENTICATION_FAILED|could not authenticate|invalid.?(access.?)?token|EXPIRED_ACCESS_TOKEN|REVOKED_ACCESS_TOKEN|unauthori[sz]ed|token.{0,20}(expired|revoked)").expect("re")
    });
    R.is_match(m)
}
fn same_acct(v: &Value, acct: Option<&str>) -> bool {
    match acct {
        Some(a) => v.as_str() == Some(a),
        None => v.is_null(),
    }
}
/// We marked it expired because LinkedIn refused it (the connector may still say ACTIVE).
pub fn held_by_us(info: &Value, acct: Option<&str>) -> bool {
    let h = &info["health"];
    h["ok"] == false && same_acct(&h["for"], acct)
}
/// LinkedIn was asked about this account within the hour.
pub fn health_fresh(info: &Value, acct: Option<&str>) -> bool {
    let h = &info["health"];
    h.is_object()
        && same_acct(&h["for"], acct)
        && h["at"]
            .as_str()
            .and_then(ms_of)
            .is_some_and(|at| chrono::Utc::now().timestamp_millis() - at < HOUR_MS)
}
/// "Dec 2", as `toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" })`.
fn day(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|d| d.with_timezone(&chrono::Utc).format("%b %-d").to_string())
        .unwrap_or_else(|_| "Invalid Date".into())
}
/// What the customer reads (Connections, People, the post).
pub fn refusal_line(since: &str) -> String {
    format!(
        "LinkedIn stopped accepting this connection on {} · reconnect LinkedIn",
        day(since)
    )
}
/// The refusal line for a row that isn't active because LinkedIn refused it, else None.
pub fn refusal_of(status: &str, info: &Value, acct: Option<&str>) -> Option<String> {
    if status == "active" || !held_by_us(info, acct) {
        return None;
    }
    let h = &info["health"];
    let since = h["since"].as_str().or_else(|| h["at"].as_str())?;
    Some(refusal_line(since))
}

/// Whose connection: the founder's (the workspace row) or a teammate's.
pub struct Who<'a> {
    pub company: &'a str,
    pub person: &'a str,
    pub account: Option<&'a str>,
}

async fn write(
    c: &Conns,
    w: &Who<'_>,
    info: &Value,
    status: &str,
    error: Option<&str>,
    read_ok: bool,
) {
    let r = if w.person == FOUNDER {
        sqlx::query(
            "update connections set account_info = $3, account_info_at = case when $5 then now() else account_info_at end, status = $4, last_error = $6, last_checked_at = now()
              where company_id::text = $1 and tool_key = 'linkedin' and account_id is not distinct from $2",
        )
        .bind(w.company)
        .bind(w.account)
        .bind(info)
        .bind(status)
        .bind(read_ok)
        .bind(error)
        .execute(&c.db)
        .await
    } else {
        sqlx::query(
            "update linkedin_people set account_info = $4, account_info_at = case when $6 then now() else account_info_at end, status = $5, last_error = $7, last_checked_at = now()
              where company_id::text = $1 and person_id = $2 and account_id is not distinct from $3",
        )
        .bind(w.company)
        .bind(w.person)
        .bind(w.account)
        .bind(info)
        .bind(status)
        .bind(read_ok)
        .bind(error)
        .execute(&c.db)
        .await
    };
    if let Err(e) = r {
        eprintln!("LinkedIn health write: {e}");
    }
}

/// Ask LinkedIn who this is. Accepted → who it is (pages too when `full`) and healthy; refused → expired with the
/// reason; anything else (slow, busy) → unchanged, asked again next time. The account info now.
pub async fn check_connection(
    c: &Conns,
    w: &Who<'_>,
    prev: &Value,
    full: bool,
    li: &LiProxy<'_>,
) -> Value {
    let me = match li.me().await {
        Ok(raw) => parse_me(&raw),
        Err(raw) => {
            if !refused_msg(&raw) {
                eprintln!("LinkedIn who: {}", js::slice(&raw, 200));
                return prev.clone();
            }
            return mark_refused(c, w, &raw, prev).await;
        }
    };
    let pages = if full {
        li.pages().await
    } else {
        prev["pages"].as_array().cloned().unwrap_or_default()
    };
    let mut info = me;
    info["pages"] = Value::Array(pages);
    info["for"] = json!(w.account);
    info["health"] = json!({ "ok": true, "at": now_iso(), "for": w.account });
    write(c, w, &info, "active", None, true).await;
    // Back after a refusal, or a new account (they reconnected): posts held for this go out now.
    let was = &prev["health"];
    if !(was["ok"] == true && same_acct(&was["for"], w.account)) {
        requeue_held(c, w.company).await;
    }
    info
}

/// LinkedIn refused this connection (the hourly ask, or a post that just failed with 401).
pub async fn mark_refused(c: &Conns, w: &Who<'_>, raw: &str, prev: &Value) -> Value {
    let at = now_iso();
    let was = &prev["health"];
    let same = was["ok"] == false && same_acct(&was["for"], w.account);
    let since = if same {
        was["since"]
            .as_str()
            .or_else(|| was["at"].as_str())
            .unwrap_or(&at)
            .to_owned()
    } else {
        at.clone()
    };
    let mailed = same && js::truthy(&was["mailed"]);
    let mut info = if prev.is_object() {
        prev.clone()
    } else {
        json!({ "urn": null, "name": "LinkedIn member", "pages": [] })
    };
    info["health"] = json!({ "ok": false, "at": at, "for": w.account, "since": since, "raw": js::slice(raw, 300), "mailed": mailed });
    let line = refusal_line(&since);
    write(c, w, &info, "expired", Some(&line), false).await;
    if !mailed && mail_refused(c, w, &since).await {
        info["health"]["mailed"] = json!(true);
        write(c, w, &info, "expired", Some(&line), false).await;
    }
    info
}

/// One email when it breaks: what stopped, which posts wait, and the one place to fix it.
async fn mail_refused(c: &Conns, w: &Who<'_>, since: &str) -> bool {
    if std::env::var("RESEND_API_KEY").map_or(true, |k| k.is_empty()) {
        return false;
    }
    let by: Option<String> = sqlx::query_scalar(
        "select connected_by from connections where company_id::text = $1 and tool_key = 'linkedin'",
    )
    .bind(w.company)
    .fetch_optional(&c.db)
    .await
    .ok()
    .flatten()
    .flatten();
    let owner: Option<String> = sqlx::query_scalar(
        "select email from members where workspace_id::text = $1 and role = 'owner' order by joined_at nulls last limit 1",
    )
    .bind(w.company)
    .fetch_optional(&c.db)
    .await
    .ok()
    .flatten();
    let first = crate::b::budgets::email_of(&c.db, w.company, by.as_deref().unwrap_or("")).await;
    let to: Vec<String> = [first, owner].into_iter().flatten().collect();
    if to.is_empty() {
        return false;
    }
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(w.company)
            .fetch_optional(&c.db)
            .await
            .ok()
            .flatten();
    let waiting: Vec<String> = doc
        .as_ref()
        .and_then(|d| d["social"]["posts"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|p| p["state"] == "scheduled" && p["account"] != "page")
        .map(|p| {
            let t = if p["title"].is_null() {
                "A post".to_owned()
            } else {
                js::string(&p["title"])
            };
            js::slice(&t, 80)
        })
        .collect();
    let list = if waiting.is_empty() {
        "Nothing is scheduled right now.".to_owned()
    } else {
        format!(
            "{} scheduled post{} waiting:\n{}\n\nThey go out as soon as you reconnect.",
            waiting.len(),
            if waiting.len() == 1 { " is" } else { "s are" },
            waiting
                .iter()
                .take(10)
                .map(|t| format!("- {t}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    let text = [
        format!(
            "LinkedIn stopped accepting your connection on {}, so posts can't go out until it's reconnected.",
            day(since)
        ),
        String::new(),
        list,
        String::new(),
        format!("Reconnect LinkedIn: {}/connections#linkedin", c.app_url),
    ]
    .join("\n");
    // One email per break (its first refusal), however often the check runs before that is saved.
    let once = crate::b::mail::Once {
        company: w.company,
        kind: "email.linkedin_health",
        target: w.account.unwrap_or("linkedin"),
        rev: since,
        who: gtm_db::effects::Who::rule("health.alerts"),
    };
    crate::b::mail::send_once_said(
        &c.db,
        &once,
        &to,
        "LinkedIn stopped working: reconnect it to keep posting",
        &text,
    )
    .await
    .is_ok()
}

/// Posts that failed because LinkedIn refused the connection (last 7 days) go back on the schedule for now.
pub async fn requeue_held(c: &Conns, company: &str) -> usize {
    for _ in 0..4 {
        let row: Option<(Value, i32)> = sqlx::query_as(
            "select doc, version from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(company)
        .fetch_optional(&c.db)
        .await
        .ok()
        .flatten();
        let Some((mut doc, version)) = row else {
            return 0;
        };
        let now = chrono::Utc::now();
        let at = now_iso();
        let mut n = 0;
        if let Some(posts) = doc["social"]["posts"].as_array_mut() {
            for p in posts.iter_mut() {
                let failed_at = p["failed"]["at"].as_str().and_then(ms_of);
                if p["state"] != "review"
                    || !js::truthy(&p["failed"]["reconnect"])
                    || failed_at.is_none_or(|f| now.timestamp_millis() - f > 7 * 86_400_000)
                {
                    continue;
                }
                p["state"] = json!("scheduled");
                p["slot"] = json!(at);
                if let Some(o) = p.as_object_mut() {
                    o.shift_remove("failed");
                }
                let line = json!({ "at": at, "text": "LinkedIn accepts the connection again · posting now" });
                match p["log"].as_array_mut() {
                    Some(l) => l.insert(0, line),
                    None => p["log"] = json!([line]),
                }
                n += 1;
            }
        }
        if n == 0 {
            return 0;
        }
        let saved: Option<i32> = sqlx::query_scalar(
            "update company_state set doc = $2, version = version + 1, updated_at = now(), updated_by = 'linkedin'
              where company_id = $1 and key = 'gtm' and version = $3 returning version",
        )
        .bind(company)
        .bind(&doc)
        .bind(version)
        .fetch_optional(&c.db)
        .await
        .ok()
        .flatten();
        if saved.is_some() {
            return n;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusals_and_lines() {
        assert!(refused_msg("401 {\"message\":\"Could not authenticate\"}"));
        assert!(refused_msg("EXPIRED_ACCESS_TOKEN"));
        assert!(refused_msg("the token has expired"));
        assert!(!refused_msg("502 timed out"));
        assert_eq!(
            refusal_line("2026-12-02T09:00:00.000Z"),
            "LinkedIn stopped accepting this connection on Dec 2 · reconnect LinkedIn"
        );
        let info = json!({ "health": { "ok": false, "at": "2026-12-03T00:00:00.000Z", "since": "2026-12-02T00:00:00.000Z", "for": "ca_1" } });
        assert!(held_by_us(&info, Some("ca_1")));
        assert!(!held_by_us(&info, Some("ca_2")));
        assert_eq!(
            refusal_of("expired", &info, Some("ca_1")).as_deref(),
            Some("LinkedIn stopped accepting this connection on Dec 2 · reconnect LinkedIn")
        );
        assert_eq!(refusal_of("active", &info, Some("ca_1")), None);
        assert!(!health_fresh(&info, Some("ca_1")));
    }
}
