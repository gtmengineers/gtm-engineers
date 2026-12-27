//! Table tools (Node `tools.ts` "Tables" block) on the Rust engine.

use crate::{Ctx, app_link, engine_err};
use gtm_engine::{runs, tables};
use serde_json::{Value, json};
use std::sync::LazyLock;
use uuid::Uuid;

pub const NAMES: &[&str] = &[
    "list_tables",
    "create_table",
    "describe_table",
    "set_brief",
    "list_operations",
    "search_companies",
    "add_rows",
    "add_column",
    "update_column",
    "delete_column",
    "run_columns",
    "delete_rows",
    "get_run",
    "query_rows",
    "list_lookups",
];

static OPERATIONS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../contracts/operations-described.json"))
        .expect("operations-described.json")
});

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing or bad input: {k}"))
}

fn strings(a: &Value, k: &str) -> Option<Vec<String>> {
    a.get(k).and_then(Value::as_array).map(|v| {
        v.iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    })
}

fn ids(v: &[String]) -> Result<Vec<Uuid>, String> {
    v.iter()
        .map(|x| Uuid::parse_str(x).map_err(|_| "Missing or bad input: row_ids".to_owned()))
        .collect()
}

/// The table, if it is this workspace's (Node `ownTable`).
async fn own(ctx: &Ctx<'_>, table: &str) -> Result<Value, String> {
    let bad = || format!("No table with id \"{table}\" · list_tables shows yours");
    Uuid::parse_str(table).map_err(|_| bad())?;
    let t = tables::get_table(ctx.db, table).await.map_err(|_| bad())?;
    if t.get("workspace_id").and_then(Value::as_str) != Some(ctx.workspace_id.as_str()) {
        return Err(bad());
    }
    Ok(t)
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "list_tables" => tables::list_tables(ctx.db, &ctx.workspace_id, 200)
            .await
            .map(|ts| {
                ts.into_iter()
                    .filter(|t| t["deleted_at"].is_null())
                    .map(|mut t| {
                        let id = t["id"].clone();
                        if let Some(o) = t.as_object_mut() {
                            o.remove("id");
                            o.insert("table_id".into(), id.clone());
                            o.insert(
                                "url".into(),
                                json!(app_link(&format!(
                                    "/outbound/t/{}",
                                    id.as_str().unwrap_or("")
                                ))),
                            );
                        }
                        t
                    })
                    .collect::<Vec<_>>()
                    .into()
            })
            .map_err(engine_err),
        "create_table" => create_table(a, ctx).await,
        "describe_table" => describe_table(a, ctx).await,
        "set_brief" => set_brief(a, ctx).await,
        "list_operations" => Ok(OPERATIONS.clone()),
        "search_companies" => search(a, ctx).await,
        "add_rows" => add_rows(a, ctx).await,
        "add_column" => add_column(a, ctx).await,
        "update_column" => update_column(a, ctx).await,
        "delete_column" => delete_column(a, ctx).await,
        "run_columns" => run_columns(a, ctx).await,
        "delete_rows" => delete_rows(a, ctx).await,
        "get_run" => get_run(a, ctx).await,
        "query_rows" => query_rows(a, ctx).await,
        "list_lookups" => Ok(list_lookups()),
        _ => return None,
    })
}

async fn create_table(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = tables::create_table(ctx.db, &ctx.workspace_id, s(a, "name")?, "company")
        .await
        .map_err(engine_err)?;
    Ok(json!({ "table_id": id, "url": app_link(&format!("/outbound/t/{id}")) }))
}

async fn describe_table(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    let t = own(ctx, tid).await?;
    let cols = tables::get_columns(ctx.db, tid).await.map_err(engine_err)?;
    let counts: Vec<(String, String, i32)> = sqlx::query_as(
        "select col.key, c.status, count(*)::int from cells c join columns col on col.id = c.column_id where c.table_id = $1::uuid group by col.key, c.status",
    )
    .bind(tid)
    .fetch_all(ctx.db)
    .await
    .map_err(|e| engine_err(e.into()))?;
    let rows: i32 = sqlx::query_scalar("select count(*)::int from rows where table_id = $1::uuid")
        .bind(tid)
        .fetch_one(ctx.db)
        .await
        .map_err(|e| engine_err(e.into()))?;
    let mut status = serde_json::Map::new();
    for (k, st, n) in counts {
        status.entry(k).or_insert_with(|| json!({}))[&st] = json!(n);
    }
    let columns: Vec<Value> = cols
        .iter()
        .map(|c| {
            let mut config = c.config.clone();
            if let Some(o) = config.as_object_mut() {
                o.remove("max_cost_usd");
                o.remove("fallback");
            }
            json!({ "key": c.key, "name": c.name, "kind": c.kind, "config": config, "run_condition": c.run_condition })
        })
        .collect();
    Ok(
        json!({ "table_id": tid, "name": t["name"], "url": app_link(&format!("/outbound/t/{tid}")), "brief": t["brief"], "rows": rows, "columns": columns, "status_counts": status }),
    )
}

async fn set_brief(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    let t = own(ctx, tid).await?;
    let mut brief = t
        .get("brief")
        .filter(|b| b.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    for (k, v) in a
        .get("brief")
        .and_then(Value::as_object)
        .ok_or("Missing or bad input: brief")?
    {
        brief[k] = v.clone();
    }
    let name = t["name"].as_str().unwrap_or("");
    let name = match brief
        .get("industry")
        .and_then(Value::as_str)
        .filter(|i| name == "Untitled table" && !i.is_empty())
    {
        Some(i) => {
            let mut c = i.chars();
            let first = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>())
                .unwrap_or_default();
            (first + c.as_str()).chars().take(80).collect()
        }
        None => name.to_owned(),
    };
    sqlx::query("update tables set brief = $2, name = $3 where id = $1::uuid")
        .bind(tid)
        .bind(&brief)
        .bind(&name)
        .execute(ctx.db)
        .await
        .map_err(|e| engine_err(e.into()))?;
    let missing: Vec<&str> = [
        "offer",
        "industry",
        "employees_min",
        "countries",
        "personas",
    ]
    .into_iter()
    .filter(|k| match brief.get(*k) {
        None | Some(Value::Null) => true,
        Some(Value::Array(v)) => v.is_empty(),
        _ => false,
    })
    .collect();
    Ok(json!({ "brief": brief, "missing_required": missing }))
}

async fn search(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(25);
    if limit > 100 {
        return Err("Missing or bad input: limit".into());
    }
    if a.get("hiring_roles").is_some_and(|r| {
        !r.is_null()
            && r.as_array()
                .is_none_or(|r| r.len() > 4 || r.iter().any(|x| !x.is_string()))
    }) {
        return Err("Missing or bad input: hiring_roles".into());
    }
    let mut filters = a.clone();
    if let Some(o) = filters.as_object_mut() {
        o.remove("table_id");
        o.remove("limit");
    }
    gtm_areas::outbound::search_into::search_into_table(ctx.db, tid, &filters, Some(limit))
        .await
        .map_err(engine_err)
}

async fn add_rows(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let rows = a
        .get("rows")
        .and_then(Value::as_array)
        .filter(|r| r.len() <= 1000)
        .ok_or("Missing or bad input: rows")?;
    let added = tables::add_rows(ctx.db, tid, rows, ctx.actor.as_str())
        .await
        .map_err(engine_err)?;
    Ok(json!({ "added": added }))
}

async fn add_column(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let spec: tables::ColumnSpec =
        serde_json::from_value(a.get("column").cloned().unwrap_or_default())
            .map_err(|_| "Missing or bad input: column".to_owned())?;
    let c = tables::add_column(ctx.db, tid, &spec)
        .await
        .map_err(engine_err)?;
    Ok(json!({ "key": c.key, "depends_on": c.depends_on }))
}

async fn update_column(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let c = tables::update_column(ctx.db, tid, s(a, "key")?, a, false)
        .await
        .map_err(engine_err)?;
    Ok(json!({ "key": c.key, "version": c.version }))
}

async fn delete_column(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let key = s(a, "key")?;
    tables::delete_column(ctx.db, tid, key)
        .await
        .map_err(engine_err)?;
    Ok(json!({ "deleted": key }))
}

async fn run_columns(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let keys = strings(a, "column_keys").ok_or("Missing or bad input: column_keys")?;
    let rows = strings(a, "row_ids").map(|v| ids(&v)).transpose()?;
    let only_missing = a
        .get("only_missing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let r = runs::create_run(
        ctx.db,
        tid,
        &keys,
        ctx.actor.as_str(),
        rows.as_deref(),
        only_missing,
    )
    .await
    .map_err(engine_err)?;
    Ok(json!({ "run_id": r.run_id, "cells": r.total }))
}

async fn delete_rows(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let rows = strings(a, "row_ids")
        .filter(|v| !v.is_empty() && v.len() <= 1000)
        .ok_or("Missing or bad input: row_ids")?;
    let n = tables::delete_rows(ctx.db, tid, &ids(&rows)?)
        .await
        .map_err(engine_err)?;
    Ok(json!({ "deleted": n }))
}

/// Node returns any run by id; here only this workspace's runs.
/// A table run or a play run, waiting up to `wait_seconds` (default 30, max 50) for it to finish so the AI doesn't poll
/// turn after turn (Node `waitRun` / `playRun`).
async fn get_run(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let rid = s(a, "run_id")?;
    let wait = match a.get("wait_seconds") {
        None | Some(Value::Null) => 30.,
        Some(v) => v
            .as_f64()
            .filter(|n| (0. ..=50.).contains(n))
            .ok_or("Missing or bad input: wait_seconds")?,
    };
    let until = std::time::Instant::now() + std::time::Duration::from_secs_f64(wait);
    let table: Option<(bool, String)> = if Uuid::parse_str(rid).is_ok() {
        sqlx::query_as(
            "select t.workspace_id::text = $2, r.table_id::text from runs r join tables t on t.id = r.table_id where r.id::text = $1",
        )
        .bind(rid)
        .bind(&ctx.workspace_id)
        .fetch_optional(ctx.db)
        .await
        .map_err(|e| engine_err(e.into()))?
    } else {
        None
    };
    if let Some((true, table_id)) = table {
        let mut r = runs::get_run(ctx.db, rid).await.map_err(engine_err)?;
        while r["status"] == "running" && std::time::Instant::now() < until {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            r = runs::get_run(ctx.db, rid).await.map_err(engine_err)?;
        }
        r["table_id"] = json!(table_id);
        r["url"] = json!(app_link(&format!("/outbound/t/{table_id}")));
        if r["status"] == "running" {
            r["next"] = json!("Still running · call get_run again (it waits up to 50 seconds)");
        }
        return Ok(r);
    }
    let mut p = crate::builder::play_run(ctx, rid).await?.ok_or_else(|| {
        format!("No run with id \"{rid}\" · run ids come from run_columns, test_play or run_play")
    })?;
    while p["status"] == "running" && std::time::Instant::now() < until {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        match crate::builder::play_run(ctx, rid).await? {
            Some(x) => p = x,
            None => break,
        }
    }
    if p["status"] == "running" {
        p["next"] = json!("Still running · call get_run again");
    }
    Ok(p)
}

async fn query_rows(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let tid = s(a, "table_id")?;
    own(ctx, tid).await?;
    let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(50);
    if limit > 200 {
        return Err("Missing or bad input: limit".into());
    }
    let view = tables::table_view(ctx.db, tid, 0, 2000, None)
        .await
        .map_err(engine_err)?;
    let empty = vec![];
    let mut rows: Vec<&Value> = view["rows"].as_array().unwrap_or(&empty).iter().collect();
    if let Some(w) = a.get("where").filter(|w| w.is_object()) {
        let col = w
            .get("column")
            .and_then(Value::as_str)
            .ok_or("Missing or bad input: where.column")?;
        let status = w.get("status").and_then(Value::as_str);
        let contains = w
            .get("contains")
            .and_then(Value::as_str)
            .map(str::to_lowercase);
        rows.retain(|r| {
            let c = &r["cells"][col];
            if c.is_null() {
                return false;
            }
            if status.is_some_and(|st| c["status"].as_str() != Some(st)) {
                return false;
            }
            let display = match &c["display"] {
                Value::String(x) => x.clone(),
                Value::Null => "null".into(),
                other => other.to_string(),
            };
            contains
                .as_ref()
                .is_none_or(|needle| display.to_lowercase().contains(needle))
        });
    }
    let keys = strings(a, "columns").unwrap_or_else(|| {
        view["columns"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .filter_map(|c| c["key"].as_str().map(str::to_owned))
            .collect()
    });
    let out: Vec<Value> = rows
        .iter()
        .take(limit as usize)
        .map(|r| {
            let mut o = serde_json::Map::new();
            o.insert("row_id".into(), r["id"].clone());
            for k in &keys {
                o.insert(k.clone(), r["cells"][k]["display"].clone());
            }
            Value::Object(o)
        })
        .collect();
    Ok(json!({ "total_matching": rows.len(), "rows": out }))
}

fn list_lookups() -> Value {
    let credit: f64 = std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.01);
    gtm_engine::lookups::LOOKUPS
        .iter()
        .map(|l| {
            let usd = l["usd"].as_f64().unwrap_or(0.);
            json!({ "endpoint": l["endpoint"], "does": l["name"], "inputs": l["inputs"], "credits_per_call": (usd / credit * 100.).round() / 100. })
        })
        .collect()
}
