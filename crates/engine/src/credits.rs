pub use crate::ledger::Credits;
use crate::{ColumnRecord, Result, id};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
pub const RESEARCH_USD: f64 = 0.005;
pub const JUDGE_USD: f64 = 0.0005;
pub fn step_usd_per_row(kind: &str, c: &Value) -> Result<f64> {
    let op = |v: &Value| crate::registry::get_operation(v.as_str().unwrap_or("")).map(|op| op.usd);
    Ok(match kind {
        "enrichment" => {
            crate::registry::get_operation(c["op"].as_str().unwrap_or(""))?.usd_for(&c["input"])
        }
        "waterfall" => {
            let mut n = 0.;
            if let Some(a) = c["steps"].as_array() {
                for s in a {
                    n += op(&s["op"])?
                }
            }
            if let Some(v) = c.get("verify") {
                n += op(&v["op"])?
            }
            n.min(c["max_cost_usd"].as_f64().unwrap_or(f64::INFINITY))
        }
        "research" => RESEARCH_USD,
        "judge" => JUDGE_USD,
        "branch" if c.get("ai").is_some() => JUDGE_USD,
        "lookup" => crate::lookups::lookup_estimate(c["endpoint"].as_str().unwrap_or("")),
        _ => 0.,
    })
}
pub fn estimate_steps(steps: &[ColumnRecord], rows: i64, c: Credits) -> Result<Value> {
    let mut per = vec![];
    let mut sum = 0.;
    for s in steps {
        let n = c.to_credits(step_usd_per_row(&s.kind, &s.config)?);
        sum += n;
        per.push(json!({"key":s.key,"name":s.name,"credits_per_row":n}))
    }
    let sum = (sum * 100. + 0.5).floor() / 100.;
    Ok(
        json!({"rows":rows,"steps":per,"credits_per_row":sum,"credits_total":(sum*rows as f64*100.+0.5).floor()/100.,"note":"At most. Rows skipped by a condition, cache hits, lookups that find nothing and your own keys cost nothing."}),
    )
}
pub async fn run_credits(db: &PgPool, table: &str, c: Credits) -> Result<Value> {
    let cols = crate::tables::get_columns(db, table).await?;
    let step=sqlx::query("select column_id,sum(cost_usd)::float8 as usd,count(*) filter(where cost_usd>0)::int as charged from cells where table_id=$1 group by column_id").bind(id(table)?).fetch_all(db).await?;
    let rows = sqlx::query(
        "select row_id,sum(cost_usd)::float8 as usd from cells where table_id=$1 group by row_id",
    )
    .bind(id(table)?)
    .fetch_all(db)
    .await?;
    let mut steps = vec![];
    let mut total = 0.;
    for col in cols.iter().filter(|col| col.kind != "input") {
        let s = step
            .iter()
            .find(|s| s.get::<uuid::Uuid, _>("column_id") == col.id);
        let n = c.to_credits(s.map_or(0., |r| r.get("usd")));
        total += n;
        steps.push(json!({"key":col.key,"name":col.name,"credits":n,"rows_charged":s.map_or(0,|r|r.get::<i32,_>("charged"))}));
    }
    let by_row: serde_json::Map<String, Value> = rows
        .iter()
        .map(|r| {
            (
                r.get::<uuid::Uuid, _>("row_id").to_string(),
                json!(c.to_credits(r.get("usd"))),
            )
        })
        .collect();
    Ok(
        json!({"credits_total":(total*100.+0.5).floor()/100.,"credits_per_row":if rows.is_empty(){0.}else{(total/rows.len()as f64*100.+0.5).floor()/100.},"steps":steps,"rows":by_row}),
    )
}
pub async fn charge(
    db: &PgPool,
    workspace: &str,
    usd: f64,
    operation: &str,
    c: Credits,
) -> Result<()> {
    if usd <= 0. {
        return Ok(());
    }
    let mut tx = db.begin().await?;
    charge_in(&mut tx, id(workspace)?, usd, operation, c).await?;
    tx.commit().await?;
    Ok(())
}
pub(crate) async fn charge_in(
    db: &mut sqlx::PgConnection,
    workspace: uuid::Uuid,
    usd: f64,
    operation: &str,
    c: Credits,
) -> Result<()> {
    if usd <= 0. {
        return Ok(());
    }
    sqlx::query("insert into provider_calls(workspace_id,operation,payer,cache_key,outcome,cost_usd) values($1,$2,'managed',$3,'hit',$4)").bind(workspace).bind(operation).bind(format!("charge:{operation}")).bind(usd).execute(&mut *db).await?;
    crate::ledger::record_engine_spend_in(db, workspace, usd, operation, c).await
}
