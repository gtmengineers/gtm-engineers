//! One ABM document per company, the shape the screens use (Node `abm-flow/store.ts`, `lib/abm-flow.ts` emptyFlow).
//! Saves are optimistic: a save from an older version is refused. The worker changes documents only through
//! `mutate`, which retries on a clash.

use crate::abm_linkedin::{Fail, R};
use chrono::Datelike;
use serde_json::{Value, json};
use sqlx::PgPool;

/// A save from an older version.
#[derive(Debug)]
pub enum SaveError {
    Conflict,
    Db(sqlx::Error),
}
impl From<sqlx::Error> for SaveError {
    fn from(e: sqlx::Error) -> Self {
        SaveError::Db(e)
    }
}
impl From<SaveError> for Fail {
    fn from(e: SaveError) -> Self {
        match e {
            SaveError::Conflict => Fail::Other("Changed somewhere else".into()),
            SaveError::Db(e) => e.into(),
        }
    }
}

/// The stored document and its version; (emptyFlow(), 0) when there's none.
pub async fn load(db: &PgPool, company: &str) -> R<(Value, i64)> {
    let r: Option<(Value, i32)> =
        sqlx::query_as("select doc, version from abm_flow where company_id = $1")
            .bind(company)
            .fetch_optional(db)
            .await?;
    Ok(match r {
        Some((d, v)) => (d, i64::from(v)),
        None => (empty_flow(""), 0),
    })
}

/// Saves `doc` if the stored version is still `version` (0 = nothing stored yet). Returns the new version.
pub async fn save(db: &PgPool, company: &str, doc: &Value, version: i64) -> Result<i64, SaveError> {
    let r: Option<i32> = if version == 0 {
        sqlx::query_scalar("insert into abm_flow (company_id, doc, version) values ($1, $2::jsonb, 1) on conflict (company_id) do nothing returning version")
            .bind(company)
            .bind(doc.to_string())
            .fetch_optional(db)
            .await?
    } else {
        sqlx::query_scalar("update abm_flow set doc = $2::jsonb, version = version + 1, updated_at = now() where company_id = $1 and version = $3 returning version")
            .bind(company)
            .bind(doc.to_string())
            .bind(version as i32)
            .fetch_optional(db)
            .await?
    };
    r.map(i64::from).ok_or(SaveError::Conflict)
}

/// Load, change, save; retried when a person saved in between. None when the company has no document.
pub async fn mutate<T>(
    db: &PgPool,
    company: &str,
    mut f: impl FnMut(&mut Value) -> T,
) -> R<Option<T>> {
    for _ in 0..4 {
        let (mut doc, version) = load(db, company).await?;
        if version == 0 {
            return Ok(None);
        }
        let out = f(&mut doc);
        match save(db, company, &doc, version).await {
            Ok(_) => return Ok(Some(out)),
            Err(SaveError::Conflict) => {}
            Err(SaveError::Db(e)) => return Err(e.into()),
        }
    }
    Err(SaveError::Conflict.into())
}

/// Companies that have ABM set up (a stored document).
pub async fn companies(db: &PgPool) -> R<Vec<String>> {
    Ok(sqlx::query_scalar("select company_id from abm_flow")
        .fetch_all(db)
        .await?)
}

const MON: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn step(key: &str, name: &str, kind: &str, sub: &str) -> Value {
    json!({ "key": key, "name": name, "kind": kind, "sub": sub })
}

/// The five stage plays every workspace starts with.
pub fn default_plays() -> Value {
    json!([
        { "id": "warm", "name": "Warm up new accounts", "stage": "target", "stops": "it moves to Aware", "on": true,
          "steps": [step("people", "Find people", "data", "Buying roles"), step("research", "Research", "ai", "Weekly"), step("aud", "Audience", "to", "LinkedIn ads"), step("ads", "Thought-leadership ads", "to", "LinkedIn")], "cells": {} },
        { "id": "proof", "name": "Show them proof", "stage": "aware", "stops": "it moves to Interested", "on": true,
          "steps": [step("research", "Research", "ai", "Weekly"), step("ads", "Proof ads", "to", "LinkedIn"), step("post", "Rep post", "ai", "You approve")], "cells": {} },
        { "id": "group", "name": "Win the buying group", "stage": "interested", "stops": "it moves to Sales working", "on": true,
          "steps": [step("people", "Find people", "data", "Buying roles"), step("research", "Research", "ai", "Tue + Thu"), step("aud", "Audience", "to", "LinkedIn ads"), step("page", "Page", "ai", "You approve"), step("invite", "Roundtable", "to", "Ads + rep")],
          "cells": {} },
        { "id": "rep", "name": "Back up the rep", "stage": "sales", "stops": "a deal opens", "on": true,
          "steps": [step("research", "Research", "ai", "Daily"), step("case", "Business case page", "ai", "You approve"), step("mail", "Mail a useful resource", "to", "Direct mail"), step("brief", "Brief for the rep", "ai", "To the owner")],
          "cells": {} },
        { "id": "close", "name": "Help close", "stage": "opportunity", "stops": "it is won or lost", "on": true,
          "steps": [step("ads", "Case study ads", "to", "LinkedIn"), step("case", "Business case page", "ai", "You approve")], "cells": {} },
    ])
}

/// The quarter a new plan is for (the app's `quarterNow`): this one, or the next when under 6 weeks are left ("Q1 2027"
/// on 21 Dec 2026; the year only when it isn't this one). (quarter, from, to).
pub fn quarter_now(now: chrono::NaiveDateTime) -> (String, String, String) {
    let first = |y: i32, m0: u32| {
        let (y, m0) = (y + (m0 / 12) as i32, m0 % 12);
        chrono::NaiveDate::from_ymd_opt(y, m0 + 1, 1).unwrap_or_default()
    };
    let y0 = now.year();
    let (mut q, mut y) = (now.month0() / 3, y0);
    let next = first(y0, q * 3 + 3)
        .and_hms_opt(0, 0, 0)
        .unwrap_or_default();
    if next - now < chrono::Duration::days(42) {
        q += 1;
        if q > 3 {
            q = 0;
            y += 1;
        }
    }
    let last = first(y, q * 3 + 3).pred_opt().map_or(30, |d| d.day());
    let qs = if y == y0 {
        format!("Q{}", q + 1)
    } else {
        format!("Q{} {y}", q + 1)
    };
    (
        qs,
        format!("{} 1", MON[(q * 3) as usize]),
        format!("{} {last}", MON[(q * 3 + 2) as usize]),
    )
}

/// An empty workspace (before the plan): Node `emptyFlow(lead)`. The quarter is this server's local date.
pub fn empty_flow(lead: &str) -> Value {
    let (quarter, from, to) = quarter_now(chrono::Local::now().naive_local());
    json!({
        "v": 1,
        "plan": {
            "quarter": quarter, "from": from, "to": to,
            "goal": { "opps": 0, "accounts": 0, "budget": 0, "perRep": 0 }, "yes": [], "no": [], "fitFrom": "From your ICP",
            "checks": { "hot": { "kind": "daily", "time": "7:00" }, "interested": { "kind": "days", "days": ["Tue", "Thu"], "time": "10:00" }, "cold": { "kind": "weekly", "time": "7:00" } },
            "signed": {}, "lead": lead, "salesLead": "", "reps": [],
        },
        "accounts": [], "plays": default_plays(), "candidates": [], "nextList": { "meeting": "" }, "weekly": { "at": "Tue", "decisions": "" },
        "setup": { "step": 1, "done": false, "signs": [], "picked": [], "connected": { "hubspot": false, "slack": false, "tag": false, "linkedin": false } },
        "finds": [], "creatives": [], "campaigns": [], "pages": [], "sample": false, "team": [],
    })
}

#[cfg(test)]
mod quarter_tests {
    use super::quarter_now;
    fn at(y: i32, m: u32, d: u32) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(y, m, d)
            .and_then(|x| x.and_hms_opt(12, 0, 0))
            .expect("a date")
    }
    #[test]
    fn next_quarter_when_under_six_weeks_left() {
        assert_eq!(
            quarter_now(at(2026, 12, 21)),
            ("Q1 2027".into(), "Jan 1".into(), "Mar 31".into())
        );
        assert_eq!(
            quarter_now(at(2026, 10, 2)),
            ("Q4".into(), "Oct 1".into(), "Dec 31".into())
        );
        assert_eq!(
            quarter_now(at(2027, 3, 1)),
            ("Q2".into(), "Apr 1".into(), "Jun 30".into())
        );
    }
}
