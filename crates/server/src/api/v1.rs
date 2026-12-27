//! The public table API (Node `app/api/v1/tables/...`), with a workspace key: `Authorization: Bearer gtm_…`.
//! Read keys list tables and read rows; edit keys also add rows (auto-run columns start) and run a column.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

struct Key {
    ws: String,
    edit: bool,
}

/// Does the request carry a valid key? (The desktop's launch-token guard checks this before letting a write through.)
pub(crate) async fn key_valid(api: &Api, headers: &HeaderMap) -> bool {
    key(api, headers).await.is_ok()
}

/// The workspace and role for the request's key, or Node's 401 and message.
async fn key(api: &Api, headers: &HeaderMap) -> Result<Key, Response> {
    let h = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let t = h
        .get(..7)
        .filter(|p| p.eq_ignore_ascii_case("bearer "))
        .map_or(h, |_| &h[7..])
        .trim_start()
        .trim();
    if !t.starts_with("gtm_") {
        return Err(error(
            StatusCode::UNAUTHORIZED,
            "Send your API key as Authorization: Bearer gtm_…",
        ));
    }
    type Row = (
        String,
        String,
        String,
        bool,
        bool,
        Option<String>,
        Option<String>,
        String,
    );
    let row: Option<Row> = sqlx::query_as(
        "select id::text, workspace_id::text, role, revoked_at is not null, coalesce(expires_at < now(), false), created_by, budget_id, name from api_keys where hash = $1",
    )
    .bind(gtm_auth::compat::hash_token(t))
    .fetch_optional(&api.db)
    .await
    .map_err(|e| oops(&e))?;
    let Some((id, ws, role, revoked, expired, created_by, budget, name)) = row else {
        return Err(error(StatusCode::UNAUTHORIZED, "That key isn't valid"));
    };
    if revoked {
        return Err(error(StatusCode::UNAUTHORIZED, "That key isn't valid"));
    }
    if expired {
        return Err(error(StatusCode::UNAUTHORIZED, "That key has expired"));
    }
    // A key acts as the person who made it (the app's security review): refused once they've left the
    // company, and an edit key only edits while they can still edit Outbound.
    let Some(m) = super::mcp::member_now(api, &ws, created_by.as_deref()).await else {
        return Err(error(
            StatusCode::UNAUTHORIZED,
            "The person who made this key is no longer on the company · ask an admin for a new key",
        ));
    };
    super::mcp::pays_from_key(budget, name);
    if gtm_mcp::access::tool_refusal(&m, "list_tables", false).is_some() {
        return Err(error(
            StatusCode::FORBIDDEN,
            "This key's owner doesn't have Outbound access",
        ));
    }
    let _ = sqlx::query("update api_keys set last_used_at = now() where id::text = $1")
        .bind(&id)
        .execute(&api.db)
        .await;
    Ok(Key {
        ws,
        edit: role == "edit" && gtm_mcp::access::tool_refusal(&m, "add_rows", true).is_none(),
    })
}

fn oops(e: &dyn std::fmt::Display) -> Response {
    eprintln!("/api/v1: {e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}

async fn owned(api: &Api, table: &str, ws: &str) -> bool {
    sqlx::query_scalar::<_, i32>(
        "select 1 from tables where id::text = $1 and workspace_id::text = $2 and deleted_at is null",
    )
    .bind(table)
    .bind(ws)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten()
    .is_some()
}

/// GET /api/v1/tables
pub async fn tables(State(api): State<Api>, headers: HeaderMap) -> Response {
    let k = match key(&api, &headers).await {
        Ok(k) => k,
        Err(r) => return r,
    };
    match sqlx::query_scalar::<_, Value>(
        r#"select jsonb_build_object('id', t.id, 'name', t.name, 'created_at', to_char(t.created_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
             'rows', (select count(*)::int from rows r where r.table_id = t.id))
           from tables t where t.workspace_id::text = $1 and t.deleted_at is null and t.play_run_id is null order by t.created_at desc limit 500"#,
    )
    .bind(&k.ws)
    .fetch_all(&api.db)
    .await
    {
        Ok(t) => Json(json!({ "tables": t })).into_response(),
        Err(e) => oops(&e),
    }
}

/// GET /api/v1/tables/:id/rows?offset=&limit= (up to 500)
pub async fn rows_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let k = match key(&api, &headers).await {
        Ok(k) => k,
        Err(r) => return r,
    };
    if !owned(&api, &id, &k.ws).await {
        return error(StatusCode::NOT_FOUND, "Unknown table");
    }
    let num = |n: &str, d: f64| {
        q.get(n)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(d)
    };
    let offset = num("offset", 0.).max(0.) as i64;
    let limit = num("limit", 100.).clamp(1., 500.) as i64;
    let v = match gtm_engine::tables::table_view(&api.db, &id, offset, limit, None).await {
        Ok(v) => v,
        Err(e) => return oops(&e),
    };
    let columns: Vec<Value> = v["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| json!({ "key": c["key"], "name": c["name"] }))
        .collect();
    let rows: Vec<Value> = v["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let values: Map<String, Value> = r["cells"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, c)| {
                    let val = if c["status"] == "done" {
                        if c["data"].is_null() {
                            c["display"].clone()
                        } else {
                            c["data"].clone()
                        }
                    } else {
                        Value::Null
                    };
                    (key.clone(), val)
                })
                .collect();
            json!({ "id": r["id"], "values": values })
        })
        .collect();
    Json(json!({ "columns": columns, "total": v["total_rows"], "rows": rows })).into_response()
}

/// POST /api/v1/tables/:id/rows { rows: [...] } (edit keys, up to 1,000)
pub async fn rows_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let k = match key(&api, &headers).await {
        Ok(k) => k,
        Err(r) => return r,
    };
    if !k.edit {
        return error(StatusCode::FORBIDDEN, "This key can only read");
    }
    if !owned(&api, &id, &k.ws).await {
        return error(StatusCode::NOT_FOUND, "Unknown table");
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let rows: Vec<Value> = match &b {
        Value::Array(a) => a.clone(),
        Value::Object(o) => match o.get("rows") {
            Some(Value::Array(a)) => a.clone(),
            _ => vec![b.clone()],
        },
        _ => vec![],
    };
    if rows.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Send { rows: [...] }");
    }
    if rows.len() > 1000 {
        return error(StatusCode::BAD_REQUEST, "Up to 1,000 rows at a time");
    }
    let rows: Vec<Value> = rows.into_iter().filter(Value::is_object).collect();
    match gtm_engine::tables::add_rows(&api.db, &id, &rows, "api").await {
        Ok(n) => Json(json!({ "added": n })).into_response(),
        Err(e) => oops(&e),
    }
}

/// POST /api/v1/tables/:id/run { column, which: "empty" | "all" } (edit keys)
pub async fn run(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let k = match key(&api, &headers).await {
        Ok(k) => k,
        Err(r) => return r,
    };
    if !k.edit {
        return error(StatusCode::FORBIDDEN, "This key can only read");
    }
    if !owned(&api, &id, &k.ws).await {
        return error(StatusCode::NOT_FOUND, "Unknown table");
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let column = match &b["column"] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let every = b["which"] == "all";
    let col: Option<(uuid::Uuid, String)> =
        match sqlx::query_as("select id, kind from columns where table_id::text = $1 and key = $2")
            .bind(&id)
            .bind(&column)
            .fetch_optional(&api.db)
            .await
        {
            Ok(c) => c,
            Err(e) => return oops(&e),
        };
    let Some((col_id, _)) = col.filter(|c| c.1 != "input") else {
        return error(StatusCode::BAD_REQUEST, "That column has nothing to run");
    };
    // Node's rowsFor: "every" re-runs all rows; otherwise the rows without a finished value.
    let ids: Vec<uuid::Uuid> = match if every {
        sqlx::query_scalar("select id from rows where table_id::text = $1 order by position")
            .bind(&id)
            .fetch_all(&api.db)
            .await
    } else {
        sqlx::query_scalar(
            "select r.id from rows r left join cells c on c.row_id = r.id and c.column_id = $2
              where r.table_id::text = $1 and coalesce(c.status, 'empty') <> 'done' order by r.position",
        )
        .bind(&id)
        .bind(col_id)
        .fetch_all(&api.db)
        .await
    } {
        Ok(v) => v,
        Err(e) => return oops(&e),
    };
    if ids.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Every row already has a value");
    }
    match gtm_engine::runs::create_run(&api.db, &id, &[column], "ui", Some(&ids), false).await {
        Ok(r) => Json(json!({ "ran": ids.len(), "run_id": r.run_id })).into_response(),
        Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}
