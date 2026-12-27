//! Who runs each background task during the move: `contracts/tasks.csv` (`task,owner,notes`) →
//! `pipeline.task_owner`. Moving a task between Node and Rust is a CSV edit plus `gtm-db tasks`.

use sqlx::PgPool;

pub fn parse(csv: &str) -> Result<Vec<(String, String)>, String> {
    csv.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut f = l.split(',');
            let task = f.next().unwrap_or_default().trim().to_owned();
            let owner = f.next().unwrap_or_default().trim().to_owned();
            if task.is_empty() || !matches!(owner.as_str(), "node" | "rust") {
                return Err(format!(
                    "tasks.csv: bad line {l:?} (owner must be node or rust)"
                ));
            }
            Ok((task, owner))
        })
        .collect()
}

/// Write the owners; tasks not in the file are removed. Returns how many tasks are listed.
pub async fn sync(
    db: &PgPool,
    csv: &str,
) -> Result<usize, Box<dyn std::error::Error + Send + Sync>> {
    let rows = parse(csv)?;
    let (tasks, owners): (Vec<String>, Vec<String>) = rows.iter().cloned().unzip();
    let mut tx = db.begin().await?;
    sqlx::query("delete from pipeline.task_owner where not (task = any($1))")
        .bind(&tasks)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into pipeline.task_owner (task, owner) select * from unnest($1::text[], $2::text[])
         on conflict (task) do update set owner = excluded.owner,
           changed_at = case when task_owner.owner = excluded.owner then task_owner.changed_at else now() end",
    )
    .bind(&tasks)
    .bind(&owners)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(rows.len())
}
