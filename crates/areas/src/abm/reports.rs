//! Monday "what moved", the Friday report and the overview (Node `pipeline/abm/reports.ts`), computed only from what
//! we measure. Numbers that need the CRM (meetings, pipeline, win rate) aren't shown until it's connected.
use super::{DAY_MS, Result, iso, score};
use serde_json::{Map, Value, json};
use sqlx::PgPool;

fn since(days: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now() - chrono::Duration::milliseconds(days * DAY_MS)
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// Monday: accounts whose stage went up this week or whose score rose 15+, best first, with what drove it.
pub async fn what_moved(db: &PgPool, company: &str) -> Result<Value> {
    let ups: Vec<String> = sqlx::query_scalar(
        "select distinct account_id from abm_stage_history where company_id = $1 and at > $2",
    )
    .bind(company)
    .bind(since(7))
    .fetch_all(db)
    .await?;
    let acc: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'name', name, 'domain', domain, 'tier', tier, 'stage', stage, 'score', score, 'score_7d', score_7d, 'owner_email', owner_email)
         from abm_accounts where company_id = $1 and excluded is distinct from 'removed'",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let prior: Vec<(String, String)> = sqlx::query_as(
        "select distinct on (account_id) account_id, stage from abm_stage_history where company_id = $1 and at <= $2 order by account_id, at desc",
    )
    .bind(company)
    .bind(since(7))
    .fetch_all(db)
    .await?;
    let before = |id: &str| {
        prior
            .iter()
            .find(|p| p.0 == id)
            .map_or("unknown", |p| p.1.as_str())
            .to_owned()
    };
    let mut moved: Vec<&Value> = acc
        .iter()
        .filter(|a| {
            let id = s(&a["id"]);
            (ups.iter().any(|u| u == id)
                && score::stage_rank(s(&a["stage"])) > score::stage_rank(&before(id)))
                || i(&a["score"]) - i(&a["score_7d"]) >= 15
        })
        .collect();
    let ids: Vec<String> = moved.iter().map(|m| s(&m["id"]).to_owned()).collect();
    let tops: Vec<(String, String, Value)> = if ids.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            "select distinct on (account_id) account_id, kind, detail from abm_signals where company_id = $1 and account_id = any($2) and at > $3
             order by account_id, weight desc, at desc",
        )
        .bind(company)
        .bind(&ids)
        .bind(since(7))
        .fetch_all(db)
        .await?
    };
    let waiting: i64 = sqlx::query_scalar(
        "select count(*)::int8 from abm_actions where company_id = $1 and status in ('review','open')",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let delta = |a: &Value| i(&a["score"]) - i(&a["score_7d"]);
    moved.sort_by(|x, y| {
        i(&x["tier"])
            .cmp(&i(&y["tier"]))
            .then(delta(y).cmp(&delta(x)))
    });
    let list: Vec<Value> = moved
        .into_iter()
        .take(20)
        .map(|a| {
            let id = s(&a["id"]);
            let why = tops.iter().find(|t| t.0 == id).map_or(String::new(), |(_, kind, d)| {
                let label = score::kind_label(kind).map_or(kind.clone(), str::to_owned);
                let path = d["path"].as_str().filter(|p| !p.is_empty());
                let title = d["title"].as_str().filter(|p| !p.is_empty());
                match (path, title) {
                    (Some(p), _) => format!("{label} {p}"),
                    (None, Some(t)) => format!("{label}: {t}"),
                    _ => label,
                }
            });
            json!({ "id": id, "name": a["name"], "tier": a["tier"], "stage": a["stage"], "from": before(id), "score": a["score"],
                "delta": delta(a), "owner": a["owner_email"], "why": why })
        })
        .collect();
    Ok(json!({ "moved": list, "waiting": waiting }))
}

const WEEK_SQL: &str = "select jsonb_build_object(
    'active', (select count(distinct account_id) from abm_signals where company_id = $1 and account_id is not null and at > $2 and at <= $3),
    'high', (select count(*) from abm_signals where company_id = $1 and kind = 'visit_high' and account_id is not null and at > $2 and at <= $3),
    'list_visits', (select count(*) from abm_signals where company_id = $1 and kind in ('visit','visit_high') and account_id is not null and at > $2 and at <= $3),
    'other_visits', (select coalesce(sum(visits),0)::int from abm_unmatched where company_id = $1 and last_seen > $2 and last_seen <= $3),
    'multi', (select count(*) from abm_signals where company_id = $1 and kind = 'multi_person' and at > $2 and at <= $3),
    'sent', (select count(*) from abm_actions where company_id = $1 and kind = 'email' and sent_at > $2 and sent_at <= $3),
    'replies', (select count(*) from abm_actions where company_id = $1 and kind = 'email' and replied_at > $2 and replied_at <= $3),
    'reached', (select count(*) from abm_stage_history where company_id = $1 and stage in ('engaged','opportunity') and at > $2 and at <= $3))";

/// Friday: the week's numbers we can measure, against last week.
pub async fn friday(db: &PgPool, company: &str, crm: bool) -> Result<Value> {
    let week = |from: i64, to: i64| {
        sqlx::query_scalar::<_, Value>(WEEK_SQL)
            .bind(company)
            .bind(since(from))
            .bind(since(to))
            .fetch_one(db)
    };
    let (cur, prev) = tokio::try_join!(week(7, 0), week(14, 7))?;
    let stages: Vec<(String, i64)> = sqlx::query_as(
        "select stage, count(*)::int8 from abm_accounts where company_id = $1 and excluded is distinct from 'removed' group by stage",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let cov: Option<f64> = sqlx::query_scalar(
        "select avg(n)::float8 from (select a.id, (select count(distinct p.role) from abm_people p where p.account_id = a.id and p.role is not null) as n
         from abm_accounts a where a.company_id = $1 and a.excluded is distinct from 'removed') t",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let row = |key: &str, label: &str, hint: &str| json!({ "key": key, "label": label, "hint": hint, "value": i(&cur[key]), "last": i(&prev[key]) });
    let mut st = Map::new();
    for stg in score::STAGES {
        st.insert(
            stg.into(),
            json!(stages.iter().find(|x| x.0 == stg).map_or(0, |x| x.1)),
        );
    }
    Ok(json!({
        "numbers": [
            row("active", "Accounts with signals", "Target accounts with any signal this week"),
            row("high", "High-intent visits", "Pricing, demo, contact, case studies, compare, security"),
            row("multi", "Several people", "Accounts with 2+ people visiting this week"),
            row("reached", "Moved to Engaged or Opportunity", "Stage changes this week"),
            row("sent", "Emails sent", "From the account owners' own mailboxes"),
            row("replies", "Replies", "Marked or read from the thread"),
            { "key": "split", "label": "Visits: your list vs everyone else", "hint": "Identified company visits", "value": i(&cur["list_visits"]), "last": i(&cur["other_visits"]), "pair": true },
        ],
        "stages": st,
        "coverage": cov.map(|c| crate::toolkit::js::jnum(((c * 10.) + 0.5).floor() / 10.)),
        "needsCrm": if crm { json!([]) } else { json!(["Meetings", "Pipeline", "Win rate"]) },
    }))
}

/// Overview: setup state and the headline counts.
pub async fn overview(db: &PgPool, company: &str) -> Result<Value> {
    let acc: (i64, i64) = sqlx::query_as(
        "select count(*)::int8, (count(*) filter (where tier = 1))::int8 from abm_accounts where company_id = $1 and excluded is distinct from 'removed'",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let prov: Option<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('provider', provider, 'status', status, 'last_sync_at', {}) from abm_providers where company_id = $1 and status <> 'off' limit 1",
        iso("last_sync_at")
    ))
    .bind(company)
    .fetch_optional(db)
    .await?;
    let mail: i64 = sqlx::query_scalar(
        "select count(*)::int8 from abm_mailboxes where company_id = $1 and status = 'active'",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let tag: Option<String> = sqlx::query_scalar(&format!(
        "select {} from (select max(at) as at from abm_signals where company_id = $1 and source = 'tag') t",
        iso("t.at")
    ))
    .bind(company)
    .fetch_one(db)
    .await?;
    let waiting: Vec<(String, i64)> = sqlx::query_as(
        "select kind, count(*)::int8 from abm_actions where company_id = $1 and status in ('review','open','waiting_ai') group by kind",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let w: Map<String, Value> = waiting.into_iter().map(|(k, n)| (k, json!(n))).collect();
    Ok(
        json!({ "accounts": acc.0, "tier1": acc.1, "provider": prov, "mailboxes": mail, "tagSeenAt": tag, "waiting": w }),
    )
}
