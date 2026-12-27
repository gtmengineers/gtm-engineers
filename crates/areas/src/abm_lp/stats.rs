//! Numbers for the Pages screens (Node `pipeline/abm-lp/stats.ts`): views per page and per company, one grouped query
//! each with the page model's load; real meetings for Company pages from the CRM side (`results::crm_facts`).

use super::base::js_str;
use super::{Lp, R, iso};
use serde_json::{Map, Value, json};
use sqlx::Row;

type Ts = Option<chrono::DateTime<chrono::Utc>>;

/// Views per page, for the Pages grid: `{ page_id: n }`.
pub async fn views_by_page(lp: &Lp, company: &str) -> R<Value> {
    let rows = sqlx::query("select page_id, count(*) n from abm_lp_views where company_id = $1 and kind = 'view' group by 1")
        .bind(company)
        .fetch_all(&lp.db)
        .await
        .unwrap_or_default();
    Ok(Value::Object(
        rows.iter()
            .map(|r| (r.get::<String, _>("page_id"), json!(r.get::<i64, _>("n"))))
            .collect(),
    ))
}

/// Per company on one page: views, last view, form fills (Node `pageStats`): `{ views, byAccount }`.
pub async fn page_stats(lp: &Lp, company: &str, page_id: &str) -> R<Value> {
    let views = sqlx::query("select account_id, count(*) filter (where kind = 'view') n, max(at) filter (where kind = 'view') last, min(at) filter (where kind = 'view') first, min(at) filter (where kind = 'depth' and booked) clicked from abm_lp_views where company_id = $1 and page_id = $2 and kind in ('view', 'depth') group by 1")
        .bind(company)
        .bind(page_id)
        .fetch_all(&lp.db)
        .await
        .unwrap_or_default();
    let fills = sqlx::query("select account_id, count(*) n from abm_lp_forms where company_id = $1 and page_id = $2 and account_id is not null group by 1")
        .bind(company)
        .bind(page_id)
        .fetch_all(&lp.db)
        .await
        .unwrap_or_default();
    let mut by = Map::new();
    let mut total = 0i64;
    for r in &views {
        let n: i64 = r.get("n");
        total += n;
        if let Some(a) = r.get::<Option<String>, _>("account_id") {
            let t = |k: &str| r.get::<Ts, _>(k).map(iso);
            by.insert(a, json!({ "views": n, "last": t("last"), "fills": 0, "first": t("first"), "clicked": t("clicked") }));
        }
    }
    for r in &fills {
        let a: String = r.get("account_id");
        let e = by
            .entry(a)
            .or_insert_with(|| json!({ "views": 0, "last": null, "fills": 0 }));
        e["fills"] = json!(r.get::<i64, _>("n"));
    }
    Ok(json!({ "views": total, "byAccount": by }))
}

/// Real meetings for Company pages (Node `withMeetings`): one CRM/calendar query over the time since the first company
/// view, matched to accounts by CRM id, website, then name; plus booking-link clicks.
pub async fn with_meetings(lp: &Lp, company: &str, st: Value, accounts: &[Value]) -> R<Value> {
    let now = chrono::Utc::now();
    let engaged: Vec<Value> = st["byAccount"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, s)| super::base::truthy(&s["first"]))
        .map(|(id, s)| {
            let domain = accounts.iter().find(|a| a["id"] == json!(id)).map(|a| a["domain"].clone()).unwrap_or(Value::Null);
            json!({ "id": id, "domain": domain, "firstView": s["first"], "clickedAt": s["clicked"] })
        })
        .collect();
    let from = engaged
        .iter()
        .filter_map(|e| {
            e["firstView"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        })
        .map(|d| d.with_timezone(&chrono::Utc))
        .min()
        .unwrap_or(now);
    let facts = if engaged.is_empty() {
        super::results::no_facts()
    } else {
        super::results::crm_facts(lp, company, from, now).await
    };
    let meet = super::results::meetings_of(
        &engaged,
        &facts,
        &gtm_lp_render::results_more::account_matcher(accounts),
        Some(&gtm_lp_render::results_more::booking_matcher(accounts)),
    );
    let mut st = st;
    for (id, m) in &meet {
        if st["byAccount"][id.as_str()].is_object() {
            st["byAccount"][id.as_str()]["meeting"] = m["label"].clone();
        } else if let Some(o) = st["byAccount"].as_object_mut() {
            o.insert(id.clone(), json!({ "meeting": m["label"] }));
        }
    }
    st["meetings"] = json!({ "crm": facts["crm"], "n": meet.len() });
    let _ = js_str;
    Ok(st)
}
