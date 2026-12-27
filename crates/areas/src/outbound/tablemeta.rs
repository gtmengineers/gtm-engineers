//! Table housekeeping (Node `pipeline/outbound/tablemeta.ts` and `sandbox.ts`): run history, stopping one column,
//! table settings, workbooks and their tabs, column widths and order, row order, a column's values; and the sandbox
//! (try column changes on a copy with a few rows, then apply or discard).

use super::tbl::{cfu, cols, cut, jnum, js_string, num, s, truthy, ts};
use super::{Result, say};
use serde_json::{Value, json};
use sqlx::PgPool;

fn trim(x: &str) -> &str {
    crate::toolkit::js::trim(x)
}

/// The table's runs, newest first: when, which columns, how far, who started it, and what it cost.
pub async fn run_history(db: &PgPool, table: &str, limit: i64) -> Result<Vec<Value>> {
    let names: Vec<(String, String)> = cols(db, table)
        .await?
        .into_iter()
        .map(|c| (c.key, c.name))
        .collect();
    let runs: Vec<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('id', r.id, 'status', r.status, 'total', r.total, 'done', r.done, 'column_keys', r.column_keys, 'triggered_by', r.triggered_by, 'at', {}, 'finished_at', {},
        'usd', (select coalesce(sum(p.cost_usd), 0)::float8 from provider_calls p where p.run_id = r.id)) from runs r where r.table_id::text = $1 order by r.created_at desc limit $2", ts("r.created_at"), ts("r.finished_at")))
        .bind(table).bind(limit.min(200)).fetch_all(db).await?;
    Ok(runs
        .into_iter()
        .map(|r| {
            let by = s(&r["triggered_by"]);
            let label = match by.as_str() {
                "ui" => "You",
                "agent" => "Assistant",
                "mcp" => "Claude Code",
                "api" => "API",
                "auto" => "Auto-run",
                "refresh" => "Schedule",
                "test" => "Test",
                "play" => "Play",
                o => o,
            };
            let columns: Vec<String> = r["column_keys"].as_array().into_iter().flatten().map(|k| {
                let k = s(k);
                names.iter().find(|n| n.0 == k).map_or(k, |n| n.1.clone())
            }).collect();
            let usd = r["usd"].as_f64().unwrap_or(0.);
            json!({ "id": r["id"], "status": r["status"], "total": r["total"], "done": r["done"], "at": r["at"], "finished_at": r["finished_at"],
                "columns": columns, "by": label, "credits": if usd > 0. { jnum(cfu(usd)) } else { json!(0) } })
        })
        .collect())
}

/// Stop one column: its queued cells go back to what they were (found values stay); runs shrink to match.
pub async fn stop_column(db: &PgPool, table: &str, key: &str) -> Result<Value> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return say("That column is gone");
    };
    let n = sqlx::query("update cells set status = case when prev_status in ('done', 'no_result', 'error', 'skipped') then prev_status else 'empty' end where column_id = $1 and status = 'queued'")
        .bind(col.id).execute(db).await?.rows_affected() as i64;
    let mut left = n;
    let runs: Vec<(uuid::Uuid, Vec<String>, i64, i64)> = sqlx::query_as("select id, column_keys, total::int8, done::int8 from runs where table_id::text = $1 and status = 'running' and $2 = any(column_keys) order by created_at desc")
        .bind(table).bind(key).fetch_all(db).await?;
    for (id, keys, total, done) in runs {
        if keys.len() == 1 {
            sqlx::query("update runs set status = 'cancelled', finished_at = now() where id = $1")
                .bind(id)
                .execute(db)
                .await?;
            continue;
        }
        let take = left.min((total - done).max(0));
        left -= take;
        sqlx::query("update runs set total = total - $2, status = case when done >= total - $2 then 'done' else status end, finished_at = case when done >= total - $2 then now() else finished_at end where id = $1")
            .bind(id).bind(take as i32).execute(db).await?;
    }
    Ok(json!({ "stopped": n }))
}

/// Table settings: name, description, run new rows on their own, skip duplicates on a column, workbook.
pub async fn table_settings(db: &PgPool, table: &str) -> Result<Value> {
    let (name, brief, workbook): (String, Option<Value>, Option<String>) =
        sqlx::query_as("select name, brief, workbook from tables where id::text = $1")
            .bind(table)
            .fetch_one(db)
            .await?;
    let b = brief.unwrap_or(Value::Null);
    let or = |v: &Value| if v.is_null() { json!("") } else { v.clone() };
    Ok(
        json!({ "name": name, "description": or(&b["description"]), "auto_run": truthy(&b["auto_run"]), "dedupe_key": or(&b["dedupe_key"]), "workbook": workbook.unwrap_or_default() }),
    )
}
pub async fn save_table_settings(db: &PgPool, table: &str, st: &Value) -> Result<Value> {
    let has = |k: &str| st.get(k).is_some();
    if has("name") {
        let n = cut(trim(&js_string(&st["name"])), 120);
        if n.is_empty() {
            return say("Give the table a name");
        }
        sqlx::query("update tables set name = $2 where id::text = $1")
            .bind(table)
            .bind(&n)
            .execute(db)
            .await?;
    }
    if has("description") {
        sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{description}', to_jsonb($2::text)) where id::text = $1")
            .bind(table).bind(cut(&js_string(&st["description"]), 2000)).execute(db).await?;
    }
    if has("dedupe_key") {
        let k = s(&st["dedupe_key"]);
        if !k.is_empty() && !cols(db, table).await?.iter().any(|c| c.key == k) {
            return say("That column is gone");
        }
        if k.is_empty() {
            sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) - 'dedupe_key' where id::text = $1").bind(table).execute(db).await?;
        } else {
            sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{dedupe_key}', to_jsonb($2::text)) where id::text = $1").bind(table).bind(&k).execute(db).await?;
        }
    }
    if has("workbook") {
        let w = cut(trim(&s(&st["workbook"])), 80);
        sqlx::query("update tables set workbook = $2 where id::text = $1")
            .bind(table)
            .bind(if w.is_empty() { None } else { Some(w) })
            .execute(db)
            .await?;
    }
    if has("auto_run") {
        super::columns::set_table_auto_run(db, table, truthy(&st["auto_run"])).await?;
    }
    table_settings(db, table).await
}

/// Workbooks: the workspace's named groups of tables, each with an overview.
pub async fn workbooks(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('name', name, 'tables', tables, 'rows', rows, 'last_run', {}, 'schedules', schedules) from (select t.workbook as name, count(*)::int as tables,
      sum((select count(*) from rows r where r.table_id = t.id and r.archived_at is null))::int as rows,
      max((select max(created_at) from runs u where u.table_id = t.id)) as last_run,
      sum(case when (t.brief->'schedule'->>'days')::int > 0 then 1 else 0 end + (select count(*) from columns c where c.table_id = t.id and (c.config->>'refresh_days')::int > 0))::int as schedules
      from tables t where t.workspace_id::text = $1 and t.workbook is not null and t.deleted_at is null and t.play_run_id is null group by t.workbook order by t.workbook) x", ts("last_run")))
        .bind(ws).fetch_all(db).await?)
}

/// Column widths dragged in the grid: kept on the table so everyone sees the same layout.
pub async fn set_column_width(
    db: &PgPool,
    table: &str,
    key: &str,
    width: Option<f64>,
) -> Result<Value> {
    let w = width.map(|w| ((w + 0.5).floor()).clamp(60., 900.));
    let w = w.filter(|w| !w.is_nan()).map(jnum).unwrap_or(Value::Null);
    sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{col_widths}', coalesce(brief->'col_widths', '{}'::jsonb) || jsonb_build_object($2::text, $3::jsonb)) where id::text = $1")
        .bind(table).bind(key).bind(&w).execute(db).await?;
    Ok(json!({ "key": key, "width": w }))
}

/// Drag a column to a new place: lands before `before` (a column key), or at the end.
pub async fn move_column(
    db: &PgPool,
    table: &str,
    key: &str,
    before: Option<&str>,
) -> Result<Value> {
    let all = cols(db, table).await?;
    let Some(moving) = all.iter().find(|c| c.key == key).cloned() else {
        return say("No such column");
    };
    let mut rest: Vec<_> = all.into_iter().filter(|c| c.key != key).collect();
    let at = before
        .and_then(|b| rest.iter().position(|c| c.key == b))
        .unwrap_or(rest.len());
    rest.insert(at, moving);
    for (i, c) in rest.iter().enumerate() {
        if c.position != i as i32 {
            sqlx::query("update columns set position = $2 where id = $1")
                .bind(c.id)
                .bind(i as i32)
                .execute(db)
                .await?;
        }
    }
    Ok(json!({ "order": rest.iter().map(|c| c.key.clone()).collect::<Vec<_>>() }))
}
/// Put a column right after another.
pub async fn move_column_after(db: &PgPool, table: &str, key: &str, after: &str) -> Result<Value> {
    let all = cols(db, table).await?;
    let i = all.iter().position(|c| c.key == after).map_or(0, |i| i + 1);
    let next = all
        .iter()
        .skip(i)
        .find(|c| c.key != key)
        .map(|c| c.key.clone());
    move_column(db, table, key, next.as_deref()).await
}

/// Drag a row to a new place: lands before `before` (a row id), or at the end.
pub async fn move_row(db: &PgPool, table: &str, row: &str, before: Option<&str>) -> Result<Value> {
    let pos = |id: String| async move {
        sqlx::query_scalar::<_, i64>(
            "select position::int8 from rows where id::text = $1 and table_id::text = $2",
        )
        .bind(id)
        .bind(table)
        .fetch_optional(db)
        .await
    };
    if pos(row.into()).await?.is_none() {
        return say("No such row");
    }
    let Some(before) = before else {
        sqlx::query("update rows set position = (select coalesce(max(position), 0) + 1 from rows where table_id::text = $1) where id::text = $2").bind(table).bind(row).execute(db).await?;
        return Ok(json!({ "ok": true }));
    };
    let Some(b) = pos(before.into()).await? else {
        return say("No such row");
    };
    sqlx::query("update rows set position = position + 1 where table_id::text = $1 and position >= $2 and id::text <> $3").bind(table).bind(b).bind(row).execute(db).await?;
    sqlx::query("update rows set position = $2 where id::text = $1")
        .bind(row)
        .bind(b)
        .execute(db)
        .await?;
    Ok(json!({ "ok": true }))
}

/// Auto-run › Keep existing results.
pub async fn set_keep_results(db: &PgPool, table: &str, on: bool) -> Result<Value> {
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || jsonb_build_object('keep_results', $2::boolean) where id::text = $1").bind(table).bind(on).execute(db).await?;
    Ok(json!({ "keep_results": on }))
}

/// The workbook's tables, for the bottom tabs.
pub async fn workbook_tabs(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let wb: Option<Option<String>> =
        sqlx::query_scalar("select workbook from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    let Some(wb) = wb.flatten().filter(|w| !w.is_empty()) else {
        return Ok(json!({ "workbook": null, "tables": [] }));
    };
    let tables: Vec<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('id', t.id, 'name', t.name, 'rows', (select count(*) from rows r where r.table_id = t.id and r.archived_at is null)::int, 'last_run', {})
        from tables t where t.workspace_id::text = $1 and t.workbook = $2 and t.deleted_at is null and t.play_run_id is null order by coalesce((t.brief->>'tab_pos')::int, 9999), t.created_at", ts("(select max(created_at) from runs u where u.table_id = t.id)")))
        .bind(ws).bind(&wb).fetch_all(db).await?;
    Ok(json!({ "workbook": wb, "tables": tables }))
}

/// "+ Add" in the tabs: a new blank table in the same workbook (or a new workbook named after this table).
pub async fn add_sheet(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let src: Option<(String, Option<String>, Option<String>)> =
        sqlx::query_as("select name, workbook, brief->>'kind' from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    let (name, workbook, kind) = src.unwrap_or_default();
    let wb = workbook
        .clone()
        .filter(|w| !w.is_empty())
        .or(Some(name).filter(|n| !n.is_empty()))
        .unwrap_or_else(|| "Workbook".into());
    if workbook.as_deref().is_none_or(str::is_empty) {
        sqlx::query("update tables set workbook = $2 where id::text = $1")
            .bind(table)
            .bind(&wb)
            .execute(db)
            .await?;
    }
    let n: i64 = sqlx::query_scalar("select count(*) from tables where workspace_id::text = $1 and workbook = $2 and deleted_at is null").bind(ws).bind(&wb).fetch_one(db).await?;
    let kind = kind
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| "company".into());
    let id = gtm_engine::tables::create_table(db, ws, &format!("Sheet {}", n + 1), &kind).await?;
    sqlx::query("update tables set workbook = $2 where id = $1")
        .bind(id)
        .bind(&wb)
        .execute(db)
        .await?;
    Ok(json!({ "id": id }))
}

/// Drag a tab to a new place.
pub async fn move_tab(db: &PgPool, ws: &str, ids: &[String]) -> Result<Value> {
    for (i, id) in ids.iter().enumerate() {
        sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || jsonb_build_object('tab_pos', $2::int) where id::text = $1 and workspace_id::text = $3")
            .bind(id).bind(i as i32).bind(ws).execute(db).await?;
    }
    Ok(json!({ "ok": true }))
}

/// A column's distinct values in one table (the filter's "is any of" list).
pub async fn column_values(db: &PgPool, table: &str, key: &str, search: &str) -> Result<Value> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return Ok(json!({ "values": [], "filled": 0, "distinct": 0 }));
    };
    let q = trim(search).to_lowercase();
    let base = "from cells c join rows r on r.id = c.row_id where c.column_id = $1 and c.status = 'done' and r.archived_at is null and trim(coalesce(c.value->>'display', '')) <> ''";
    let (filled, distinct): (i64, i64) = sqlx::query_as(&format!(
        "select count(*), count(distinct lower(trim(c.value->>'display'))) {base}"
    ))
    .bind(col.id)
    .fetch_one(db)
    .await?;
    let sql = format!(
        "select min(trim(c.value->>'display')), count(*) {base} and ($2 = '' or lower(c.value->>'display') like $3) group by lower(trim(c.value->>'display')) order by count(*) desc, min(trim(c.value->>'display')) limit 200"
    );
    let values: Vec<(String, i64)> = sqlx::query_as(&sql)
        .bind(col.id)
        .bind(&q)
        .bind(format!("%{q}%"))
        .fetch_all(db)
        .await?;
    Ok(
        json!({ "values": values.into_iter().map(|(v, n)| json!([v, n])).collect::<Vec<_>>(), "filled": filled, "distinct": distinct }),
    )
}

// ---- Sandbox ------------------------------------------------------------------------------------------------------------
fn strip(cfg: &Value) -> Value {
    let mut c = if cfg.is_object() {
        cfg.clone()
    } else {
        json!({})
    };
    if let Some(o) = c.as_object_mut() {
        o.remove("spawn");
    }
    c
}
async fn table_row(db: &PgPool, table: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar("select jsonb_build_object('name', name, 'workspace_id', workspace_id, 'entity_type', entity_type, 'brief', coalesce(brief, '{}'::jsonb)) from tables where id::text = $1")
        .bind(table).fetch_optional(db).await?)
}
async fn copy_rows(
    db: &PgPool,
    id: &str,
    rows: &[(uuid::Uuid, Value, Option<String>)],
) -> Result<()> {
    let mine: Vec<(String, uuid::Uuid)> = cols(db, id)
        .await?
        .into_iter()
        .map(|c| (c.key, c.id))
        .collect();
    let keys: Vec<String> = mine.iter().map(|m| m.0.clone()).collect();
    let ids: Vec<uuid::Uuid> = mine.iter().map(|m| m.1).collect();
    let mut tx = db.begin().await?;
    for (src, data, source) in rows {
        let nr: uuid::Uuid = sqlx::query_scalar(
            "insert into rows (table_id, source, data) values ($1::uuid, $2, $3) returning id",
        )
        .bind(id)
        .bind(source)
        .bind(data)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) select $1, m.new_id, $2::uuid, case when x.status in ('queued','running') then 'empty' else x.status end, x.value, x.column_version, x.payer from cells x join columns col on col.id = x.column_id join (select unnest($3::text[]) as key, unnest($4::uuid[]) as new_id) m on m.key = col.key where x.row_id = $5")
            .bind(nr).bind(id).bind(&keys).bind(&ids).bind(src).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn make_sandbox(
    db: &PgPool,
    ws: &str,
    table: &str,
    n: f64,
    random: bool,
) -> Result<Value> {
    let t = table_row(db, table)
        .await?
        .ok_or_else(|| super::Error::Say("Expected a row, got none".into()))?;
    if t["workspace_id"] != ws {
        return say("Unknown table");
    }
    if truthy(&t["brief"]["sandbox_of"]) {
        return say("This is already a sandbox");
    }
    let et = if t["entity_type"].is_null() {
        "company".into()
    } else {
        s(&t["entity_type"])
    };
    let id = gtm_engine::tables::create_table(db, ws, &format!("{} · sandbox", s(&t["name"])), &et)
        .await?
        .to_string();
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id::text = $1")
        .bind(&id).bind(json!({ "sandbox_of": table, "sandbox_rows": jnum(n), "sandbox_pick": if random { "random" } else { "first" } })).execute(db).await?;
    let have: Vec<String> = cols(db, &id).await?.into_iter().map(|c| c.key).collect();
    for c in cols(db, table).await? {
        if !have.contains(&c.key) {
            sqlx::query("insert into columns (table_id, key, name, kind, config, run_condition, depends_on, position, version) values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9)")
                .bind(&id).bind(&c.key).bind(&c.name).bind(&c.kind).bind(strip(&c.config)).bind(&c.run_condition).bind(&c.depends_on).bind(c.position).bind(c.version).execute(db).await?;
        }
    }
    let lim = if n.is_nan() {
        1
    } else {
        n.clamp(1., 50.) as i64
    };
    let rows: Vec<(uuid::Uuid, Value, Option<String>)> = sqlx::query_as(&format!("select id, data, source from rows where table_id::text = $1 and archived_at is null order by {} limit $2", if random { "random()" } else { "position" }))
        .bind(table).bind(lim).fetch_all(db).await?;
    copy_rows(db, &id, &rows).await?;
    let src: Vec<String> = rows.iter().map(|r| r.0.to_string()).collect();
    sqlx::query("update tables set brief = brief || jsonb_build_object('sandbox_src_ids', $2::jsonb) where id::text = $1").bind(&id).bind(json!(src)).execute(db).await?;
    Ok(json!({ "table_id": id, "rows": rows.len() }))
}
pub async fn add_test_data(
    db: &PgPool,
    ws: &str,
    sandbox: &str,
    n: f64,
    random: bool,
    row_ids: Option<Vec<String>>,
) -> Result<Value> {
    let t = table_row(db, sandbox)
        .await?
        .ok_or_else(|| super::Error::Say("Expected a row, got none".into()))?;
    if t["workspace_id"] != ws || !truthy(&t["brief"]["sandbox_of"]) {
        return say("Not a sandbox");
    }
    let of = s(&t["brief"]["sandbox_of"]);
    let have = super::tbl::strs(&t["brief"]["sandbox_src_ids"]);
    let rows: Vec<(uuid::Uuid, Value, Option<String>)> = match row_ids.filter(|r| !r.is_empty()) {
        Some(ids) => sqlx::query_as("select id, data, source from rows where table_id::text = $1 and id::text = any($2) and not (id::text = any($3))").bind(&of).bind(&ids).bind(&have).fetch_all(db).await?,
        None => {
            let lim = if n.is_nan() { 1 } else { n.clamp(1., 50.) as i64 };
            sqlx::query_as(&format!("select id, data, source from rows where table_id::text = $1 and archived_at is null and not (id::text = any($3)) order by {} limit $2", if random { "random()" } else { "position" }))
                .bind(&of).bind(lim).bind(&have).fetch_all(db).await?
        }
    };
    copy_rows(db, sandbox, &rows).await?;
    let mut all = have;
    all.extend(rows.iter().map(|r| r.0.to_string()));
    sqlx::query("update tables set brief = brief || jsonb_build_object('sandbox_src_ids', $2::jsonb) where id::text = $1").bind(sandbox).bind(json!(all)).execute(db).await?;
    Ok(json!({ "added": rows.len() }))
}
/// What Apply would do. The second value holds (to add, to change) column records.
pub async fn sandbox_diff(
    db: &PgPool,
    ws: &str,
    sandbox: &str,
) -> Result<(
    Value,
    Vec<gtm_engine::ColumnRecord>,
    Vec<gtm_engine::ColumnRecord>,
)> {
    let t = table_row(db, sandbox)
        .await?
        .ok_or_else(|| super::Error::Say("Expected a row, got none".into()))?;
    if t["workspace_id"] != ws || !truthy(&t["brief"]["sandbox_of"]) {
        return say("This isn't a sandbox");
    }
    let of = s(&t["brief"]["sandbox_of"]);
    let real = cols(db, &of).await?;
    let here = cols(db, sandbox).await?;
    let same = |a: &gtm_engine::ColumnRecord, b: &gtm_engine::ColumnRecord| {
        serde_json::to_string(&strip(&a.config)).ok()
            == serde_json::to_string(&strip(&b.config)).ok()
            && a.run_condition == b.run_condition
            && a.name == b.name
    };
    let add: Vec<_> = here
        .iter()
        .filter(|c| !real.iter().any(|r| r.key == c.key))
        .cloned()
        .collect();
    let change: Vec<_> = here
        .iter()
        .filter(|c| {
            c.kind != "input"
                && real
                    .iter()
                    .find(|r| r.key == c.key)
                    .is_some_and(|r| !same(c, r))
        })
        .cloned()
        .collect();
    let removed: Vec<String> = real
        .iter()
        .filter(|c| !here.iter().any(|h| h.key == c.key))
        .map(|c| c.name.clone())
        .collect();
    let name: String = sqlx::query_scalar("select name from tables where id::text = $1")
        .bind(&of)
        .fetch_one(db)
        .await?;
    let d = json!({ "of": of, "name": name, "add": add.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), "change": change.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), "removed": removed });
    Ok((d, add, change))
}
pub async fn apply_sandbox(db: &PgPool, ws: &str, sandbox: &str) -> Result<Value> {
    let (d, add, change) = sandbox_diff(db, ws, sandbox).await?;
    let of = s(&d["of"]);
    for c in &add {
        gtm_engine::tables::add_column(
            db,
            &of,
            &gtm_engine::tables::ColumnSpec {
                key: c.key.clone(),
                name: c.name.clone(),
                kind: c.kind.clone(),
                config: strip(&c.config),
                run_condition: c.run_condition.clone(),
            },
        )
        .await?;
    }
    for c in &change {
        gtm_engine::tables::update_column(db, &of, &c.key, &json!({ "name": c.name, "config": strip(&c.config), "run_condition": c.run_condition }), false).await?;
    }
    sqlx::query("delete from tables where id::text = $1")
        .bind(sandbox)
        .execute(db)
        .await?;
    Ok(
        json!({ "table_id": of, "added": add.len(), "changed": change.len(), "left": d["removed"].as_array().map_or(0, Vec::len) }),
    )
}
pub async fn discard_sandbox(db: &PgPool, ws: &str, sandbox: &str) -> Result<Value> {
    let t = table_row(db, sandbox)
        .await?
        .ok_or_else(|| super::Error::Say("Expected a row, got none".into()))?;
    if t["workspace_id"] != ws || !truthy(&t["brief"]["sandbox_of"]) {
        return say("This isn't a sandbox");
    }
    sqlx::query("delete from tables where id::text = $1")
        .bind(sandbox)
        .execute(db)
        .await?;
    Ok(json!({ "table_id": t["brief"]["sandbox_of"] }))
}
#[allow(dead_code)]
fn _n(v: &Value) -> f64 {
    num(v)
}
