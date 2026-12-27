//! Helpers the table screens share (Node: the small functions repeated at the top of each `pipeline/outbound/` table
//! file): the table's columns, "Unknown table", credits for a dollar cost, keys from names, and paid data.

use super::{Result, say};
use crate::toolkit::js;
use gtm_engine::ColumnRecord;
use serde_json::{Value, json};
use sqlx::PgPool;

/// `CREDIT_USD` (default $0.01).
pub fn credits() -> gtm_engine::credits::Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| gtm_engine::credits::Credits::new(v).ok())
        .unwrap_or_default()
}
/// Node `creditsForUsd`: cents for a dollar cost, to a ten-thousandth.
pub fn cfu(usd: f64) -> f64 {
    credits().credits_for_usd(usd)
}
pub fn credit_usd() -> f64 {
    credits().credit_usd
}

/// `getColumns(table)`.
pub async fn cols(db: &PgPool, table: &str) -> Result<Vec<ColumnRecord>> {
    Ok(gtm_engine::tables::get_columns(db, table).await?)
}
pub fn col_json(c: &ColumnRecord) -> Value {
    serde_json::to_value(c).unwrap_or(Value::Null)
}

/// The table, when it's this workspace's (Node `own()`: `getTable(id).catch(() => null)`, else "Unknown table").
pub async fn own(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let t: Option<Value> =
        sqlx::query_scalar("select to_jsonb(t) from tables t where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    match t {
        Some(t) if t["workspace_id"].as_str() == Some(ws) => Ok(t),
        _ => say("Unknown table"),
    }
}

/// `String(x ?? "")`.
pub fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        v => js::string(v),
    }
}
/// `String(x)` (undefined → "undefined").
pub fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        v => s(v),
    }
}
pub fn truthy(v: &Value) -> bool {
    js::truthy(v)
}
/// `Number(x)`.
pub fn num(v: &Value) -> f64 {
    js::to_number(v)
}
pub fn jnum(x: f64) -> Value {
    js::jnum(x)
}
/// A string list (`Array.isArray(x) ? x.map(String) : []`).
pub fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(js_string).collect())
        .unwrap_or_default()
}

/// `k.trim().toLowerCase().replace(/[^a-z0-9_]+/g, "_").replace(/^_+|_+$/g, "")`.
pub fn key_of(k: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in k.trim().to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            if gap {
                out.push('_');
                gap = false;
            }
            out.push(c);
        } else {
            gap = true;
        }
    }
    if gap {
        out.push('_');
    }
    out.trim_matches('_').into()
}
/// `s.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "")`.
pub fn snake(s: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap {
                out.push('_');
                gap = false;
            }
            out.push(c);
        } else {
            gap = true;
        }
    }
    if gap {
        out.push('_');
    }
    out.trim_matches('_').into()
}
/// `/^[a-z][a-z0-9_]{0,40}$/`.
pub fn is_key(k: &str) -> bool {
    !k.is_empty()
        && k.chars().count() <= 41
        && k.as_bytes()[0].is_ascii_lowercase()
        && k.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
/// The first `n` UTF-16 units (JS `slice(0, n)`).
pub fn cut(s: &str, n: usize) -> String {
    js::slice(s, n)
}
/// "first_name" → "First name".
pub fn title_case_key(k: &str) -> String {
    let s = k.replace('_', " ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
pub fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A row count.
pub async fn row_count(db: &PgPool, table: &str) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select count(*) from rows where table_id::text = $1")
            .bind(table)
            .fetch_one(db)
            .await?,
    )
}

/// Paid data for this process (Node `callOperation`'s backend): `None` is the demo answers (PROVIDER_MODE=mock);
/// otherwise the data gateway on TREG_TOKEN (without one a call says live data isn't connected).
pub fn providers() -> Option<gtm_providers::Providers> {
    if super::is_mock() {
        return None;
    }
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
        get("TREG_TOKEN"),
        Default::default(),
    )
    .ok()
}

/// One paid look-up (Node `callOperation(getOperation(op), input, { workspaceId, columnKey })`). `data` is the
/// backend (see [`providers`]); errors come back as `kind: "error"`.
pub async fn call(
    db: &PgPool,
    data: Option<&gtm_providers::Providers>,
    ws: &str,
    op: &str,
    input: &Value,
    column_key: &str,
) -> Result<gtm_engine::OpResult> {
    let op = gtm_engine::registry::get_operation(op)?;
    let wsid =
        uuid::Uuid::parse_str(ws).map_err(|_| super::Error::Say("Unknown workspace".into()))?;
    let mut o = gtm_engine::data::CallOptions::new(wsid);
    o.providers = data.cloned();
    o.column_key = Some(column_key.into());
    let r = gtm_engine::data::call_operation(db, &op, input, &o, chrono::Utc::now()).await?;
    Ok(r.result)
}

/// `rows` as json `{ id: … }` ids.
pub fn uuids(ids: &[String]) -> Vec<uuid::Uuid> {
    ids.iter()
        .filter_map(|s| uuid::Uuid::parse_str(s).ok())
        .collect()
}

/// `createRun(table, keys, by, rows)` → `{ runId, total }` as json numbers/ids.
pub async fn run(
    db: &PgPool,
    table: &str,
    keys: &[String],
    by: &str,
    rows: Option<&[String]>,
) -> Result<(String, i64)> {
    let ids = rows.map(uuids);
    let r = gtm_engine::runs::create_run(db, table, keys, by, ids.as_deref(), false).await?;
    Ok((r.run_id.to_string(), i64::from(r.total)))
}

/// `json!` shortcut for a list of strings.
pub fn jstrs(v: &[String]) -> Value {
    json!(v)
}

/// A timestamp column as Node's JSON gives it (`2026-12-18T10:00:00.000Z`), for SQL.
pub fn ts(col: &str) -> String {
    format!("to_char({col} at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
}
/// `Number(x ?? d)`.
pub fn numd(v: &Value, d: f64) -> f64 {
    if v.is_null() { d } else { num(v) }
}
