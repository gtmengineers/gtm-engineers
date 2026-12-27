use crate::{ColumnRecord, Result, bad, id, tables};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub async fn estimate_run(
    db: &PgPool,
    table: &str,
    keys: &[String],
    row_count: Option<i64>,
) -> Result<Value> {
    let n = match row_count {
        Some(n) => n,
        None => {
            sqlx::query_scalar("select count(*) from rows where table_id=$1")
                .bind(id(table)?)
                .fetch_one(db)
                .await?
        }
    };
    let cols = tables::get_columns(db, table).await?;
    Ok(json!({"rows":n,"est_managed_usd":estimate(&cols,keys,n)?}))
}
fn estimate(cols: &[ColumnRecord], keys: &[String], n: i64) -> Result<f64> {
    let mut usd = 0.;
    for c in cols.iter().filter(|c| keys.contains(&c.key)) {
        let ops = if c.kind == "enrichment" {
            vec![&c.config["op"]]
        } else if c.kind == "waterfall" {
            c.config["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| &s["op"])
                .chain(c.config.get("verify").map(|v| &v["op"]))
                .collect()
        } else {
            vec![]
        };
        for op in ops {
            usd += crate::registry::get_operation(op.as_str().unwrap_or(""))?
                .usd_for(&c.config["input"])
                .min(c.config["max_cost_usd"].as_f64().unwrap_or(f64::INFINITY))
                * n as f64;
        }
    }
    Ok((usd * 100. + 0.5).floor() / 100.)
}
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedRun {
    pub run_id: Uuid,
    pub total: i32,
}
pub async fn create_run(
    db: &PgPool,
    table: &str,
    keys: &[String],
    actor: &str,
    row_ids: Option<&[Uuid]>,
    only_missing: bool,
) -> Result<CreatedRun> {
    let tid = id(table)?;
    let mut tx = db.begin().await?;
    sqlx::query("select id from tables where id=$1 for update")
        .bind(tid)
        .fetch_one(&mut *tx)
        .await?;
    let cols = sqlx::query("select * from columns where table_id=$1 order by position limit 10000")
        .bind(tid)
        .fetch_all(&mut *tx)
        .await?
        .iter()
        .map(ColumnRecord::read)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let unknown = keys
        .iter()
        .filter(|k| !cols.iter().any(|c| &c.key == *k))
        .cloned()
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        return Err(bad(format!("Unknown columns: {}", unknown.join(", "))));
    }
    let runnable = cols
        .iter()
        .filter(|c| c.kind != "input" && keys.contains(&c.key))
        .collect::<Vec<_>>();
    if runnable.is_empty() {
        return Err(bad(
            "Nothing to run yet: these columns came with your rows. To look values up, use Add column",
        ));
    }
    let cids = runnable.iter().map(|c| c.id).collect::<Vec<_>>();
    let rows:Vec<Uuid>=sqlx::query_scalar("select r.id from rows r where table_id=$1 and ($2::uuid[] is null or r.id=any($2)) and (not $3 or (select count(*) from cells c where c.row_id=r.id and c.column_id=any($4) and c.status='done')<cardinality($4)) order by position limit 1000000")
        .bind(tid).bind(row_ids.filter(|r|!r.is_empty())).bind(only_missing).bind(&cids).fetch_all(&mut *tx).await?;
    if rows.is_empty() {
        return Err(bad(if only_missing {
            "Nothing missing: every row already has a value"
        } else {
            "Table has no rows"
        }));
    }
    let pairs:Vec<(Uuid,Uuid)>=sqlx::query_as("select r,c from unnest($1::uuid[]) x(r) cross join unnest($2::uuid[]) y(c) where not exists(select 1 from cells where row_id=r and column_id=c and locked)")
        .bind(&rows).bind(&cids).fetch_all(&mut *tx).await?;
    if pairs.is_empty() {
        return Err(bad("Those cells are locked"));
    }
    let run_keys = runnable.iter().map(|c| c.key.clone()).collect::<Vec<_>>();
    let total = i32::try_from(pairs.len()).map_err(|_| bad("Too many cells"))?;
    // The run keeps the job that started it (its cells spend for that job and its plans) and the most it was priced
    // at, which its cells reserve from before they run.
    let est = estimate(&cols, &run_keys, rows.len() as i64)?;
    let mut max = 0.;
    for c in &runnable {
        max += crate::credits::step_usd_per_row(&c.kind, &c.config)? * rows.len() as f64;
    }
    // And the budget it was told to pay from (a schedule's, a trigger's, an API key's), while there is such a budget.
    let run:Uuid=sqlx::query_scalar("insert into runs(table_id,column_keys,triggered_by,total,est_cost_usd,owner_job,max_usd,budget_id) values($1,$2,$3,$4,$5,$6,case when $7::float8>0 then $7::float8 end,(select id from spend_budgets where id=$8)) returning id")
        .bind(tid).bind(&run_keys).bind(actor).bind(total).bind(est).bind(crate::ledger::current_job()).bind(max).bind(crate::budgets::payer().map(|p|p.budget_id)).fetch_one(&mut *tx).await?;
    sqlx::query("insert into cells(row_id,column_id,table_id,status) select r,c,$1,'queued' from unnest($2::uuid[],$3::uuid[]) x(r,c) on conflict(row_id,column_id) do update set prev_status=cells.status,status='queued',error=null,updated_at=now()")
        .bind(tid).bind(pairs.iter().map(|p|p.0).collect::<Vec<_>>()).bind(pairs.iter().map(|p|p.1).collect::<Vec<_>>()).execute(&mut *tx).await?;
    let jobs = pairs
        .iter()
        .filter(|p| {
            runnable
                .iter()
                .any(|c| c.id == p.1 && !c.depends_on.iter().any(|d| run_keys.contains(d)))
        })
        .map(|p| {
            crate::CellJob {
                run_id: run,
                row_id: p.0,
                column_id: p.1,
            }
            .job()
        })
        .collect::<Vec<_>>();
    tx.commit().await?;
    gtm_jobs::route::enqueue_many(db, jobs).await?;
    Ok(CreatedRun { run_id: run, total })
}
pub async fn get_run(db: &PgPool, run: &str) -> Result<Value> {
    let r = sqlx::query("select * from runs where id=$1")
        .bind(id(run)?)
        .fetch_one(db)
        .await?;
    let tid: Uuid = r.try_get("table_id")?;
    let keys: Vec<String> = r.try_get("column_keys")?;
    let statuses:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('key',col.key,'status',c.status,'n',count(*)) from cells c join columns col on col.id=c.column_id where c.table_id=$1 and col.key=any($2) group by col.key,c.status order by col.key").bind(tid).bind(&keys).fetch_all(db).await?;
    let errors:Vec<Value>=sqlx::query_scalar("select jsonb_build_object('key',col.key,'error',c.error,'n',count(*)) from cells c join columns col on col.id=c.column_id where c.table_id=$1 and c.status='error' and col.key=any($2) group by col.key,c.error order by count(*) desc limit 10").bind(tid).bind(keys).fetch_all(db).await?;
    Ok(
        json!({"id":run,"status":r.try_get::<String,_>("status")?,"done":r.try_get::<i32,_>("done")?,"total":r.try_get::<i32,_>("total")?,"by_column":statuses,"errors":errors}),
    )
}
/// Two statements, each on its own (as Node): one transaction holding the run while it waits for the cells deadlocks
/// with a worker that holds a cell while it adds to the run's count.
pub async fn cancel_run(db: &PgPool, run: &str) -> Result<()> {
    let r=sqlx::query("update runs set status='cancelled',finished_at=now() where id=$1 returning table_id,column_keys").bind(id(run)?).fetch_one(db).await?;
    sqlx::query("update cells c set status='empty' from columns col where col.id=c.column_id and c.table_id=$1 and col.key=any($2) and c.status='queued'").bind(r.try_get::<Uuid,_>("table_id")?).bind(r.try_get::<Vec<String>,_>("column_keys")?).execute(db).await?;
    Ok(())
}
pub async fn runnable_keys(db: &PgPool, table: &str) -> Result<Vec<String>> {
    Ok(tables::get_columns(db, table)
        .await?
        .into_iter()
        .filter(|c| c.kind != "input")
        .map(|c| c.key)
        .collect())
}

/// Cells left running or queued for `mins` minutes (their worker stopped): queued again on their run when it's still
/// going, else marked as stopped. Node `requeueStuck` (pipeline/engine/runs.ts), from the worker's minute. Returns how
/// many it found.
pub async fn requeue_stuck(db: &PgPool, mins: i32) -> Result<usize> {
    let stuck: Vec<(Uuid, Uuid, Uuid, String)> = sqlx::query_as(
        "select c.row_id, c.column_id, c.table_id, col.key from cells c join columns col on col.id = c.column_id
          where c.status in ('running', 'queued') and c.updated_at < now() - make_interval(mins => $1)
            -- Held after a restore (areas' restored.rs): the person says first whether it ran already.
            and not exists (select 1 from pipeline.job_queue q where q.task = 'run_cell' and q.run_at >= '2900-01-01' and q.payload->>'rowId' = c.row_id::text)
          limit 500",
    )
    .bind(mins)
    .fetch_all(db)
    .await?;
    let mut jobs = vec![];
    for (row, col, table, key) in &stuck {
        let run: Option<Uuid> = sqlx::query_scalar("select id from runs where table_id = $1 and status = 'running' and $2 = any(column_keys) order by created_at desc limit 1")
            .bind(table)
            .bind(key)
            .fetch_optional(db)
            .await?;
        if let Some(run) = run {
            jobs.push(
                crate::CellJob {
                    run_id: run,
                    row_id: *row,
                    column_id: *col,
                }
                .job(),
            );
            sqlx::query("update cells set status = 'queued', updated_at = now() where row_id = $1 and column_id = $2")
                .bind(row)
                .bind(col)
                .execute(db)
                .await?;
        } else {
            sqlx::query("update cells set status = 'error', error = 'Stopped before it finished: run it again', updated_at = now() where row_id = $1 and column_id = $2")
                .bind(row)
                .bind(col)
                .execute(db)
                .await?;
        }
    }
    if !jobs.is_empty() {
        gtm_jobs::route::enqueue_many(db, jobs).await?;
    }
    Ok(stuck.len())
}
