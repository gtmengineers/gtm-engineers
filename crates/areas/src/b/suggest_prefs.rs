//! Settings › Notifications: what the agents may suggest, when they stay quiet, and when the morning brief
//! is made. The view `chief.suggestionPrefs` reads `suggestion_prefs` (migrations 0078, 0082 and 0085); the switches
//! write through `chief.suggestionsMute` and `chief.suggestionsQuiet` (suggest.rs), the brief time through
//! [`set_brief`], and weekends, urgent-breaks-through, pause, known changes and the writing AI through
//! `chief.suggestionPrefsSet` (suggest_learn.rs). Reads only our own table.
use super::{Error, R, ViewQuery, now_iso, page};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// The brief time when none was picked (migration 0082: null = the default, 09:00 since 24 Dec).
pub const BRIEF_DEFAULT: &str = "09:00";

/// `{ summary: { kinds: [{ kind, agent, muted }], quietFrom, quietTo, briefAt, weekendsOff, urgentBreaksThrough,
/// pausedUntil, knownChanges, writer } }`. `briefAt` is "HH:MM" or "off"; quiet hours show 19–8 when none were picked.
pub async fn view(db: &PgPool, co: &str, _q: &ViewQuery) -> R<Value> {
    let r = sqlx::query(
        "select muted, quiet_from, quiet_to, brief_at, extract(epoch from updated_at)::bigint as v
           from suggestion_prefs where company_id = $1::uuid",
    )
    .bind(co)
    .fetch_optional(db)
    .await?;
    let (muted, from, to, brief, version): (
        Vec<String>,
        Option<i16>,
        Option<i16>,
        Option<String>,
        i64,
    ) = match r {
        Some(r) => (
            r.get("muted"),
            r.get("quiet_from"),
            r.get("quiet_to"),
            r.get("brief_at"),
            r.get("v"),
        ),
        None => (vec![], None, None, None, 0),
    };
    let kinds: Vec<Value> = super::suggest::KINDS
        .iter()
        .map(|k| {
            json!({ "kind": k, "agent": k.split('.').next().unwrap_or("chief"), "muted": muted.iter().any(|m| m == k) })
        })
        .collect();
    let more = super::suggest_deliver::prefs(db, co).await?;
    let quiet = more.quiet();
    let mut summary = json!({
        "kinds": kinds,
        "quietFrom": quiet.map(|q| q.0).or(from),
        "quietTo": quiet.map(|q| q.1).or(to),
        "briefAt": brief.unwrap_or_else(|| BRIEF_DEFAULT.to_owned()),
    });
    if let (Some(s), Value::Object(m)) = (
        summary.as_object_mut(),
        super::suggest_learn::prefs_more(&more),
    ) {
        s.extend(m);
    }
    Ok(page(version, summary, vec![], &now_iso()))
}

/// "HH:MM" (00:00–23:59) or "off".
pub fn brief_ok(at: &str) -> bool {
    if at == "off" {
        return true;
    }
    let b = at.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit())
        && at[..2].parse::<u8>().is_ok_and(|h| h < 24)
        && at[3..].parse::<u8>().is_ok_and(|m| m < 60)
}

/// The morning brief's time ("HH:MM" in the company's time zone) or "off" (no brief).
pub async fn set_brief(db: &PgPool, co: &str, at: &str) -> R<String> {
    if !brief_ok(at) {
        return Err(Error::Bad("Pick a time for the morning brief".into()));
    }
    sqlx::query(
        "insert into suggestion_prefs (company_id, brief_at, updated_at) values ($1::uuid, $2, now())
         on conflict (company_id) do update set brief_at = excluded.brief_at, updated_at = now()",
    )
    .bind(co)
    .bind(at)
    .execute(db)
    .await?;
    Ok(at.to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn brief_times() {
        for ok in ["08:30", "00:00", "23:59", "off"] {
            assert!(super::brief_ok(ok), "{ok}");
        }
        for bad in ["8:30", "24:00", "12:60", "", "noon", "08-30", "08:3x"] {
            assert!(!super::brief_ok(bad), "{bad}");
        }
    }
}
