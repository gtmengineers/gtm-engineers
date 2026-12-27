//! Play-building tools for an operator's MCP connection (Node `tools.ts` "Building plays" block): full editing, cost
//! before and after, saved steps, export/import and the client's keys. Costs are in credits (operators only).

use crate::Ctx;
use gtm_areas::plays::{builder as B, engine as P};
use gtm_engine::{ColumnRecord, credits, ledger::Credits};
use serde_json::{Map, Value, json};

pub const NAMES: &[&str] = &[
    "create_custom_play",
    "add_step",
    "update_step",
    "remove_step",
    "move_step",
    "set_trigger",
    "set_source",
    "set_destinations",
    "estimate_play",
    "get_play_run",
    "list_runs",
    "trace_record",
    "publish_play",
    "run_play",
    "save_step",
    "list_functions",
    "use_function",
    "export_play",
    "import_play",
    "export_run",
    "export_audience",
    "set_client_secret",
];

fn err(e: P::Error) -> String {
    match e {
        P::Error::Say(s) => s,
        P::Error::Db(d) => crate::engine_err(d.into()),
    }
}
fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing or bad input: {k}"))
}
fn opt<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}
fn strings(a: &Value, k: &str) -> Vec<String> {
    a[k].as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}
pub(crate) fn credit() -> Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| Credits::new(v).ok())
        .unwrap_or_default()
}
fn keys(spec: &Value) -> Value {
    spec["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| c["key"].clone())
        .collect()
}
fn records(cols: &[Value]) -> Vec<ColumnRecord> {
    cols.iter()
        .map(|c| ColumnRecord {
            id: uuid::Uuid::nil(),
            table_id: uuid::Uuid::nil(),
            key: c["key"].as_str().unwrap_or("").into(),
            name: c["name"].as_str().unwrap_or("").into(),
            kind: c["kind"].as_str().unwrap_or("").into(),
            config: if c["config"].is_null() {
                json!({})
            } else {
                c["config"].clone()
            },
            run_condition: c["run_condition"].as_str().map(str::to_owned),
            depends_on: vec![],
            position: 0,
            version: 0,
        })
        .collect()
}
fn estimate(cols: &[Value], rows: i64) -> Result<Value, String> {
    credits::estimate_steps(&records(cols), rows, credit()).map_err(crate::engine_err)
}
/// Where to insert: after `after`, or at the end. A missing `after` key inserts first (Node: findIndex -1 + 1).
fn insert_at(cols: &[Value], after: Option<&str>) -> usize {
    match after {
        Some(k) => cols.iter().position(|c| c["key"] == k).map_or(0, |i| i + 1),
        None => cols.len(),
    }
}

async fn own(ctx: &Ctx<'_>, id: &str) -> Result<Value, String> {
    crate::plays::own(ctx, id).await
}
/// A run's table, if the run is this client's.
async fn own_run(ctx: &Ctx<'_>, run: &str) -> Result<Value, String> {
    let r: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(r) || jsonb_build_object('workspace_id', p.workspace_id) from play_runs r join plays p on p.id = r.play_id where r.id::text = $1",
    )
    .bind(run)
    .fetch_optional(ctx.db)
    .await
    .map_err(|e| crate::engine_err(e.into()))?;
    r.filter(|r| r["workspace_id"].as_str() == Some(ctx.workspace_id.as_str()))
        .ok_or_else(|| "Run not found in this client".into())
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "create_custom_play" => create(a, ctx).await,
        "add_step" => add_step(a, ctx).await,
        "update_step" => update_step(a, ctx).await,
        "remove_step" => remove_step(a, ctx).await,
        "move_step" => move_step(a, ctx).await,
        "set_trigger" => set_trigger(a, ctx).await,
        "set_source" => set_source(a, ctx).await,
        "set_destinations" => set_destinations(a, ctx).await,
        "estimate_play" => estimate_play(a, ctx).await,
        "get_play_run" => get_play_run(a, ctx).await,
        "list_runs" => list_runs(a, ctx).await,
        "trace_record" => trace_record(a, ctx).await,
        "publish_play" => publish(a, ctx).await,
        "run_play" => run_play(a, ctx).await,
        "save_step" => save_step(a, ctx).await,
        "list_functions" => B::list_functions(ctx.db)
            .await
            .map(Value::from)
            .map_err(err),
        "use_function" => use_function(a, ctx).await,
        "export_play" => export_play(a, ctx).await,
        "import_play" => B::import_play(ctx.db, &ctx.workspace_id, &a["play"])
            .await
            .map_err(err),
        "export_run" => export_run(a, ctx).await,
        "export_audience" => export_audience(a, ctx).await,
        "set_client_secret" => B::set_secret(
            ctx.db,
            &ctx.workspace_id,
            s(a, "name").unwrap_or(""),
            s(a, "value").unwrap_or(""),
        )
        .await
        .map_err(err),
        _ => return None,
    })
}

async fn create(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let entity = s(a, "entity")?;
    if !["company", "person"].contains(&entity) {
        return Err("Missing or bad input: entity".into());
    }
    let id = B::create_custom_play(ctx.db, &ctx.workspace_id, s(a, "name")?, entity)
        .await
        .map_err(err)?;
    Ok(json!({ "play_id": id }))
}

async fn add_step(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    if !a["step"].is_object() {
        return Err("Missing or bad input: step".into());
    }
    let after = opt(a, "after");
    let spec = B::edit_steps(
        ctx.db,
        id,
        |mut cols| {
            let i = insert_at(&cols, after);
            cols.insert(i, a["step"].clone());
            Ok(cols)
        },
        &strings(a, "inputs"),
    )
    .await
    .map_err(err)?;
    let cols = spec["columns"].as_array().cloned().unwrap_or_default();
    Ok(json!({ "steps": keys(&spec), "estimate": estimate(&cols, 1)? }))
}

async fn update_step(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let key = s(a, "key")?;
    let spec = B::edit_steps(
        ctx.db,
        id,
        |cols| {
            Ok(cols
                .into_iter()
                .map(|mut c| {
                    if c["key"] != key {
                        return c;
                    }
                    if let Some(n) = opt(a, "name").filter(|n| !n.is_empty()) {
                        c["name"] = json!(n);
                    }
                    if let Some(cfg) = a["config"].as_object() {
                        let mut m = c["config"].as_object().cloned().unwrap_or_default();
                        m.extend(cfg.clone());
                        c["config"] = Value::Object(m);
                    }
                    if let Some(rc) = a.get("run_condition") {
                        match rc.as_str() {
                            Some(x) => c["run_condition"] = json!(x),
                            None => {
                                if let Some(o) = c.as_object_mut() {
                                    o.remove("run_condition");
                                }
                            }
                        }
                    }
                    c
                })
                .collect())
        },
        &strings(a, "inputs"),
    )
    .await
    .map_err(err)?;
    if !spec["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["key"] == key)
    {
        return Err(format!("No step {key}"));
    }
    Ok(json!({ "updated": key }))
}

async fn remove_step(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let key = s(a, "key")?;
    let spec = B::edit_steps(
        ctx.db,
        id,
        |cols| Ok(cols.into_iter().filter(|c| c["key"] != key).collect()),
        &[],
    )
    .await
    .map_err(err)?;
    Ok(json!({ "steps": keys(&spec) }))
}

async fn move_step(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let key = s(a, "key")?;
    let to = a["to"].as_u64().ok_or("Missing or bad input: to")? as usize;
    let spec = B::edit_steps(
        ctx.db,
        id,
        |mut cols| {
            let Some(i) = cols.iter().position(|c| c["key"] == key) else {
                return Err(P::Error::Say(format!("No step {key}")));
            };
            let step = cols.remove(i);
            cols.insert(to.min(cols.len()), step);
            Ok(cols)
        },
        &[],
    )
    .await
    .map_err(err)?;
    Ok(json!({ "steps": keys(&spec) }))
}

async fn set_trigger(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let kind = s(a, "type")?;
    if !["manual", "schedule", "webhook", "csv", "segment"].contains(&kind) {
        return Err("Missing or bad input: type".into());
    }
    let mut t = Map::new();
    t.insert("type".into(), json!(kind));
    for k in ["every", "only_new"] {
        if let Some(v) = a.get(k).filter(|v| !v.is_null()) {
            t.insert(k.into(), v.clone());
        }
    }
    P::update_play(ctx.db, id, None, Some(&Value::Object(t)), None)
        .await
        .map_err(err)?;
    if let Some(seg) = opt(a, "segment") {
        let mut m = Map::new();
        m.insert("segment".into(), json!(seg));
        P::set_inputs(ctx.db, id, m).await.map_err(err)?;
    }
    let p = P::get_play(ctx.db, id).await.map_err(err)?;
    Ok(json!({ "trigger": P::trigger_label(&p["trigger"], p["template"].as_str()) }))
}

async fn set_source(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let kind = s(a, "type")?;
    let (_, mut spec) = B::draft_spec(ctx.db, id).await.map_err(err)?;
    spec["source"] = match kind {
        "search" => {
            let limit = a["limit"].as_f64().unwrap_or(25.);
            if limit > 1000. {
                return Err("Missing or bad input: limit".into());
            }
            let search = if a["search"].is_object() {
                a["search"].clone()
            } else {
                json!({})
            };
            let limit = if limit.fract() == 0. {
                json!(limit as i64)
            } else {
                json!(limit)
            };
            json!({ "type": "search", "search": search, "limit": limit })
        }
        "input" => json!({ "type": "input" }),
        _ => return Err("Missing or bad input: type".into()),
    };
    B::save_spec(ctx.db, id, &spec, &[]).await.map_err(err)?;
    Ok(json!({ "source": kind }))
}

async fn set_destinations(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let ds = a["destinations"]
        .as_array()
        .ok_or("Missing or bad input: destinations")?;
    if ds.iter().any(|d| {
        !["sequencer", "slack", "crm", "webhook"].contains(&d["type"].as_str().unwrap_or(""))
            || !d["label"].is_string()
    }) {
        return Err("Missing or bad input: destinations".into());
    }
    let (_, mut spec) = B::draft_spec(ctx.db, id).await.map_err(err)?;
    spec["destinations"] = Value::Array(ds.clone());
    B::save_spec(ctx.db, id, &spec, &[]).await.map_err(err)?;
    Ok(json!({ "destinations": ds.len() }))
}

async fn estimate_play(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    let p = own(ctx, id).await?;
    let n = match a["rows"].as_i64().filter(|n| *n > 0) {
        Some(n) => n,
        None if gtm_engine::template::is_truthy(&p["trigger"]["segment_id"]) => {
            let kind = p["spec"]["entity"].as_str().unwrap_or("company");
            gtm_areas::plays::audiences::list_records(ctx.db, &ctx.workspace_id, kind, &[], 1)
                .await
                .map_err(|e| crate::engine_err(e.into()))?
                .total
        }
        None => p["spec"]["source"]["limit"]
            .as_f64()
            .map_or(25, |l| l as i64),
    };
    estimate(
        p["spec"]["columns"]
            .as_array()
            .map_or(&[][..], Vec::as_slice),
        n,
    )
}

/// A play run (test or live), with its cost: in credits for a builder, in dollars for everyone else (Node `playRun`).
/// None when it isn't this workspace's.
pub(crate) async fn play_run(ctx: &Ctx<'_>, run: &str) -> Result<Option<Value>, String> {
    if uuid::Uuid::parse_str(run).is_err() {
        return Ok(None);
    }
    let Ok(r) = own_run(ctx, run).await else {
        return Ok(None);
    };
    let c = match r["table_id"].as_str() {
        Some(t) => Some(
            credits::run_credits(ctx.db, t, credit())
                .await
                .map_err(crate::engine_err)?,
        ),
        None => None,
    };
    let g = |k: &str| c.as_ref().map_or(json!(0), |c| c[k].clone());
    let mut base = json!({ "run_id": r["id"], "play_id": r["play_id"], "status": r["status"], "test": r["test"], "version": r["version"],
        "records": r["records_in"], "summary": r["summary"], "table_id": r["table_id"],
        "url": crate::app_link(&format!("/outbound/plays/{}", r["play_id"].as_str().unwrap_or(""))) });
    if ctx.builder {
        base["credits_total"] = g("credits_total");
        base["credits_per_row"] = g("credits_per_row");
        base["credits_by_step"] = c.as_ref().map_or(json!([]), |c| c["steps"].clone());
    } else {
        let usd = credit().to_usd(g("credits_total").as_f64().unwrap_or(0.));
        base["cost_usd"] = json!((usd * 100.).round() / 100.);
    }
    Ok(Some(base))
}

async fn get_play_run(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "run_id")?;
    play_run(ctx, id)
        .await?
        .ok_or_else(|| format!("No play run with id \"{id}\" · describe_play lists a play's runs"))
}

async fn list_runs(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let runs = P::play_runs(ctx.db, id).await.map_err(err)?;
    Ok(runs.iter().take(20).map(|r| json!({ "run_id": r["id"], "test": r["test"], "version": r["version"], "status": r["status"], "records": r["records_in"], "at": r["created_at"] })).collect())
}

async fn trace_record(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let r = own_run(ctx, s(a, "run_id")?).await?;
    let table = r["table_id"].as_str().ok_or("No such row")?.to_owned();
    let row: Option<String> = match &a["row"] {
        Value::Number(n) => sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position offset $2 limit 1")
            .bind(&table)
            .bind(n.as_i64().unwrap_or(0) - 1)
            .fetch_optional(ctx.db)
            .await
            .map_err(|e| crate::engine_err(e.into()))?,
        Value::String(s) => Some(s.clone()),
        _ => return Err("Missing or bad input: row".into()),
    };
    let row = row.ok_or("No such row")?;
    let costs: Vec<(String, f64)> = sqlx::query_as("select col.name, coalesce(c.cost_usd, 0)::float8 from cells c join columns col on col.id = c.column_id where c.row_id::text = $1")
        .bind(&row)
        .fetch_all(ctx.db)
        .await
        .map_err(|e| crate::engine_err(e.into()))?;
    let mut t = P::trace_row(ctx.db, &table, &row).await.map_err(err)?;
    if let Some(steps) = t["steps"].as_array_mut() {
        for s in steps {
            let usd = costs
                .iter()
                .find(|c| s["step"] == c.0.as_str())
                .map_or(0., |c| c.1);
            s["credits"] = json!(credit().to_credits(usd));
        }
    }
    Ok(t)
}

async fn publish(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let p = P::publish_play(ctx.db, id, Some(s(a, "version_name")?))
        .await
        .map_err(err)?;
    Ok(json!({ "status": p["status"], "version": p["version"] }))
}

async fn run_play(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let rows = a["rows"].as_array().cloned();
    if rows.as_ref().is_some_and(|r| r.len() > 5000) {
        return Err("Missing or bad input: rows".into());
    }
    let trigger = if rows.is_some() { "csv" } else { "manual" };
    P::start_run(ctx.db, id, false, trigger, rows)
        .await
        .map_err(err)
}

async fn save_step(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let p = own(ctx, s(a, "play_id")?).await?;
    let key = s(a, "key")?;
    let step = p["spec"]["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["key"] == key)
        .ok_or_else(|| format!("No step {key}"))?;
    let by = operator_id(ctx).await;
    B::save_function(
        ctx.db,
        s(a, "name")?,
        opt(a, "description"),
        step,
        by.as_deref(),
    )
    .await
    .map_err(err)
}

/// The operator building from Claude Code: the one whose key is this MCP server's OPERATOR_KEY (only its hash is
/// stored). None when there isn't one (a local build with no key).
async fn operator_id(ctx: &Ctx<'_>) -> Option<String> {
    let key = std::env::var("OPERATOR_KEY")
        .ok()
        .filter(|k| !k.is_empty())?;
    if !ctx.builder {
        return None;
    }
    sqlx::query_scalar("select id::text from operators where key_hash = encode(sha256(convert_to($1, 'UTF8')), 'hex')")
        .bind(key)
        .fetch_optional(ctx.db)
        .await
        .ok()
        .flatten()
}

async fn use_function(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let mut step = B::get_function(ctx.db, s(a, "function_id")?)
        .await
        .map_err(err)?;
    step["key"] = json!(s(a, "key")?);
    let after = opt(a, "after");
    let spec = B::edit_steps(
        ctx.db,
        id,
        |mut cols| {
            let i = insert_at(&cols, after);
            cols.insert(i, step);
            Ok(cols)
        },
        &[],
    )
    .await
    .map_err(err)?;
    Ok(json!({ "steps": keys(&spec) }))
}

async fn export_play(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    B::export_play(ctx.db, id).await.map_err(err)
}

async fn export_run(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let r = own_run(ctx, s(a, "run_id")?).await?;
    let format = opt(a, "format").unwrap_or("csv");
    if !["csv", "json"].contains(&format) {
        return Err("Missing or bad input: format".into());
    }
    let content = B::export_rows(ctx.db, r["table_id"].as_str().unwrap_or(""), format)
        .await
        .map_err(err)?;
    Ok(json!({ "format": format, "content": content }))
}

async fn export_audience(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let kind = s(a, "kind")?;
    if !["company", "person"].contains(&kind) {
        return Err("Missing or bad input: kind".into());
    }
    Ok(
        json!({ "format": "csv", "content": B::export_audience(ctx.db, &ctx.workspace_id, kind).await.map_err(err)? }),
    )
}
