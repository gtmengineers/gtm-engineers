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
    (
        "fct_daily_number",
        "date_day",
        "Every day, all tools",
        "one number of one tool on one day",
    ),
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
    (
        "fct_tool_record",
        "created_at",
        "From your other tools",
        "one record",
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

/// Composio calls: sent this month, and what the updates use in a month as they're set now (what each tool's updates
/// took since its first load; a guess for one that hasn't had any yet). None when no tool comes through it.
async fn calls(db: &PgPool, co: &str) -> R<Option<Value>> {
    gtm_connections::usage::flush(db).await;
    let (sent, month): (i64, Option<f64>) = sqlx::query_as(
        "select (select coalesce(sum(calls), 0)::int8 from composio_calls where company_id = $1::uuid and day >= date_trunc('month', now() at time zone 'UTC')::date),
                (select sum(coalesce(r.n, case when s.source like 'app:%' then 12 else 5 end) * 43200.0 / coalesce(s.every_minutes, 1440))::float8 from wh.sources s
                   left join lateral (select sum(x.calls)::float8 / nullif(count(*) filter (where x.status = 'done' and not coalesce(x.full_load, false)), 0) as n from wh.sync_runs x
                        where x.company_id = s.company_id and x.source = s.source and x.calls is not null and x.started_at > now() - interval '30 days'
                          and x.started_at > (select min(f.finished_at) from wh.sync_runs f where f.company_id = s.company_id and f.source = s.source and f.status = 'done' and not coalesce(f.full_load, false))) r on true
                  where s.company_id = $1::uuid and s.enabled and s.source not in ('linkedin_ads', 'bing_webmaster', 'clarity'))",
    )
    .bind(co)
    .fetch_one(db)
    .await?;
    Ok(month.or((sent > 0).then_some(0.)).map(|m| json!({ "sent": sent, "month": m.round() as i64, "free": gtm_connections::usage::FREE })))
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
        Option<i32>,
        bool,
    );
    let tools: Vec<Tool> = sqlx::query_as(
        "select s.source, d.source_name, s.status, s.enabled, s.last_sync_at, s.last_error,
                (select count(*) from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source)
                + (select count(*) from wh.raw r where r.company_id = s.company_id and r.source = s.source), s.every_minutes,
                s.source like 'app:%' and s.cursor->'lists' = '[]'::jsonb
           from wh.sources s join lateral (select case s.source when 'search_console' then 'Google Search Console' when 'bing_webmaster' then 'Bing Webmaster Tools'
                when 'google_analytics' then 'Google Analytics' when 'google_ads' then 'Google Ads' when 'linkedin_ads' then 'LinkedIn Ads' when 'meta_ads' then 'Meta Ads'
                when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM' when 'salesforce' then 'Salesforce' when 'clarity' then 'Microsoft Clarity'
                else coalesce((select a.name from added_tools a where a.company_id = s.company_id and a.transport = 'app' and 'app:' || (a.args->>0) = s.source limit 1),
                              initcap(replace(regexp_replace(s.source, '^app:', ''), '_', ' '))) end as source_name) d on true
          where s.company_id = $1::uuid order by s.enabled desc, 2",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    // Nothing of these is copied by itself (it has no list of the company's own, or each lookup can cost): said plainly.
    let asked: Vec<String> = tools
        .iter()
        .filter(|t| t.8 && t.3 && t.6 == 0 && t.2 == "ok")
        .map(|t| t.1.clone())
        .collect();
    let coming = crate::wh::fresh::still_coming(db, co).await;
    let paused: Vec<String> = sqlx::query_scalar(
        "select source from wh.sources where company_id = $1::uuid and enabled and cursor->'paused' = 'true'::jsonb",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    let mut rows: Vec<Value> = tools
        .into_iter()
        .filter(|t| !asked.contains(&t.1))
        // Turned off and nothing kept: it was never really here.
        .filter(|t| t.3 || t.6 > 0)
        .map(|(id, name, status, on, at, error, n, every, _)| {
            let state = match status.as_str() {
                _ if !on || status == "paused" => "off",
                "failing" => "failing",
                "ok" => "ok",
                _ => "loading",
            };
            json!({ "id": id, "name": name, "state": state, "updatedAt": at, "records": n, "canUpdate": on && state != "loading",
                    "every": if on { Some(every.map_or(1440, i64::from)) } else { None },
                    "coming": coming.iter().filter(|l| l["source"] == id.as_str()).map(|l| json!({ "what": l["what"], "have": l["have"], "total": l["total"], "state": l["state"], "calls": l["calls"] })).collect::<Vec<_>>(),
                    "paused": paused.contains(&id),
                    "error": if state == "failing" { error.map(|e| crate::wh::sync::plain(&e)) } else { None } })
        })
        .collect();
    type Calendar = (String, DateTime<Utc>, Option<String>, i64, Option<i32>);
    let calendars: Vec<Calendar> = sqlx::query_as(
        "select r.source, r.last_at, r.last_error, (select count(*) from calendar_bookings b where b.company_id = r.company_id and b.source = r.source), r.every_minutes
           from calendar_reads r join connections c on c.company_id = r.company_id and c.tool_key = r.source and c.status = 'active'
          where r.company_id = $1::uuid order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    for (id, at, error, n, every) in calendars {
        rows.push(json!({ "id": id, "name": if id == "calendly" { "Calendly" } else { "Cal.com" }, "state": if error.is_some() { "failing" } else { "ok" },
                          "updatedAt": at, "records": n, "canUpdate": true, "every": every.map_or(1440, i64::from), "error": error }));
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
        "select name from added_tools where company_id = $1::uuid and status = 'ok' and transport <> 'app' and preset is distinct from 'clarity' order by name",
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
        json!({ "tools": rows.len(), "failing": failing, "live": live, "asked": asked, "inside": inside, "calls": calls(db, co).await? }),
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
