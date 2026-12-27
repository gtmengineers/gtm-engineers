//! Deterministic customer reports: no supplier or cost fields.
use crate::{Result, bad, id, runs, tables};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;
fn email(c: &crate::ColumnRecord) -> bool {
    c.kind == "waterfall"
        && c.config["steps"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s["op"] == "email.find"))
}
pub async fn sendable_rows(db: &PgPool, table: &str) -> Result<Vec<Uuid>> {
    let cols = tables::get_columns(db, table).await?;
    let emails = cols
        .iter()
        .filter(|c| {
            email(c)
                || (c.kind == "waterfall"
                    && c.config["steps"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|s| s["op"] == "email.guess")))
        })
        .map(|c| c.id)
        .collect::<Vec<_>>();
    let line = cols.iter().find(|c| c.kind == "ai").map(|c| c.id);
    Ok(sqlx::query_scalar("select r.id from rows r where r.table_id=$1 and exists(select 1 from cells e where e.row_id=r.id and e.column_id=any($2) and e.status='done') and ($3::uuid is null or exists(select 1 from cells l where l.row_id=r.id and l.column_id=$3 and l.status='done')) and not exists(select 1 from sends s where s.row_id=r.id) order by r.position limit 1000000").bind(id(table)?).bind(emails).bind(line).fetch_all(db).await?)
}
pub async fn build_report(db: &PgPool, table: &str) -> Result<Value> {
    let cols = tables::get_columns(db, table).await?;
    let counts:Vec<(String,String,i64)>=sqlx::query_as("select col.key,c.status,count(*) from cells c join columns col on col.id=c.column_id where c.table_id=$1 group by col.key,c.status").bind(id(table)?).fetch_all(db).await?;
    let by = |key: &str, status: &str| {
        counts
            .iter()
            .find(|r| r.0 == key && r.1 == status)
            .map_or(0, |r| r.2)
    };
    let any = |status: &str| {
        counts
            .iter()
            .filter(|r| r.1 == status)
            .map(|r| r.2)
            .sum::<i64>()
    };
    let total: i64 = sqlx::query_scalar("select count(*) from rows where table_id=$1")
        .bind(id(table)?)
        .fetch_one(db)
        .await?;
    let mut parts = vec![format!("{total} rows")];
    let mut actions = vec![];
    if let Some(fit) = cols.iter().find(|c| c.kind == "judge") {
        let (keep,unsure):(i64,i64)=sqlx::query_as("select count(*) filter(where value->'data'->>'verdict'='keep'),count(*) filter(where value->'data'->>'verdict'='unsure') from cells where column_id=$1").bind(fit.id).fetch_one(db).await?;
        parts.push(format!("{keep} fit"));
        if unsure > 0 {
            actions.push(json!({"id":"filter:unsure","label":format!("Look at the {unsure} unsure"),"client":true}));
        }
    }
    if let Some(c) = cols.iter().find(|c| email(c)) {
        parts.push(format!("{} emails found", by(&c.key, "done")));
        let missing = by(&c.key, "no_result");
        if missing > 0 {
            parts.push(format!("{missing} not found"));
            if !c.config["steps"]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s["op"] == "email.pattern"))
            {
                actions.push(json!({"id":format!("more_email:{}",c.key),"label":format!("Find the {missing} missing emails another way")}));
            }
        }
    }
    let n = any("on_hold");
    if n > 0 {
        parts.push(format!("{n} on hold"));
        actions.push(json!({"id":"resume","label":format!("Resume the {n} on hold")}));
    }
    let n = any("error");
    if n > 0 {
        parts.push(format!("{n} errors"));
        actions.push(json!({"id":"retry_errors","label":format!("Retry the {n} errors")}));
    }
    let n = sendable_rows(db, table).await?.len();
    if n > 0 {
        actions.push(json!({"id":"send","label":format!("Review and send {n} to your sending tool"),"client":true}));
    }
    Ok(json!({"text":parts.join(" · "),"actions":actions}))
}
pub async fn thread_for_table(db: &PgPool, table: &str) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar("select id from agent_threads where table_id=$1 or play_id=(select r.play_id from tables t join play_runs r on r.id=t.play_run_id where t.id=$1) order by (table_id=$1) desc,created_at desc limit 1").bind(id(table)?).fetch_optional(db).await?)
}
pub async fn table_running(db: &PgPool, table: &str) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "select exists(select 1 from runs where table_id=$1 and status='running')",
    )
    .bind(id(table)?)
    .fetch_one(db)
    .await?)
}
pub async fn post_report(db: &PgPool, run: &str, lines: Option<&[String]>) -> Result<()> {
    let tid: Uuid = sqlx::query_scalar("select table_id from runs where id=$1")
        .bind(id(run)?)
        .fetch_one(db)
        .await?;
    let table = tid.to_string();
    let Some(thread) = thread_for_table(db, &table).await? else {
        return Ok(());
    };
    let mut r = build_report(db, &table).await?;
    let test: Option<bool> = sqlx::query_scalar(
        "select r.test from tables t join play_runs r on r.id=t.play_run_id where t.id=$1",
    )
    .bind(tid)
    .fetch_optional(db)
    .await?;
    if test == Some(true) {
        r["actions"]
            .as_array_mut()
            .ok_or_else(|| bad("Invalid report actions"))?
            .push(json!({"id":"publish","label":"Looks right: publish this play","client":true}));
    }
    r["type"] = json!("report");
    r["lines"] = json!(lines.unwrap_or_default());
    r["table_id"] = json!(tid);
    r["test"] = json!(test.unwrap_or(false));
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("engine-report:{run}"))
        .execute(&mut *tx)
        .await?;
    r["run_id"] = json!(run);
    sqlx::query("insert into agent_messages(thread_id,role,content) select $1,'assistant',$2 where not exists(select 1 from agent_messages where thread_id=$1 and content @> $3)")
        .bind(thread).bind(json!([r])).bind(json!([{"type":"report","run_id":run}]))
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
pub async fn perform_action(db: &PgPool, table: &str, action: &str, actor: &str) -> Result<Value> {
    let cols = tables::get_columns(db, table).await?;
    let (mut keys, text) = if let Some(key) = action.strip_prefix("more_email:") {
        let c = cols
            .iter()
            .find(|c| c.key == key)
            .ok_or_else(|| bad("Unknown column"))?;
        // Append inside SQL; never restore an old copy of the column config.
        sqlx::query("update columns set config=jsonb_set(config,'{steps}',(config->'steps')||jsonb_build_array(jsonb_build_object('op','email.pattern','input',jsonb_build_object('full_name',config#>'{steps,0,input,full_name}','domain',config#>'{steps,0,input,domain}')))) where id=$1").bind(c.id).execute(db).await?;
        (
            vec![key.to_owned()],
            "Added a second way to find emails (the company's email pattern, then verified). Running it on the rows without one.",
        )
    } else if action == "resume" || action == "retry_errors" {
        let keys:Vec<String>=sqlx::query_scalar("select distinct col.key,col.position from cells c join columns col on col.id=c.column_id where c.table_id=$1 and c.status=$2 order by col.position limit 10000").bind(id(table)?).bind(if action=="resume"{"on_hold"}else{"error"}).fetch_all(db).await?;
        if keys.is_empty() {
            return Err(bad("Nothing to run"));
        }
        (
            keys,
            if action == "resume" {
                "Running the cells that were on hold."
            } else {
                "Retrying the cells that failed."
            },
        )
    } else {
        return Err(bad("Unknown action"));
    };
    let children = cols
        .iter()
        .filter(|c| !keys.contains(&c.key) && c.depends_on.iter().any(|d| keys.contains(d)))
        .map(|c| c.key.clone())
        .collect::<Vec<_>>();
    keys.extend(children);
    let r = runs::create_run(db, table, &keys, actor, None, true).await?;
    Ok(json!({"text":text,"run_id":r.run_id}))
}
