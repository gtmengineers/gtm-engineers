//! Signals (Node `pipeline/abm/signals.ts`). Every source writes through `add_signal` (deduped by key, per company),
//! which rescores the account and wakes the plays. Visits from companies not in the list are kept as "not in your
//! list" (abm_unmatched).
use super::{DAY_MS, Result, enqueue, iso, new_id, norm_domain_str, score, settings, short_hash};
use serde_json::{Value, json};
use sqlx::PgPool;

pub struct NewSignal<'a> {
    pub account: Option<&'a str>,
    pub domain: Option<&'a str>,
    pub person: Option<&'a str>,
    pub kind: &'a str,
    pub at: Option<chrono::DateTime<chrono::Utc>>,
    pub source: &'a str,
    pub detail: Value,
    pub dedupe_key: String,
}

fn cut(s: &str, n: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&u)
}

/// Insert one signal once. Its id when new (None for a duplicate). Rescoring and plays happen unless `quiet`.
pub async fn add_signal(
    db: &PgPool,
    company: &str,
    s: NewSignal<'_>,
    quiet: bool,
) -> Result<Option<String>> {
    let st = settings::get(db, company).await?;
    let at = s.at.unwrap_or_else(chrono::Utc::now);
    let w = score::kind_weight(s.kind).map_or(0., |k| settings::weight(&st, k));
    let id: Option<String> = sqlx::query_scalar(
        "insert into abm_signals (id, company_id, account_id, domain, person_id, kind, weight, at, source, detail, dedupe_key, evaluated)
         values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) on conflict (company_id, dedupe_key) do nothing returning id",
    )
    .bind(new_id("sg"))
    .bind(company)
    .bind(s.account)
    .bind(s.domain)
    .bind(s.person)
    .bind(s.kind)
    .bind(w.round() as i32)
    .bind(at)
    .bind(cut(s.source, 60))
    .bind(&s.detail)
    .bind(cut(&s.dedupe_key, 300))
    .bind(s.account.is_none() && s.kind != "job_change")
    .fetch_optional(db)
    .await?;
    if id.is_some() && !quiet {
        after_signals(db, company, s.account).await?;
    }
    Ok(id)
}

/// After new signals: rescore (one account or all) and let the plays look at what's new.
pub async fn after_signals(db: &PgPool, company: &str, account: Option<&str>) -> Result<()> {
    score::recompute(db, company, account).await?;
    enqueue(
        db,
        "abm_plays",
        json!({ "companyId": company }),
        Some(format!("abm_plays:{company}")),
    )
    .await
}

/// Which path counts as high intent.
pub fn is_high_intent(path: &str, list: &[String]) -> bool {
    let low = path.to_lowercase();
    let p = format!(
        "/{}",
        low.split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_start_matches('/')
    );
    list.iter()
        .any(|h| p == *h || p.starts_with(&format!("{h}/")) || p.starts_with(&format!("{h}-")))
}

async fn account_for(
    db: &PgPool,
    company: &str,
    account: Option<&str>,
    domain: Option<&str>,
) -> Result<Option<(String, String)>> {
    if let Some(a) = account {
        let r: Option<(String, String)> = sqlx::query_as(
            "select id, domain from abm_accounts where company_id = $1 and id = $2 and excluded is distinct from 'removed'",
        )
        .bind(company)
        .bind(a)
        .fetch_optional(db)
        .await?;
        if r.is_some() {
            return Ok(r);
        }
    }
    let d = norm_domain_str(domain.unwrap_or(""));
    if d.is_empty() {
        return Ok(None);
    }
    Ok(sqlx::query_as(
        "select id, domain from abm_accounts where company_id = $1 and (domain = $2 or $2 like '%.' || domain)
         and excluded is distinct from 'removed' order by length(domain) desc limit 1",
    )
    .bind(company)
    .bind(d)
    .fetch_optional(db)
    .await?)
}

pub struct Visit<'a> {
    pub domain: Option<&'a str>,
    pub account: Option<&'a str>,
    pub url: &'a str,
    pub path: &'a str,
    pub at: Option<chrono::DateTime<chrono::Utc>>,
    /// "tag" or "provider".
    pub source: &'a str,
    pub session: Option<&'a str>,
    pub name: &'a str,
    pub provider: Option<&'a str>,
}

/// ISO week, "2026-W51".
pub fn iso_week(d: chrono::DateTime<chrono::Utc>) -> String {
    use chrono::Datelike;
    let w = d.date_naive().iso_week();
    format!("{}-W{:02}", w.year(), w.week())
}

/// A page visit, from our tag or the customer's provider. Returns (status, account, kind, several people).
pub async fn record_visit(db: &PgPool, company: &str, v: Visit<'_>) -> Result<Value> {
    let st = settings::get(db, company).await?;
    let at = v.at.unwrap_or_else(chrono::Utc::now);
    let mut path = v.path.to_owned();
    if path.is_empty() {
        path = url::Url::parse(v.url).map_or("/".into(), |u| u.path().to_owned());
    }
    let path = cut(&path, 300);
    let high = is_high_intent(&path, &settings::strings(&st["highIntentPaths"]));
    let acc = account_for(db, company, v.account, v.domain).await?;
    let src = if v.source == "provider" {
        format!("provider:{}", v.provider.unwrap_or("other"))
    } else {
        "tag".into()
    };
    let Some((acc_id, acc_domain)) = acc else {
        let d = norm_domain_str(v.domain.unwrap_or(""));
        if d.is_empty() {
            return Ok(json!({ "status": "ignored" }));
        }
        sqlx::query(
            "insert into abm_unmatched (company_id, domain, name, first_seen, last_seen, visits, high_intent, pages, source) values ($1,$2,$3,$4,$4,1,$5,$6,$7)
             on conflict (company_id, domain) do update set name = case when excluded.name <> '' then excluded.name else abm_unmatched.name end,
               last_seen = greatest(abm_unmatched.last_seen, excluded.last_seen), visits = abm_unmatched.visits + 1, high_intent = abm_unmatched.high_intent + excluded.high_intent,
               pages = (select coalesce(jsonb_agg(distinct v), '[]'::jsonb) from (select jsonb_array_elements(abm_unmatched.pages || excluded.pages) v limit 20) t), source = excluded.source",
        )
        .bind(company)
        .bind(&d)
        .bind(cut(v.name, 200))
        .bind(at)
        .bind(i32::from(high))
        .bind(if path.is_empty() { json!([]) } else { json!([cut(&path, 200)]) })
        .bind(&src)
        .execute(db)
        .await?;
        return Ok(json!({ "status": "unmatched" }));
    };
    let session = v
        .session
        .filter(|s| !s.is_empty())
        .map(short_hash)
        .unwrap_or_default();
    let hour = at.format("%Y-%m-%dT%H").to_string();
    let kind = if high { "visit_high" } else { "visit" };
    let mut detail = json!({ "url": cut(v.url, 500), "path": path });
    if !session.is_empty() {
        detail["session"] = json!(session);
    }
    let id = add_signal(
        db,
        company,
        NewSignal {
            account: Some(&acc_id),
            domain: Some(&acc_domain),
            person: None,
            kind,
            at: Some(at),
            source: &src,
            detail,
            dedupe_key: format!(
                "visit:{acc_id}:{}:{path}:{hour}",
                if session.is_empty() { &src } else { &session }
            ),
        },
        true,
    )
    .await?;
    if id.is_none() {
        return Ok(json!({ "status": "duplicate", "accountId": acc_id }));
    }
    let mut multi = false;
    if !session.is_empty() {
        let since = at - chrono::Duration::milliseconds(7 * DAY_MS);
        let n: i64 = sqlx::query_scalar(
            "select count(distinct detail->>'session')::int8 from abm_signals where company_id = $1 and account_id = $2
             and kind in ('visit','visit_high') and detail->>'session' is not null and at > $3",
        )
        .bind(company)
        .bind(&acc_id)
        .bind(since)
        .fetch_one(db)
        .await?;
        if n >= 2 {
            multi = add_signal(
                db,
                company,
                NewSignal {
                    account: Some(&acc_id),
                    domain: Some(&acc_domain),
                    person: None,
                    kind: "multi_person",
                    at: Some(at),
                    source: &src,
                    detail: json!({ "sessions": n }),
                    dedupe_key: format!("multi:{acc_id}:{}", iso_week(at)),
                },
                true,
            )
            .await?
            .is_some();
        }
    }
    after_signals(db, company, Some(&acc_id)).await?;
    Ok(json!({ "status": "signal", "accountId": acc_id, "kind": kind, "multi": multi }))
}

/// Signals for one account (newest first), for the account page's timeline.
pub async fn timeline(db: &PgPool, company: &str, account: &str, limit: i64) -> Result<Vec<Value>> {
    let sql = format!(
        "select jsonb_build_object('id', id, 'kind', kind, 'weight', weight, 'at', {}, 'source', source, 'detail', detail, 'person_id', person_id)
         from abm_signals where company_id = $1 and account_id = $2 order by at desc limit $3",
        iso("at")
    );
    Ok(sqlx::query_scalar(&sql)
        .bind(company)
        .bind(account)
        .bind(limit)
        .fetch_all(db)
        .await?)
}

/// Companies seen in the last 30 days that aren't in the list.
pub async fn unmatched(db: &PgPool, company: &str, limit: i64) -> Result<Vec<Value>> {
    let sql = format!(
        "select jsonb_build_object('domain', domain, 'name', name, 'first_seen', {}, 'last_seen', {}, 'visits', visits, 'high_intent', high_intent, 'pages', pages, 'source', source)
         from abm_unmatched where company_id = $1 and last_seen > now() - interval '30 days' order by high_intent desc, last_seen desc limit $2",
        iso("first_seen"),
        iso("last_seen")
    );
    Ok(sqlx::query_scalar(&sql)
        .bind(company)
        .bind(limit)
        .fetch_all(db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intent_and_week() {
        let l: Vec<String> = settings::HIGH_INTENT
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(is_high_intent("/Pricing?x=1", &l));
        assert!(is_high_intent("pricing/enterprise", &l));
        assert!(is_high_intent("/demo-request", &l));
        assert!(!is_high_intent("/blog/pricing", &l));
        let d = chrono::DateTime::parse_from_rfc3339("2027-01-01T10:00:00Z")
            .expect("date")
            .to_utc();
        assert_eq!(iso_week(d), "2026-W53");
    }
}
