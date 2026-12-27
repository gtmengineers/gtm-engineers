//! The AI's only window on the company's data (Node `pipeline/wh/agent-query.ts`): reads run as `wh_reader` behind the
//! company wall (row-level security), in a read-only transaction with a time limit and at most 500 rows. The SQL is
//! checked first; the database wall is the real guard.

use crate::Ctx;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::{Executor, Postgres, Transaction};
use std::sync::LazyLock;

pub const NAMES: &[&str] = &["warehouse_overview", "warehouse_query"];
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
    re(r"(?i)\b(set_config|current_setting|pg_\w+|dblink\w*|lo_\w+|txid\w*|query_to_xml|xpath)\b")
});
static SCHEMAS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)\b(pipeline|public|information_schema|pg_catalog|extensions|auth|storage)\s*\.")
});
static NAMED: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)\bwh\s*\.\s*"?([a-z_0-9]+)"?"#));
static TRAILING: LazyLock<Regex> = LazyLock::new(|| re(r";\s*$"));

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
    if s.contains(';') {
        return Some("One query at a time".into());
    }
    if COMMENT.is_match(s) {
        return Some("No comments in the query".into());
    }
    if WRITES.is_match(s) {
        return Some("Only reading is allowed".into());
    }
    if FUNCS.is_match(s) {
        return Some("That function isn't allowed".into());
    }
    if SCHEMAS.is_match(s) {
        return Some("Only the wh tables can be read".into());
    }
    for c in NAMED.captures_iter(s) {
        let t = c[1].to_lowercase();
        if !TABLES.contains(&t.as_str()) {
            let all: Vec<String> = TABLES.iter().map(|t| format!("wh.{t}")).collect();
            return Some(format!("wh.{t} can't be read; use {}", all.join(", ")));
        }
    }
    None
}

/// A read-only transaction as `wh_reader`, seeing only this company's rows.
async fn walled<'a>(
    ctx: &Ctx<'a>,
    timeout_ms: u32,
) -> Result<Transaction<'a, Postgres>, sqlx::Error> {
    let mut tx = ctx.db.begin().await?;
    tx.execute("set local role wh_reader").await?;
    sqlx::query("select set_config('app.company_id', $1, true)")
        .bind(&ctx.workspace_id)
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

pub async fn query(ctx: &Ctx<'_>, sql: &str) -> Result<Value, String> {
    if let Some(why) = refuse(sql) {
        return Err(why);
    }
    let s = TRAILING.replace(sql.trim(), "").into_owned();
    let mut tx = walled(ctx, 5000).await.map_err(|e| shown(&e))?;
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

pub async fn overview(ctx: &Ctx<'_>) -> Result<Value, String> {
    let mut tx = walled(ctx, 8000).await.map_err(|e| shown(&e))?;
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

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "warehouse_overview" => overview(ctx).await,
        "warehouse_query" => match a.get("sql").and_then(Value::as_str) {
            Some(sql) => query(ctx, sql).await,
            None => Err("Missing or bad input: sql".into()),
        },
        _ => return None,
    })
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
            (
                "select * from wh.deals where name = 'update'",
                Some("Only reading is allowed"),
            ),
            ("select pg_sleep(10)", Some("That function isn't allowed")),
            (
                "select * from public.workspaces",
                Some("Only the wh tables can be read"),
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
        ];
        for (sql, want) in cases {
            assert_eq!(refuse(sql).as_deref(), want, "{sql}");
        }
    }
}
