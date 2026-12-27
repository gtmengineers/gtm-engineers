//! Account score and stage (Node `pipeline/abm/score.ts`, the same math as the screens).
//! Score = Σ weight(kind) × decay(age), capped at 100. Decay: full 0–7 days, 0.75× to 30, 0.5× to 89, gone at 90.
//! Trend = today's score against the score 7 days ago. Stage: Opportunity (open deal on the CRM record, or marked by
//! hand) → Engaged (score ≥ threshold and at least one known person) → Aware (any signal in 90 days) → Unknown.
use super::{DAY_MS, Result, settings};
use serde_json::Value;
use sqlx::PgPool;

pub const STAGES: [&str; 4] = ["unknown", "aware", "engaged", "opportunity"];

/// Which weight a signal kind uses.
pub fn kind_weight(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "visit_high" => "highIntent",
        "visit" => "visit",
        "multi_person" => "multi",
        "form" => "form",
        "ad" | "ad_engaged" => "ad",
        "ad_impression" => "adSeen",
        "ad_click" => "adClick",
        "email_reply" => "email",
        "hiring" => "hiring",
        "funding" => "funding",
        "news" => "news",
        "job_change" => "job",
        _ => return None,
    })
}
pub fn kind_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "visit_high" => "High-intent visit",
        "visit" => "Page visit",
        "multi_person" => "Several people visiting",
        "form" => "Form filled",
        "ad" => "Ad engagement",
        "ad_impression" => "Saw your ad",
        "ad_click" => "Clicked your ad",
        "ad_engaged" => "Engaged with your ad",
        "email_reply" => "Email reply",
        "hiring" => "Hiring for the role",
        "funding" => "Funding",
        "news" => "In the news",
        "job_change" => "Champion changed jobs",
        _ => return None,
    })
}
pub fn stage_rank(s: &str) -> i32 {
    STAGES.iter().position(|x| *x == s).map_or(-1, |i| i as i32)
}

pub fn decay(age_days: f64) -> f64 {
    if age_days <= 7. {
        1.
    } else if age_days <= 30. {
        0.75
    } else if age_days < 90. {
        0.5
    } else {
        0.
    }
}

/// `scoreOf`: signals as (kind, at in ms).
pub fn score_of(signals: &[(String, i64)], st: &Value, at: i64) -> i64 {
    let mut total = 0.;
    for (kind, t) in signals {
        let w = kind_weight(kind).map_or(0., |k| settings::weight(st, k));
        total += w * decay((at - t) as f64 / DAY_MS as f64);
    }
    ((total + 0.5).floor() as i64).min(100)
}

pub fn stage_of(
    score: i64,
    people: i64,
    recent: bool,
    open_deal: bool,
    manual: Option<&str>,
    st: &Value,
) -> &'static str {
    if open_deal || manual == Some("opportunity") {
        "opportunity"
    } else if score as f64 >= settings::n(st, "threshold") && people > 0 {
        "engaged"
    } else if recent {
        "aware"
    } else {
        "unknown"
    }
}

fn yes(v: &Value, open: bool) -> bool {
    let s = crate::toolkit::js::string(v).to_lowercase();
    matches!(s.as_str(), "yes" | "true" | "1") || (open && s == "open")
}
/// Yes / true / 1 (Outbound's flags).
pub fn is_yes(v: &Value) -> bool {
    !v.is_null() && yes(v, false)
}
/// An open deal on Outbound's company record: open_deal = yes, or a deal stage that isn't closed.
pub fn open_deal_in(attrs: &Value) -> bool {
    if !attrs.is_object() {
        return false;
    }
    if !attrs["open_deal"].is_null() && yes(&attrs["open_deal"], true) {
        return true;
    }
    let st = if attrs["deal_stage"].is_null() {
        String::new()
    } else {
        crate::toolkit::js::string(&attrs["deal_stage"]).to_lowercase()
    };
    !st.is_empty()
        && !["closed", "lost", "won", "none"]
            .iter()
            .any(|w| st.contains(w))
}

type AccRow = (String, String, Option<String>, Option<Value>);

/// Recompute score, trend and stage for one company's accounts (or one). Records stage changes.
pub async fn recompute(
    db: &PgPool,
    company: &str,
    account: Option<&str>,
) -> Result<Vec<(String, String, String)>> {
    let st = settings::get(db, company).await?;
    let accounts: Vec<AccRow> = sqlx::query_as(
        "select a.id, a.stage, a.manual_stage, e.attrs from abm_accounts a left join entities e on e.id::text = a.entity_id
         where a.company_id = $1 and ($2::text is null or a.id = $2) and a.excluded is distinct from 'removed'",
    )
    .bind(company)
    .bind(account)
    .fetch_all(db)
    .await?;
    if accounts.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<String> = accounts.iter().map(|a| a.0.clone()).collect();
    let now = chrono::Utc::now().timestamp_millis();
    let since = chrono::DateTime::from_timestamp_millis(now - 97 * DAY_MS).unwrap_or_default();
    let sigs: Vec<(String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "select account_id, kind, at from abm_signals where company_id = $1 and account_id = any($2) and at > $3",
    )
    .bind(company)
    .bind(&ids)
    .bind(since)
    .fetch_all(db)
    .await?;
    let people: Vec<(String, i64)> = sqlx::query_as(
        "select account_id, count(*)::int8 from abm_people where company_id = $1 and account_id = any($2) group by account_id",
    )
    .bind(company)
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let t = now;
    let at = chrono::DateTime::from_timestamp_millis(t).unwrap_or_default();
    let mut moved = vec![];
    let mut by_account: std::collections::HashMap<String, Vec<(String, i64)>> =
        std::collections::HashMap::new();
    for (acc, kind, at) in sigs {
        by_account
            .entry(acc)
            .or_default()
            .push((kind, at.timestamp_millis()));
    }
    for (id, stage_was, manual, attrs) in accounts {
        let mine = by_account.remove(&id).unwrap_or_default();
        let score = score_of(&mine, &st, t);
        let old: Vec<(String, i64)> = mine
            .iter()
            .filter(|x| x.1 <= t - 7 * DAY_MS)
            .cloned()
            .collect();
        let score7 = score_of(&old, &st, t - 7 * DAY_MS);
        let recent = mine.iter().any(|x| t - x.1 < 90 * DAY_MS);
        let n = people.iter().find(|p| p.0 == id).map_or(0, |p| p.1);
        let stage = stage_of(
            score,
            n,
            recent,
            open_deal_in(&attrs.unwrap_or(Value::Null)),
            manual.as_deref(),
            &st,
        );
        let last = mine
            .iter()
            .map(|x| x.1)
            .max()
            .and_then(chrono::DateTime::from_timestamp_millis);
        let mut tx = db.begin().await?;
        // Fenced inside a chat tool call.
        crate::b::runs::owned_in(&mut tx).await?;
        sqlx::query(
            "update abm_accounts set score = $2, score_7d = $3, stage = $4, stage_since = case when stage = $4 then stage_since else $5 end,
             scored_at = $5, last_signal_at = $6 where id = $1",
        )
        .bind(&id)
        .bind(score as i32)
        .bind(score7 as i32)
        .bind(stage)
        .bind(at)
        .bind(last)
        .execute(&mut *tx)
        .await?;
        if stage != stage_was {
            sqlx::query("insert into abm_stage_history (company_id, account_id, stage, at) values ($1, $2, $3, $4)")
                .bind(company)
                .bind(&id)
                .bind(stage)
                .bind(at)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        if stage != stage_was {
            moved.push((id, stage_was, stage.to_owned()));
        }
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn math() {
        let st = settings::defaults();
        let now = 100 * DAY_MS;
        let s = vec![
            ("visit_high".to_owned(), now - DAY_MS),
            ("visit".to_owned(), now - 10 * DAY_MS),
            ("form".to_owned(), now - 40 * DAY_MS),
            ("news".to_owned(), now - 95 * DAY_MS),
        ];
        // 20 + 4×0.75 + 30×0.5 = 38
        assert_eq!(score_of(&s, &st, now), 38);
        assert_eq!(stage_of(38, 1, true, false, None, &st), "aware");
        assert_eq!(stage_of(40, 1, true, false, None, &st), "engaged");
        assert_eq!(stage_of(40, 0, true, false, None, &st), "aware");
        assert_eq!(
            stage_of(0, 0, false, false, Some("opportunity"), &st),
            "opportunity"
        );
        assert!(open_deal_in(&json!({"deal_stage": "Proposal"})));
        assert!(!open_deal_in(&json!({"deal_stage": "Closed lost"})));
        assert!(open_deal_in(&json!({"open_deal": "Open"})));
        assert!(!open_deal_in(&json!(null)));
    }
}
