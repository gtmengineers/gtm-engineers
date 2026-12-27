//! Shared, expiring Postgres cache; no process-local entries.
use crate::{Result, id};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};

fn stable(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(s.trim().to_lowercase()),
        Value::Array(a) => Value::Array(a.iter().map(stable).collect()),
        Value::Object(o) => {
            let mut keys: Vec<_> = o.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), stable(&o[k])))
                    .collect(),
            )
        }
        _ => v.clone(),
    }
}
/// The searches limited by country. Their key also says which countries were searched, and by which reading of a place
/// (`v2`: one that can't be read asks): an answer kept from when an unread country was left out, or read as
/// other countries, is never used for this question.
const BY_COUNTRY: &[&str] = &["company.search", "companies.hiring", "decision_maker"];
fn places(input: &Value) -> String {
    let mut codes: Vec<String> = input["countries"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(std::iter::once(&input["country"]))
        .filter_map(Value::as_str)
        .filter(|p| !p.trim().is_empty())
        .flat_map(|p| match crate::live::place_isos(p) {
            Ok(isos) if isos.is_empty() => vec!["anywhere".into()],
            Ok(isos) => isos,
            Err(_) => vec!["unread".into()],
        })
        .collect();
    codes.sort();
    codes.dedup();
    codes.join(",")
}
pub fn cache_key(operation: &str, input: &Value) -> String {
    let what = if BY_COUNTRY.contains(&operation) {
        format!("{operation}|v2:{}|{}", places(input), stable(input))
    } else {
        format!("{operation}|{}", stable(input))
    };
    hex::encode(Sha256::digest(what.as_bytes()))
}
pub async fn cache_get(db: &PgPool, workspace: &str, key: &str) -> Result<Option<(String, Value)>> {
    let r = sqlx::query("select outcome, response from provider_cache where workspace_id=$1 and cache_key=$2 and expires_at>now()")
        .bind(id(workspace)?).bind(key).fetch_optional(db).await?;
    r.map(|r| Ok((r.try_get("outcome")?, r.try_get("response")?)))
        .transpose()
}
pub async fn cache_put(
    db: &PgPool,
    workspace: &str,
    key: &str,
    op: &str,
    outcome: &str,
    response: &Value,
    ttl_days: f64,
) -> Result<()> {
    let days = if outcome == "miss" {
        ttl_days.min(14.)
    } else {
        ttl_days
    };
    sqlx::query("insert into provider_cache(workspace_id,cache_key,operation,outcome,response,expires_at) values($1,$2,$3,$4,$5,now()+$6*interval '1 day') on conflict(workspace_id,cache_key) do update set outcome=excluded.outcome,response=excluded.response,expires_at=excluded.expires_at")
        .bind(id(workspace)?).bind(key).bind(op).bind(outcome).bind(response).bind(days).execute(db).await?;
    Ok(())
}
