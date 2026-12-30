//! The Data page: every tool the company's numbers come from (when each was last updated, how much is kept, what went
//! wrong), and what is inside, table by table, down to the rows. The rows are read as the agents read them: the same
//! tables, behind the same company wall.

use super::{R, ViewQuery, hash_of, now_iso, page, same};
use crate::wh::ask;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;

/// (table, the time column, the name people see, one row in words).
pub const INSIDE: &[(&str, &str, &str, &str)] = &[
    ("fct_ad_daily", "date_day", "Ads", "one campaign on one day"),
    (
        "fct_ad_search_daily",
        "date_day",
        "Google Ads searches",
        "one search on one day",
    ),
    (
        "fct_search_page_daily",
        "date_day",
        "Google and Bing: pages",
        "one page on one day",
    ),
    (
        "fct_search_query_daily",
        "date_day",
        "Google and Bing: searches",
        "one search on one day",
    ),
    (
        "fct_web_daily",
        "date_day",
        "Website visits",
        "one channel on one day",
    ),
    (
        "fct_web_page_daily",
        "date_day",
        "Website visits by page",
        "one page on one day",
    ),
    (
        "fct_session",
        "session_start",
        "Visitor recordings",
        "one visit, with its recording",
    ),
    (
        "fct_session_page_daily",
        "date_day",
        "Where visitors get stuck",
        "one page on one day",
    ),
    ("deals", "created_at", "Deals", "one deal"),
    ("fct_booking", "created_at", "Booked calls", "one call"),
    ("fct_post", "created_timestamp", "Posts", "one post"),
    (
        "fct_email_campaign",
        "send_timestamp",
        "Newsletters",
        "one issue",
    ),
    (
        "fct_outbound_activity",
        "occurred_at",
        "Cold email",
        "one email sent, opened or answered",
    ),
    (
        "fct_buying_signal",
        "occurred_at",
        "Buying signals",
        "one thing a company did",
    ),
    (
        "fct_company_score",
        "last_signal_at",
        "Target companies",
        "one company, with its score",
    ),
    (
        "fct_keyword_rank",
        "date_week",
        "Search rankings",
        "one keyword in one week",
    ),
    (
        "fct_ai_answer",
        "date_week",
        "AI answers",
        "one question asked to one AI",
    ),
    (
        "fct_ai_citation",
        "date_week",
        "Sites AI cites",
        "one page an AI answer links to",
    ),
    ("dim_account", "", "Companies", "one company"),
    ("dim_person", "", "People", "one person"),
    (
        "fct_change",
        "changed_on",
        "Changes and what came of them",
        "one change",
    ),
];
const ROWS: i64 = 50;
/// Never shown: our own keys.
const HIDDEN: &[&str] = &["id", "company_id", "source_relation", "_loaded_at"];

fn answer(q: &ViewQuery, summary: Value, rows: Vec<Value>) -> Value {
    let v = i64::from(hash_of(&json!([summary, rows])));
    if q.since == Some(v) {
        return same(v);
    }
    page(v, summary, rows, &now_iso())
}

/// GET frame.data: the tools, and what is inside.
pub async fn view(db: &PgPool, co: &str, q: &ViewQuery) -> R<Value> {
    type Tool = (
        String,
        String,
        String,
        bool,
        Option<DateTime<Utc>>,
        Option<String>,
        i64,
    );
    let tools: Vec<Tool> = sqlx::query_as(
        "select s.source, d.source_name, s.status, s.enabled, s.last_sync_at, s.last_error,
                (select count(*) from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source)
                + (select count(*) from wh.raw r where r.company_id = s.company_id and r.source = s.source)
           from wh.sources s join lateral (select case s.source when 'search_console' then 'Google Search Console' when 'bing_webmaster' then 'Bing Webmaster Tools'
                when 'google_analytics' then 'Google Analytics' when 'google_ads' then 'Google Ads' when 'linkedin_ads' then 'LinkedIn Ads' when 'meta_ads' then 'Meta Ads'
                when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM' when 'salesforce' then 'Salesforce' when 'clarity' then 'Microsoft Clarity'
                else initcap(replace(s.source, '_', ' ')) end as source_name) d on true
          where s.company_id = $1::uuid order by s.enabled desc, 2",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let mut rows: Vec<Value> = tools
        .into_iter()
        // Turned off and nothing kept: it was never really here.
        .filter(|t| t.3 || t.6 > 0)
        .map(|(id, name, status, on, at, error, n)| {
            let state = match status.as_str() {
                _ if !on || status == "paused" => "off",
                "failing" => "failing",
                "ok" => "ok",
                _ => "loading",
            };
            json!({ "id": id, "name": name, "state": state, "updatedAt": at, "records": n, "canUpdate": on && state != "loading",
                    "error": if state == "failing" { error.map(|e| crate::wh::sync::plain(&e)) } else { None } })
        })
        .collect();
    let calendars: Vec<(String, DateTime<Utc>, Option<String>, i64)> = sqlx::query_as(
        "select r.source, r.last_at, r.last_error, (select count(*) from calendar_bookings b where b.company_id = r.company_id and b.source = r.source)
           from calendar_reads r join connections c on c.company_id = r.company_id and c.tool_key = r.source and c.status = 'active'
          where r.company_id = $1::uuid order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    for (id, at, error, n) in calendars {
        rows.push(json!({ "id": id, "name": if id == "calendly" { "Calendly" } else { "Cal.com" }, "state": if error.is_some() { "failing" } else { "ok" },
                          "updatedAt": at, "records": n, "canUpdate": true, "error": error }));
    }
    type Read = (String, Option<DateTime<Utc>>, Option<String>, i64);
    let posts: Vec<Read> = sqlx::query_as(
        "select a.platform, max(a.last_at), max(a.last_error), (select count(*) from own_posts p where p.company_id = $1::uuid and p.platform = a.platform)
           from post_accounts a where a.company_id = $1::uuid and a.enabled group by 1 order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    for (platform, at, error, n) in posts {
        let name = match platform.as_str() {
            "linkedin" => "LinkedIn posts",
            "x" => "X posts",
            "threads" => "Threads posts",
            "instagram" => "Instagram posts",
            "substack" => "Substack posts",
            _ => "Newsletter issues",
        };
        rows.push(json!({ "id": format!("posts:{platform}"), "name": name, "state": if error.is_some() { "failing" } else if at.is_none() { "loading" } else { "ok" },
                          "updatedAt": at, "records": n, "canUpdate": false, "daily": true, "error": error }));
    }
    // Tools an agent asks directly: said plainly, since nothing of theirs is kept here.
    let live: Vec<String> = sqlx::query_scalar(
        "select name from added_tools where company_id = $1::uuid and status = 'ok' and preset is distinct from 'clarity' order by name",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let inside = ask::inside(db, co, INSIDE)
        .await
        .map_err(super::Error::Other)?;
    let failing = rows.iter().filter(|r| r["state"] == "failing").count();
    Ok(answer(
        q,
        json!({ "tools": rows.len(), "failing": failing, "live": live, "inside": inside }),
        rows,
    ))
}

/// GET frame.dataRows (table, offset): the newest rows of one table.
pub async fn rows_view(db: &PgPool, co: &str, q: &ViewQuery) -> R<Value> {
    let table = q.param("table").unwrap_or("");
    let Some((t, day, name, what)) = INSIDE.iter().find(|x| x.0 == table) else {
        return Ok(answer(
            q,
            json!({ "table": table, "name": "", "what": "", "columns": [], "more": false, "offset": 0 }),
            vec![],
        ));
    };
    let offset = q
        .param("offset")
        .and_then(|n| n.parse::<i64>().ok())
        .unwrap_or(0)
        .clamp(0, 1_000_000);
    let order = if day.is_empty() {
        "1".to_owned()
    } else {
        format!("{day} desc nulls last")
    };
    let got = ask::query(
        db,
        co,
        &format!(
            "select * from {} order by {order} limit {} offset {offset}",
            ask::full(t),
            ROWS + 1
        ),
    )
    .await
    .map_err(super::Error::Other)?;
    let mut rows = got["rows"].as_array().cloned().unwrap_or_default();
    let more = rows.len() as i64 > ROWS;
    rows.truncate(ROWS as usize);
    // A column with nothing in it on this page, or that only a database needs, is left out.
    let columns: Vec<&str> = got["columns"]
        .as_array()
        .map(|c| c.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let columns: Vec<&str> = columns
        .into_iter()
        .filter(|c| !HIDDEN.contains(c) && !c.ends_with("_id") && !c.ends_with("_key"))
        .filter(|c| rows.iter().any(|r| !r[*c].is_null() && r[*c] != ""))
        .collect();
    let rows = rows
        .iter()
        .map(|r| {
            Value::Object(
                columns
                    .iter()
                    .map(|c| ((*c).to_owned(), r[*c].clone()))
                    .collect(),
            )
        })
        .collect();
    Ok(answer(
        q,
        json!({ "table": t, "name": name, "what": what, "columns": columns, "more": more, "offset": offset }),
        rows,
    ))
}
