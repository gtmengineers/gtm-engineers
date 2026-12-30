//! The AI's only window on the company's data (Node `pipeline/wh/agent-query.ts`): reads run as `wh_reader` behind the
//! company wall (row-level security), in a read-only transaction with a time limit and at most 500 rows. The SQL is
//! checked first; the database wall is the real guard.

use regex::Regex;
use serde_json::{Value, json};
use sqlx::{Executor, PgPool, Postgres, Transaction};
use std::sync::LazyLock;

const MAX_ROWS: usize = 500;
const TABLES: &[&str] = &[
    "sources",
    "deals",
    "content",
    "metrics_daily",
    "events",
    "attribution",
    "learnings",
    "identity",
    "tool_runs",
];

/// The final tables (`wh_mart`): one row per thing, already without duplicates. The columns are read from the database
/// itself ([`tables`]), so what the AI is told is always what is there. (name, the day column, what one row is.)
pub const MART: &[(&str, Option<&str>, &str)] = &[
    (
        "fct_daily_number",
        Some("date_day"),
        "one number of one tool on one day, for every tool: start here when a question spans several tools or asks how things are going overall, then open the other tables for the why. number_name: ad_spend (by currency_code), ad_clicks, ad_leads, ad_conversions, search_clicks, search_impressions, website_visits, website_key_events, recorded_visits, dead_clicks, rage_clicks, calls_booked, deals_created, deals_won, amount_won, cold_emails_sent, cold_email_replies, buying_signals, posts_published, newsletters_sent. Add days up; a day that isn't here had none or wasn't read yet",
    ),
    (
        "fct_ad_daily",
        Some("date_day"),
        "one ad campaign on one day (Google, LinkedIn, Meta): add days up; cost per lead = sum(spend) / nullif(sum(leads), 0). currency_code says USD when the account gave no currency",
    ),
    (
        "fct_ad_search_daily",
        Some("date_day"),
        "what people typed into Google before they clicked one of the company's ads, per campaign and day, with its cost and conversions. Never add it to fct_ad_daily",
    ),
    (
        "dim_campaign",
        None,
        "one ad campaign: its name and whether it runs",
    ),
    (
        "fct_search_daily",
        Some("date_day"),
        "the whole site in search on one day, per search engine: use this for totals",
    ),
    (
        "fct_search_page_daily",
        Some("date_day"),
        "one page in search on one day. Never add it to the site's totals",
    ),
    (
        "fct_search_query_daily",
        Some("date_day"),
        "one search on one page on one day; searches engines hide are missing, so it adds up to less than the total. Average position = sum(position_sum) / nullif(sum(impressions), 0)",
    ),
    (
        "fct_web_daily",
        Some("date_day"),
        "website visits on one day, per channel (Google Analytics): add the channels up for the total. People can't be added across days",
    ),
    (
        "fct_web_page_daily",
        Some("date_day"),
        "website visits that landed on one page on one day. Never add it to the channel numbers",
    ),
    (
        "fct_session",
        Some("session_start"),
        "one visit to the website (Microsoft Clarity): how long, how many pages, dead clicks (clicked, nothing happened), rage clicks (clicked again and again), quickback clicks (went to a page and straight back), and recording_url to watch it. At most 250 of the newest per day or few days are kept: use them to find where people get stuck, never as the number of visits",
    ),
    (
        "fct_session_page",
        Some("session_start"),
        "one page seen in one visit (Microsoft Clarity), in order, with what went wrong on it; stuck_on says what was clicked. To say why a page loses people: look at several of its visits and what they have in common",
    ),
    (
        "fct_session_page_daily",
        Some("date_day"),
        "one page on one finished day, counted by Microsoft Clarity: sessions, dead clicks, rage clicks. The whole site is the row with is_whole_site = true: never add it to the pages. A day that isn't here wasn't counted, which isn't 0",
    ),
    (
        "fct_post",
        Some("created_timestamp"),
        "one post the company published (LinkedIn, X, Threads, Instagram, Substack) with its latest numbers; impressions = views; empty = that number isn't known, not 0",
    ),
    (
        "fct_email_campaign",
        Some("send_timestamp"),
        "one newsletter issue sent (Mailchimp, Kit, Substack): sends, opens, clicks, unsubscribes. A Substack issue is also in fct_post: never add the two",
    ),
    (
        "fct_booking",
        Some("created_at"),
        "one call booked in the calendar. created_at = the day it was booked, start_time = when the call is. Leave out is_canceled; a rescheduled call comes back as a new one. is_no_show empty = the calendar doesn't say. To see which became deals: account_id = wh.deals.account_id, or invitee_domain = dim_account.domain",
    ),
    (
        "fct_outbound_activity",
        Some("occurred_at"),
        "one cold email event; activity_type: sent, reply, auto_reply, bounce, opt_out, interest. Count people: count(distinct lead_email)",
    ),
    (
        "fct_outbound_reply",
        Some("received_at"),
        "one reply to a cold email, what it means (intent) and whether it was answered",
    ),
    (
        "fct_buying_signal",
        Some("occurred_at"),
        "one sign that a company may buy (visited pricing, engaged with an ad, is hiring, raised money, replied): signal_type, and signal_score = how much it counts",
    ),
    (
        "fct_company_score",
        None,
        "one company on the target list now: buying_stage (unknown, aware, engaged, opportunity), intent_score and what it was 7 days ago. excluded_reason filled = left out of outreach",
    ),
    (
        "fct_event",
        Some("occurred_at"),
        "things that happened with people and companies (meetings, calls, visits, forms), from the CRM and the website",
    ),
    (
        "fct_keyword_rank",
        Some("date_week"),
        "one tracked keyword's place in Google that week, and its best place so far; empty position = not in the places read",
    ),
    (
        "fct_ai_answer",
        Some("date_week"),
        "one AI answer to a tracked question that week: is_mentioned = it names the company, mention_position = its place among the brands named, is_cited = it links to the company's site",
    ),
    (
        "fct_ai_citation",
        Some("date_week"),
        "one page an AI answer cites (run_id = fct_ai_answer.run_id). To see which sites to be on: count by hostname where not is_own_site",
    ),
    (
        "dim_account",
        None,
        "one company we know: target, opportunity or customer",
    ),
    (
        "dim_person",
        None,
        "one person we know, with title and company",
    ),
    ("competitors", None, "one tracked competitor"),
    (
        "dim_playbook",
        None,
        "one playbook, its goal, target, and where the goal is counted",
    ),
    (
        "fct_playbook_number",
        Some("day"),
        "a playbook's goal number as the person gave it: the running total up to that day. Take the newest, never add",
    ),
    (
        "fct_change",
        Some("changed_on"),
        "one change an agent made, the number it should move, that number before and after, and what came of it",
    ),
    (
        "fct_app_cost",
        Some("occurred_at"),
        "what this app spent for the company (data, AI, pictures), in US dollars. Not ad spend",
    ),
    (
        "dim_source",
        None,
        "one connected tool: is_connected, and data_through = the last day it has numbers for",
    ),
    (
        "fct_tool_record",
        None,
        "one record of any other tool, by tool_name and record_type; all it holds is in fields (jsonb). is_partial: the tool has more, so a count is no total",
    ),
];

/// How to ask well: said with the tables.
pub const RULES: &str = "One read-only SELECT (or WITH … SELECT), Postgres, at most 500 rows: let the query add up and sort, don't fetch rows to count them. \
Never add amounts in different currencies: group by the currency. Never add counts from two tools that saw the same thing (a call booked in the calendar can also be a meeting in the CRM): say which one you counted. \
Days are UTC unless you write (column at time zone '<timezone>')::date. Numbers stop at the source's data_through: compare whole periods of the same length and say the dates you used. \
The same page has the same url_path in search, website visits and Clarity: join on it, each table added up per page first. \
A table with 0 rows means we don't have that data, not that nothing happened: say what to connect.";

pub const GUIDE: &str = concat!(
    "Tables (schema wh; every row is this company's): ",
    "wh.metrics_daily(day, source, metric, dims jsonb, value) — one number per day per thing, e.g. source 'linkedin_ads' metric 'spend' dims {campaign_id}, source 'search_console' metric 'clicks' dims {page, query}. ",
    "wh.events(at, kind, source, external_id, account_id, person_id, deal_id, props jsonb) — things that happened (email_sent, reply, meeting, visit, deal_won…). ",
    "wh.deals(source, external_id, name, stage, amount, currency, created_at, closed_at, won, heard_about). ",
    "wh.content(kind, url, title, published_at, agent). wh.attribution(deal_id, channel, campaign, model, weight). ",
    "wh.sources(source, status, last_sync_at, last_error) — what's connected. ",
    "wh.tool_runs(tool, name, agent, kind, input jsonb, rows jsonb, row_count, sample, table_id, created_at) — every More-tools run: what was asked and what came back (rows in the kind's columns, e.g. kind 'engager' rows have full_name, title, company, linkedin, how, said); sample = made-up results. ",
    "Call warehouse_overview first to see which sources and metrics exist and for which days."
);

fn re(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}
static START: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(select|with)\b"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"--|/\*"));
static WRITES: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(insert|update|delete|merge|drop|alter|create|grant|revoke|truncate|copy|vacuum|analyze|call|do|set|reset|lock|listen|notify|refresh|security|execute|prepare)\b",
    )
});
static FUNCS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(set_config|current_setting|pg_\w+|dblink\w*|lo_\w+|txid\w*|\w*_to_xml\w*|xpath|ts_stat|ts_rewrite)\b",
    )
});
static SCHEMAS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)\b(pipeline|public|information_schema|pg_catalog|extensions|auth|storage|wh_stg)\s*\.")
});
static NAMED: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)\b(wh|wh_mart)"?\s*\.\s*"?([a-z_0-9]+)"?"#));
static TRAILING: LazyLock<Regex> = LazyLock::new(|| re(r";\s*$"));

/// The query without the words inside its quotes ("Demo call" is a value, not a command), or `None` when it is written in
/// a way that could hide a name from the checks: escape strings, dollar quotes, unicode names, an unclosed quote.
fn bare(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::with_capacity(s.len()), 0);
    while i < c.len() {
        let q = c[i];
        match q {
            '$' => return None,
            '\'' | '"' => {
                let word: String = out
                    .chars()
                    .rev()
                    .take_while(|x| x.is_alphanumeric() || matches!(x, '_' | '&'))
                    .collect::<String>()
                    .to_lowercase();
                if matches!(word.as_str(), "e" | "b" | "x" | "n" | "&u") {
                    return None;
                }
                let from = i;
                i += 1;
                loop {
                    if i >= c.len() {
                        return None;
                    }
                    if c[i] == q {
                        if c.get(i + 1) != Some(&q) {
                            break;
                        }
                        i += 1;
                    }
                    i += 1;
                }
                if q == '"' {
                    out.extend(&c[from..=i]);
                } else {
                    out.push_str("''");
                }
            }
            x => out.push(x),
        }
        i += 1;
    }
    Some(out)
}

/// Why a query can't run, or `None`.
pub fn refuse(sql: &str) -> Option<String> {
    let s = TRAILING.replace(sql.trim(), "");
    let s = s.as_ref();
    if s.is_empty() {
        return Some("Write a SELECT query".into());
    }
    // Node counts UTF-16 units; for the SQL people write that is the character count.
    if s.chars().count() > 4000 {
        return Some("Keep the query under 4,000 characters".into());
    }
    if !START.is_match(s) {
        return Some("Only SELECT (or WITH … SELECT) queries".into());
    }
    let Some(b) = bare(s) else {
        return Some("Write it plainly: normal quotes only, no E'…', $…$ or U&\"…\"".into());
    };
    if b.contains(';') {
        return Some("One query at a time".into());
    }
    if COMMENT.is_match(&b) {
        return Some("No comments in the query".into());
    }
    if WRITES.is_match(&b) {
        return Some("Only reading is allowed".into());
    }
    // Looked for inside the quotes too: a function can be handed a query as text.
    if FUNCS.is_match(s) {
        return Some("That function isn't allowed".into());
    }
    if SCHEMAS.is_match(&b) {
        return Some("Only the wh and wh_mart tables can be read".into());
    }
    for c in NAMED.captures_iter(&b) {
        let (schema, t) = (c[1].to_lowercase(), c[2].to_lowercase());
        let known = if schema == "wh" {
            TABLES.contains(&t.as_str())
        } else {
            MART.iter().any(|m| m.0 == t)
        };
        if !known {
            let all: Vec<String> = if schema == "wh" {
                TABLES.iter().map(|t| format!("wh.{t}")).collect()
            } else {
                MART.iter().map(|m| format!("wh_mart.{}", m.0)).collect()
            };
            return Some(format!(
                "{schema}.{t} can't be read; use {}",
                all.join(", ")
            ));
        }
    }
    None
}

/// A read-only transaction as `wh_reader`, seeing only this company's rows.
async fn walled(
    db: &PgPool,
    co: &str,
    timeout_ms: u32,
) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = db.begin().await?;
    tx.execute("set local role wh_reader").await?;
    sqlx::query("select set_config('app.company_id', $1, true)")
        .bind(co)
        .execute(&mut *tx)
        .await?;
    tx.execute("set local transaction read only").await?;
    tx.execute(format!("set local statement_timeout = {timeout_ms}").as_str())
        .await?;
    Ok(tx)
}

/// Postgres's own words for a bad query are fine for the AI to read; anything else stays in the log.
fn shown(e: &sqlx::Error) -> String {
    match e {
        sqlx::Error::Database(d) => d.message().to_owned(),
        other => {
            eprintln!("warehouse: {other}");
            "Something went wrong · try again".into()
        }
    }
}

async fn rows(tx: &mut Transaction<'_, Postgres>, sql: &str) -> Result<Vec<Value>, sqlx::Error> {
    let texts: Vec<String> =
        sqlx::query_scalar(&format!("select row_to_json(q)::text from ({sql}) as q"))
            .fetch_all(&mut **tx)
            .await?;
    Ok(texts
        .iter()
        .filter_map(|t| serde_json::from_str(t).ok())
        .collect())
}

pub async fn query(db: &PgPool, co: &str, sql: &str) -> Result<Value, String> {
    if let Some(why) = refuse(sql) {
        return Err(why);
    }
    let s = TRAILING.replace(sql.trim(), "").into_owned();
    let mut tx = walled(db, co, 5000).await.map_err(|e| shown(&e))?;
    let wrapped = format!("select * from ({s}) as q limit {}", MAX_ROWS + 1);
    let described = (&mut *tx).describe(&wrapped).await.map_err(|e| shown(&e))?;
    let columns: Vec<String> = described
        .columns()
        .iter()
        .map(|c| sqlx::Column::name(c).to_owned())
        .collect();
    let mut got = rows(&mut tx, &wrapped).await.map_err(|e| shown(&e))?;
    let truncated = got.len() > MAX_ROWS;
    got.truncate(MAX_ROWS);
    let _ = tx.rollback().await;
    Ok(json!({ "columns": columns, "rows": got, "truncated": truncated }))
}

/// Every table the AI may ask, for a chat: what one row is, its columns, how many rows there are and for which days; the
/// connected tools and how fresh each is; and how to ask well.
pub async fn tables(db: &PgPool, co: &str) -> Result<Value, String> {
    let mut list: Vec<(String, Option<&str>, &str)> = MART
        .iter()
        .map(|(n, day, about)| (format!("wh_mart.{n}"), *day, *about))
        .collect();
    list.push(("wh.deals".into(), Some("created_at"), "one CRM deal: open while closed_at is empty, won = true when won. Empty currency = the CRM gave none: keep those apart"));
    let names: Vec<String> = list.iter().map(|t| t.0.clone()).collect();
    let cols: std::collections::HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
        "select t.name, string_agg(a.attname || case when format_type(a.atttypid, null) in ('text', 'character varying', 'character', 'uuid') then '' else ' ' || split_part(format_type(a.atttypid, null), ' ', 1) end, ', ' order by a.attnum)
           from unnest($1::text[]) as t(name) join pg_attribute a on a.attrelid = to_regclass(t.name) and a.attnum > 0 and not a.attisdropped
          where a.attname not in ('company_id', '_loaded_at', 'source_relation')
          group by 1",
    )
    .bind(&names)
    .fetch_all(db)
    .await
    .map_err(|e| shown(&e))?
    .into_iter()
    .collect();
    let mut tx = walled(db, co, 8000).await.map_err(|e| shown(&e))?;
    let counts = list
        .iter()
        .map(|(n, day, _)| {
            let d = day.map_or("null::text, null::text".into(), |d| {
                format!("min({d})::date::text, max({d})::date::text")
            });
            format!("select '{n}' as t, count(*)::int8 as n, {d} from {n}")
        })
        .collect::<Vec<_>>()
        .join(" union all ");
    let counts: Vec<(String, i64, Option<String>, Option<String>)> = sqlx::query_as(&counts)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| shown(&e))?;
    let sources = rows(
        &mut tx,
        "select source_name, is_connected, data_through, last_sync_at, last_error_plain from wh_mart.dim_source order by 1",
    )
    .await
    .map_err(|e| shown(&e))?;
    // Other tools' records: which kinds there are, and the names each kind goes by inside `fields`.
    let records = rows(
        &mut tx,
        "with k as (select tool_name, source, record_type, count(*)::int as n, bool_or(is_partial) as is_partial from wh_mart.fct_tool_record group by 1, 2, 3 order by 1, 3 limit 60)
         select k.tool_name, k.record_type, k.n, k.is_partial, (select string_agg(y.x, ', ') from (select jsonb_object_keys(f.fields) as x from (select t.fields from wh_mart.fct_tool_record t
                        where t.source = k.source and t.record_type = k.record_type limit 1) f limit 40) y) as fields from k",
    )
    .await
    .map_err(|e| shown(&e))?;
    let _ = tx.rollback().await;
    let (mut full, mut empty) = (vec![], vec![]);
    for (n, _, about) in &list {
        let c = counts.iter().find(|c| c.0 == *n);
        if c.is_none_or(|c| c.1 == 0) {
            // Nothing in it: only what it would hold, so there's room for the tables that do.
            let what = about.split([':', ';', '.']).next().unwrap_or(about);
            empty.push(format!("{n}: {what}"));
            continue;
        }
        let c = c.expect("counted");
        let days = match (&c.2, &c.3) {
            (Some(a), Some(b)) => format!(", {a} to {b}"),
            _ => String::new(),
        };
        full.push(json!({ "table": n, "what": about, "rows": format!("{}{days}", c.1), "columns": cols.get(n) }));
    }
    let held: Vec<&str> = full.iter().filter_map(|t| t["table"].as_str()).collect();
    let guide = super::guide::fitting(&held);
    Ok(
        json!({ "rules": RULES, "guide": guide, "tableList": full, "emptyTables": empty, "connected": sources, "tool_records": records, "stillComing": super::fresh::still_coming(db, co).await }),
    )
}

/// Deals are read from the CRM table itself, the rest from the final tables.
pub fn full(table: &str) -> String {
    if table == "deals" {
        "wh.deals".into()
    } else {
        format!("wh_mart.{table}")
    }
}

/// How much each of these tables holds, and for which days: `(table, time column, name, one row in words)`.
pub async fn inside(
    db: &PgPool,
    co: &str,
    list: &[(&str, &str, &str, &str)],
) -> Result<Vec<Value>, String> {
    let sql = list
        .iter()
        .map(|(t, day, ..)| {
            let d = if day.is_empty() {
                "null::text, null::text".into()
            } else {
                format!("min({day})::date::text, max({day})::date::text")
            };
            format!("select '{t}', count(*)::int8, {d} from {}", full(t))
        })
        .collect::<Vec<_>>()
        .join(" union all ");
    let mut tx = walled(db, co, 8000).await.map_err(|e| shown(&e))?;
    let got: Vec<(String, i64, Option<String>, Option<String>)> = sqlx::query_as(&sql)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| shown(&e))?;
    let _ = tx.rollback().await;
    Ok(list
        .iter()
        .filter_map(|(t, _, name, what)| {
            let g = got.iter().find(|g| g.0 == *t && g.1 > 0)?;
            Some(json!({ "table": t, "name": name, "what": what, "rows": g.1, "from": g.2, "to": g.3 }))
        })
        .collect())
}

pub async fn overview(db: &PgPool, co: &str) -> Result<Value, String> {
    let mut tx = walled(db, co, 8000).await.map_err(|e| shown(&e))?;
    let sources = rows(
        &mut tx,
        "select source, status, last_sync_at, last_error from wh.sources order by source",
    )
    .await
    .map_err(|e| shown(&e))?;
    let metrics = rows(&mut tx, "select source, metric, min(day) as first_day, max(day) as last_day, count(*)::int as rows from wh.metrics_daily group by 1, 2 order by 1, 2").await.map_err(|e| shown(&e))?;
    let deals = rows(&mut tx, "select count(*)::int as deals, count(*) filter (where won)::int as won, min(created_at) as first, max(created_at) as last from wh.deals").await.map_err(|e| shown(&e))?;
    let events = rows(&mut tx, "select kind, source, count(*)::int as n from wh.events where at > now() - interval '90 days' group by 1, 2 order by n desc limit 40").await.map_err(|e| shown(&e))?;
    let _ = tx.rollback().await;
    Ok(
        json!({ "guide": GUIDE, "sources": sources, "metrics": metrics, "deals": deals.into_iter().next(), "events_last_90_days": events }),
    )
}

#[cfg(test)]
mod tests {
    use super::refuse;

    #[test]
    fn refuses_like_node() {
        let cases = [
            ("", Some("Write a SELECT query")),
            ("select 1;", None),
            (
                "delete from wh.deals",
                Some("Only SELECT (or WITH … SELECT) queries"),
            ),
            ("select 1; select 2", Some("One query at a time")),
            ("select 1 -- hi", Some("No comments in the query")),
            // A value in quotes is a value; a command isn't.
            (
                "select * from wh.deals where name = 'update; call -- me'",
                None,
            ),
            (
                "with x as (delete from wh.deals returning 1) select 1",
                Some("Only reading is allowed"),
            ),
            ("select pg_sleep(10)", Some("That function isn't allowed")),
            (
                "select * from public.workspaces",
                Some("Only the wh and wh_mart tables can be read"),
            ),
            (
                "select * from wh.secrets",
                Some(
                    "wh.secrets can't be read; use wh.sources, wh.deals, wh.content, wh.metrics_daily, wh.events, wh.attribution, wh.learnings, wh.identity, wh.tool_runs",
                ),
            ),
            (
                "WITH d as (select * from wh.\"deals\") select count(*) from d",
                None,
            ),
            ("select sum(spend) from wh_mart.fct_ad_daily", None),
            (
                "select * from \"wh_stg\".x",
                None, // the database refuses it: wh_reader has no rights there
            ),
            (
                "select * from wh_stg.x",
                Some("Only the wh and wh_mart tables can be read"),
            ),
        ];
        for (sql, want) in cases {
            assert_eq!(refuse(sql).as_deref(), want, "{sql}");
        }
        // Ways to hide a name from the checks.
        for sql in [
            r#"select U&"\0073et_config"('app.company_id', 'x', true)"#,
            r"select E'\'', set_config('app.company_id', 'x', true), E'\''",
            "select $$'$$, set_config('app.company_id', 'x', true), $$'$$",
            r#"select 1 as "'", set_config('app.company_id', 'x', true) as "'""#,
            "select ts_stat('select 1')",
            "select query_to_xml_and_xmlschema('select 1', true, true, '')",
            "select 'open",
            "select * from wh_mart.weekly_review",
        ] {
            assert!(refuse(sql).is_some(), "{sql}");
        }
    }
}
