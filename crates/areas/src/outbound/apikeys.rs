//! Workspace API keys for /api/v1 (Node `outbound/apikeys.ts`). The key is shown once; only its SHA-256 is kept. Role
//! read: list tables and read rows; role edit: also add rows and run a column. Keys can expire and be revoked one by
//! one. (Reading a request's key lives with /api/v1.)

use super::{Result, say};
use crate::toolkit::js;
use serde_json::{Value, json};
use sha2::Digest;
use sqlx::PgPool;

pub fn hash(t: &str) -> String {
    hex::encode(sha2::Sha256::digest(t.as_bytes()))
}

pub async fn list_keys(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select k.id, k.name, k.role, k.prefix, k.expires_at, k.revoked_at, k.last_used_at, k.created_by, k.created_at, k.budget_id, b.name as budget_name
           from api_keys k left join spend_budgets b on b.id = k.budget_id and b.deleted_at is null where k.workspace_id::text = $1 order by k.created_at desc) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

pub async fn create_key(db: &PgPool, ws: &str, b: &Value, who: &str) -> Result<Value> {
    let raw = if b["name"].is_null() {
        String::new()
    } else {
        js::string(&b["name"])
    };
    let name = js::slice(js::trim(&raw), 60);
    if name.is_empty() {
        return say("Name the key");
    }
    let role = if b["role"] == "edit" { "edit" } else { "read" };
    let days = if b["days"].is_null() {
        0.
    } else {
        js::to_number(&b["days"])
    };
    use base64::Engine;
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|e| super::Error::Say(e.to_string()))?;
    let token = format!(
        "gtm_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    );
    let expires = (days > 0.)
        .then(|| chrono::Utc::now() + chrono::Duration::milliseconds((days * 86_400_000.) as i64));
    let scopes: Vec<&str> = if role == "edit" {
        vec!["read", "draft"]
    } else {
        vec!["read"]
    };
    let id: String = sqlx::query_scalar(
        "insert into api_keys (workspace_id, name, role, prefix, hash, expires_at, created_by, scopes) values ($1::uuid,$2,$3,$4,$5,$6,$7,$8) returning id::text",
    )
    .bind(ws)
    .bind(name)
    .bind(role)
    .bind(&token[..10])
    .bind(hash(&token))
    .bind(expires)
    .bind(who)
    .bind(scopes)
    .fetch_one(db)
    .await?;
    Ok(json!({ "id": id, "token": token }))
}

pub async fn revoke_key(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    sqlx::query(
        "update api_keys set revoked_at = now() where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .execute(db)
    .await?;
    Ok(json!({ "ok": true }))
}
