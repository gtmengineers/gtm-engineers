//! The sidebar's Playbooks. An approved plan with more than one step is a playbook, next to the ones made on the Playbooks page; the order
//! is the company's, the most important first, and the Chief is told it.
use super::{R, js_hash, now_iso, same_or};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// Every playbook, in the order the person gave them; new ones after those, newest first.
pub async fn list(db: &PgPool, co: &str) -> Result<Vec<Value>, sqlx::Error> {
    let rows = sqlx::query(
        "with o as (select ids from playbook_order where company_id = $1::uuid),
         x as (
           select 'plan:' || p.id as id, p.title as name, p.state, p.repeat, jsonb_array_length(p.steps) as steps, p.approved_at as at, p.measure,
                  (select count(*) from goal_plan_runs r where r.plan_id = p.id and r.round = p.round and r.state = 'done') as done,
                  exists (select 1 from goal_plan_runs r where r.plan_id = p.id and r.round = p.round and r.state = 'waiting') as waits
             from goal_plans p where p.company_id = $1::uuid and p.approved_at is not null and p.state <> 'cancelled' and jsonb_array_length(p.steps) > 1
           union all
           select 'pb:' || b.id, b.name, b.state, null, jsonb_array_length(b.steps), b.created_at, null, 0, false
             from playbooks b where b.company_id = $1::uuid)
         select x.* from x order by array_position((select ids from o), x.id) nulls last, x.at desc limit 200",
    )
    .bind(co)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let id: String = r.get("id");
            let href = match id.split_once(':') {
                Some(("plan", p)) => format!("/agent/playbooks/plan-{p}"),
                _ => format!("/agent/playbooks/{}", id.trim_start_matches("pb:")),
            };
            let mut v = json!({ "id": id, "name": r.get::<String, _>("name"), "state": r.get::<String, _>("state"), "href": href,
                "steps": r.get::<i32, _>("steps"), "done": r.get::<i64, _>("done"), "waits": r.get::<bool, _>("waits") });
            if let Some(rp) = r.get::<Option<Value>, _>("repeat").filter(|x| !x.is_null()) {
                v["when"] = json!(super::schedules::when_line(&rp));
            }
            if let Some(m) = r.get::<Option<Value>, _>("measure") {
                v["measure"] = m;
                v["at"] = json!(
                    r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("at")
                        .map(|t| t.to_rfc3339())
                );
            }
            v
        })
        .collect())
}

/// GET chief.playbookList.
pub async fn view(db: &PgPool, co: &str, q: &super::ViewQuery) -> R<Value> {
    let mut rows = list(db, co).await?;
    // What each has brought so far, so the order can follow results.
    for r in rows.iter_mut().filter(|r| r["measure"].is_object()) {
        let m = r["measure"].take();
        let at = r["at"]
            .as_str()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&chrono::Utc));
        let id = r["id"].as_str().unwrap_or("").replace("plan:", "");
        let g = super::measure::state(db, co, &id, Some(&m), at, chrono::Utc::now()).await?;
        if let Some(s) = super::measure::short(&g) {
            r["brought"] = s;
        }
    }
    for r in &mut rows {
        if let Some(o) = r.as_object_mut() {
            o.remove("measure");
            o.remove("at");
        }
    }
    let version = i64::from(js_hash(&Value::Array(rows.clone()).to_string()));
    Ok(same_or(
        q.since,
        json!({ "version": version, "summary": { "total": rows.len() }, "rows": rows, "nextCursor": null, "updatedAt": now_iso() }),
    ))
}

/// Keep the order. Ids that aren't the company's playbooks are left out; ones it doesn't name go after, as they were.
pub async fn reorder(db: &PgPool, co: &str, ids: &[String], who: Option<&str>) -> R<()> {
    let mut have: Vec<String> = list(db, co)
        .await?
        .iter()
        .filter_map(|p| p["id"].as_str().map(str::to_owned))
        .collect();
    let mut order: Vec<String> = vec![];
    for id in ids {
        if let Some(i) = have.iter().position(|h| h == id) {
            order.push(have.remove(i));
        }
    }
    order.extend(have);
    sqlx::query(
        "insert into playbook_order (company_id, ids, updated_by) values ($1::uuid, $2, $3::uuid)
         on conflict (company_id) do update set ids = excluded.ids, updated_by = excluded.updated_by, updated_at = now()",
    )
    .bind(co)
    .bind(&order)
    .bind(who)
    .execute(db)
    .await?;
    Ok(())
}

/// What the Chief is told: the playbooks in the person's order, once they gave one.
pub async fn chat_line(db: &PgPool, co: &str, agent: &str) -> String {
    if agent != "chief" {
        return String::new();
    }
    let ordered: bool = sqlx::query_scalar(
        "select exists (select 1 from playbook_order where company_id = $1::uuid)",
    )
    .bind(co)
    .fetch_one(db)
    .await
    .unwrap_or(false);
    let rows = if ordered {
        list(db, co).await.unwrap_or_default()
    } else {
        vec![]
    };
    if rows.is_empty() {
        return String::new();
    }
    let mut s = String::from(
        "Their playbooks in the order they put them, the most important first (when two compete for time, money or attention, the higher one wins):\n",
    );
    for (i, p) in rows.iter().take(20).enumerate() {
        s.push_str(&format!(
            "{}. {} ({})\n",
            i + 1,
            p["name"].as_str().unwrap_or(""),
            p["state"].as_str().unwrap_or("")
        ));
    }
    s.trim_end().to_owned()
}
