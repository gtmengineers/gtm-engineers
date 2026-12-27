//! Table and column schedules (Node `pipeline/outbound/schedules.ts`): re-run every N days at an hour in a time zone,
//! for every row, rows without a value or rows with an error. Each can be edited, paused, skipped once or run now.

use super::tbl::{cols, js_string, num, truthy};
use super::{Result, say};
use gtm_engine::ColumnRecord;
use serde_json::{Value, json};
use sqlx::PgPool;

fn tz_ok(tz: &str) -> bool {
    jiff::tz::TimeZone::get(tz).is_ok()
}
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn has(v: &Value, k: &str) -> bool {
    v.as_object().is_some_and(|o| o.contains_key(k))
}
/// `a ?? b` (missing and null both fall through).
fn or(a: &Value, b: &Value) -> Value {
    if a.is_null() { b.clone() } else { a.clone() }
}

/// Node `cleanSched`: 1–365 days, hour 0–23 or any time, a real time zone, a known row choice.
pub fn clean(s: &Value, base: &Value) -> Value {
    let days = round(num(&or(&or(&s["days"], &base["days"]), &json!(0))));
    let h = &s["hour"];
    let hour = if h.is_null() || *h == "" {
        if has(s, "hour") {
            Value::Null
        } else {
            base["hour"].clone()
        }
    } else {
        let n = round(num(h)).clamp(0., 23.);
        if n.is_finite() {
            json!(n as i64)
        } else {
            Value::Null
        }
    };
    let hour = if hour.as_f64().is_some_and(f64::is_finite) {
        hour
    } else {
        Value::Null
    };
    let tz = js_string(&or(&or(&s["tz"], &base["tz"]), &json!("UTC")));
    let which = if ["all", "empty", "errors"].iter().any(|w| s["which"] == *w) {
        s["which"].clone()
    } else {
        or(&base["which"], &json!("all"))
    };
    let days = if days.is_nan() {
        Value::Null
    } else {
        json!(days.clamp(0., 365.) as i64)
    };
    let c = or(&s["cols"], &base["cols"]);
    let cols: Vec<String> = c
        .as_array()
        .map(|a| a.iter().take(200).map(js_string).collect())
        .unwrap_or_default();
    json!({
        "days": days, "hour": hour, "tz": if tz_ok(&tz) { tz } else { "UTC".into() }, "which": which,
        "paused": or(&or(&s["paused"], &base["paused"]), &json!(false)),
        "skip_until": or(&s["skip_until"], &base["skip_until"]), "last_at": base["last_at"].clone(),
        "cols": cols, "dependents": truthy(&or(&s["dependents"], &base["dependents"])),
    })
}

fn local_hour(ms: i64, tz: &str) -> i64 {
    let zone = jiff::tz::TimeZone::get(tz).unwrap_or(jiff::tz::TimeZone::UTC);
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| i64::from(t.to_zoned_datetime(zone).hour()))
        .unwrap_or(-1)
}
fn parse_ms(v: &Value) -> Option<i64> {
    v.as_str()
        .and_then(|s| s.parse::<jiff::Timestamp>().ok())
        .map(|t| t.as_millisecond())
}
fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}
fn days_of(s: &Value) -> f64 {
    s["days"].as_f64().unwrap_or(0.)
}

/// Is it this schedule's turn? Not paused, not skipped, and (when it has an hour) that hour where it lives.
fn on_turn(s: &Value, now: i64) -> bool {
    if days_of(s) == 0. || truthy(&s["paused"]) {
        return false;
    }
    if let Some(skip) = parse_ms(&s["skip_until"])
        && now < skip
    {
        return false;
    }
    if let Some(h) = s["hour"].as_i64()
        && local_hour(now, s["tz"].as_str().unwrap_or("UTC")) != h
    {
        return false;
    }
    true
}

/// Node `nextAt`: the next day boundary after the last run, at its hour in its time zone.
pub fn next_at(s: &Value, now: i64) -> Option<String> {
    if days_of(s) == 0. || truthy(&s["paused"]) {
        return None;
    }
    let last = s["last_at"].as_str().map(|_| parse_ms(&s["last_at"]));
    let mut t = match last {
        Some(Some(l)) => now.max(l + (days_of(s) * 86_400_000.) as i64),
        // An unreadable date is NaN in Node: Math.max gives NaN and toISOString throws.
        Some(None) => return None,
        None => now,
    };
    if let Some(skip) = parse_ms(&s["skip_until"])
        && t < skip
    {
        t = skip;
    }
    if let Some(h) = s["hour"].as_i64() {
        let tz = s["tz"].as_str().unwrap_or("UTC");
        let mut i = 0;
        while i < 48 && local_hour(t, tz) != h {
            t += 3_600_000;
            i += 1;
        }
        t = t - t.rem_euclid(3_600_000) + 20 * 60_000;
    }
    Some(iso(t))
}

pub fn col_sched(config: &Value) -> Value {
    let at = &config["refresh_at"];
    let mut s = json!({ "days": or(&config["refresh_days"], &json!(0)) });
    if let Some(o) = at.as_object() {
        for (k, v) in o {
            s[k] = v.clone();
        }
    }
    let base = json!({ "days": or(&config["refresh_days"], &json!(0)), "hour": at["hour"].clone(), "tz": or(&at["tz"], &json!("UTC")),
        "which": or(&at["which"], &json!("all")), "paused": truthy(&at["paused"]), "skip_until": at["skip_until"].clone(), "last_at": config["refresh_last"].clone() });
    clean(&s, &base)
}

/// Node `pickCols`: the picked columns (all when none), plus those reading them when "Re-run dependent columns" is on.
pub fn pick_cols<'a>(all: &'a [ColumnRecord], s: &Value) -> Vec<&'a ColumnRecord> {
    let picked: Vec<String> = s["cols"]
        .as_array()
        .map(|a| a.iter().map(js_string).collect())
        .unwrap_or_default();
    if picked.is_empty() {
        return all.iter().collect();
    }
    let mut on: Vec<String> = picked
        .into_iter()
        .filter(|k| all.iter().any(|c| &c.key == k))
        .collect();
    if truthy(&s["dependents"]) {
        let mut grew = true;
        while grew {
            grew = false;
            for c in all {
                if !on.contains(&c.key)
                    && c.depends_on
                        .iter()
                        .any(|d| on.iter().any(|o| o == d.split('.').next().unwrap_or("")))
                {
                    on.push(c.key.clone());
                    grew = true;
                }
            }
        }
    }
    all.iter().filter(|c| on.contains(&c.key)).collect()
}
/// `pickCols` on plain `{ key, depends_on }` objects (the golden vectors).
pub fn pick_keys(all: &[Value], s: &Value) -> Vec<String> {
    let recs: Vec<ColumnRecord> = all
        .iter()
        .map(|c| ColumnRecord {
            id: uuid::Uuid::nil(),
            table_id: uuid::Uuid::nil(),
            key: js_string(&c["key"]),
            name: String::new(),
            kind: String::new(),
            config: json!({}),
            run_condition: None,
            depends_on: c["depends_on"]
                .as_array()
                .map(|a| a.iter().map(js_string).collect())
                .unwrap_or_default(),
            position: 0,
            version: 0,
        })
        .collect();
    pick_cols(&recs, s)
        .into_iter()
        .map(|c| c.key.clone())
        .collect()
}

fn step_cols(all: Vec<ColumnRecord>) -> Vec<ColumnRecord> {
    all.into_iter()
        .filter(|c| !["input", "action", "wait"].contains(&c.kind.as_str()))
        .collect()
}

/// The rows a schedule takes now: older than its days (a little slack when it runs at a set hour), by its row choice.
async fn due_rows(
    db: &PgPool,
    table: &str,
    col_ids: &[uuid::Uuid],
    s: &Value,
    now: i64,
) -> Result<Vec<String>> {
    let days = days_of(s);
    if s["which"] == "all" && days == 0. {
        return Ok(sqlx::query_scalar("select id::text from rows where table_id::text = $1 and archived_at is null order by position limit 5000")
            .bind(table).fetch_all(db).await?);
    }
    let cutoff = now - (days * 86_400_000.) as i64
        + if s["hour"].is_null() {
            0
        } else {
            2 * 3_600_000
        };
    let cutoff = chrono::DateTime::from_timestamp_millis(cutoff).unwrap_or_default();
    if s["which"] == "empty" {
        return Ok(sqlx::query_scalar("select r.id::text from rows r where r.table_id::text = $1 and r.archived_at is null and exists (select 1 from unnest($2::uuid[]) col(id) left join cells c on c.row_id = r.id and c.column_id = col.id where c.row_id is null or (c.status in ('no_result', 'error', 'empty', 'skipped') and c.updated_at < $3)) order by r.position limit 500")
            .bind(table).bind(col_ids).bind(cutoff).fetch_all(db).await?);
    }
    let st: Vec<&str> = if s["which"] == "errors" {
        vec!["error"]
    } else {
        vec!["done", "no_result"]
    };
    Ok(sqlx::query_scalar("select distinct c.row_id::text from cells c join rows r on r.id = c.row_id where c.table_id::text = $1 and c.column_id = any($2) and r.archived_at is null and c.status = any($3) and c.updated_at < $4 and not c.locked limit 500")
        .bind(table).bind(col_ids).bind(&st).bind(cutoff).fetch_all(db).await?)
}

/// Worker tick (hourly): column schedules, then table schedules.
pub async fn schedule_tick(db: &PgPool, now: chrono::DateTime<chrono::Utc>) -> Result<i64> {
    let now = now.timestamp_millis();
    let mut started = 0;
    let cs: Vec<(String, String, String, Value)> = sqlx::query_as("select c.id::text, c.table_id::text, c.key, c.config from columns c join tables t on t.id = c.table_id where t.deleted_at is null and (c.config->>'refresh_days')::int > 0 and c.kind not in ('input', 'action', 'wait')")
        .fetch_all(db).await?;
    for (id, table, key, config) in cs {
        let s = col_sched(&config);
        if !on_turn(&s, now) {
            continue;
        }
        let cid = uuid::Uuid::parse_str(&id).unwrap_or_default();
        let rows = due_rows(db, &table, &[cid], &s, now).await?;
        if rows.is_empty() {
            continue;
        }
        if let Err(e) = super::tbl::run(
            db,
            &table,
            std::slice::from_ref(&key),
            "refresh",
            Some(&rows),
        )
        .await
        {
            eprintln!("refresh {e}");
        }
        sqlx::query("update columns set config = config || jsonb_build_object('refresh_last', now()::text) where id::text = $1")
            .bind(&id).execute(db).await?;
        started += rows.len() as i64;
    }
    let ts: Vec<(String, Value)> = sqlx::query_as("select id::text, brief->'schedule' from tables where deleted_at is null and (brief->'schedule'->>'days')::int > 0")
        .fetch_all(db).await?;
    for (table, raw) in ts {
        let s = clean(&raw, &raw);
        if !on_turn(&s, now) {
            continue;
        }
        let all = step_cols(cols(db, &table).await?);
        let sc = pick_cols(&all, &s);
        if sc.is_empty() {
            continue;
        }
        let ids: Vec<uuid::Uuid> = sc.iter().map(|c| c.id).collect();
        let rows = due_rows(db, &table, &ids, &s, now).await?;
        if rows.is_empty() {
            continue;
        }
        let keys: Vec<String> = sc.iter().map(|c| c.key.clone()).collect();
        if let Err(e) = super::tbl::run(db, &table, &keys, "refresh", Some(&rows)).await {
            eprintln!("table schedule {e}");
        }
        sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{schedule,last_at}', to_jsonb(now()::text)) where id::text = $1")
            .bind(&table).execute(db).await?;
        started += rows.len() as i64;
    }
    Ok(started)
}

async fn table_sched_raw(db: &PgPool, table: &str) -> Result<Value> {
    let s: Option<Option<Value>> =
        sqlx::query_scalar("select brief->'schedule' from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    Ok(s.flatten().unwrap_or(Value::Null))
}

/// Every schedule in a table, for the toolbar: the table's own and each column's.
pub async fn list_schedules(db: &PgPool, table: &str) -> Result<Value> {
    let now = chrono::Utc::now().timestamp_millis();
    let raw = table_sched_raw(db, table).await?;
    let t = if truthy(&raw) {
        Some(clean(&raw, &raw))
    } else {
        None
    };
    let columns: Vec<Value> = cols(db, table)
        .await?
        .iter()
        .filter(|c| num(&c.config["refresh_days"]) > 0.)
        .map(|c| {
            let s = col_sched(&c.config);
            let mut o = json!({ "key": c.key, "name": c.name });
            for (k, v) in s.as_object().into_iter().flatten() {
                o[k] = v.clone();
            }
            o["next"] = json!(next_at(&s, now));
            o
        })
        .collect();
    let has_days = t.as_ref().is_some_and(|t| days_of(t) > 0.);
    let count = columns.len() + usize::from(has_days);
    let table = match t {
        Some(mut t) if has_days => {
            t["next"] = json!(next_at(&t, now));
            t
        }
        _ => Value::Null,
    };
    Ok(json!({ "table": table, "columns": columns, "count": count }))
}

fn merged(cur: &Value, patch: &Value) -> Value {
    let mut m = cur.clone();
    if !m.is_object() {
        m = json!({});
    }
    for (k, v) in patch.as_object().into_iter().flatten() {
        m[k] = v.clone();
    }
    m
}

/// Set, pause, resume, skip the next one, or clear: the table's schedule (key None) or a column's.
pub async fn set_schedule(
    db: &PgPool,
    table: &str,
    key: Option<&str>,
    patch: &Value,
) -> Result<Value> {
    // No columns ticked is none, never all ("all" is its own word): nothing to save.
    if patch["cols"].as_array().is_some_and(Vec::is_empty) && patch["days"] != 0 {
        return say("Tick at least one column to re-run");
    }
    let Some(key) = key else {
        let raw = table_sched_raw(db, table).await?;
        let cur = if raw.is_null() { json!({}) } else { raw };
        let s = if patch.is_null() {
            None
        } else {
            Some(clean(&merged(&cur, patch), &cur))
        };
        match s.filter(|s| days_of(s) > 0.) {
            Some(s) => sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{schedule}', $2::jsonb) where id::text = $1")
                .bind(table).bind(&s).execute(db).await?,
            None => sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) - 'schedule' where id::text = $1")
                .bind(table).execute(db).await?,
        };
        return list_schedules(db, table).await;
    };
    let all = cols(db, table).await?;
    let Some(col) = all
        .iter()
        .find(|c| c.key == key)
        .filter(|c| !["input", "action", "wait"].contains(&c.kind.as_str()))
    else {
        return say("That column can't run on a schedule");
    };
    let cur = col_sched(&col.config);
    let s = if patch.is_null() {
        None
    } else {
        Some(clean(&merged(&cur, patch), &cur))
    };
    let mut config = if col.config.is_object() {
        col.config.clone()
    } else {
        json!({})
    };
    let o = config.as_object_mut().expect("object");
    match s.filter(|s| days_of(s) > 0.) {
        None => {
            o.remove("refresh_days");
            o.remove("refresh_at");
        }
        Some(s) => {
            o.insert("refresh_days".into(), s["days"].clone());
            let mut at = json!({ "hour": s["hour"], "tz": s["tz"], "which": s["which"] });
            if truthy(&s["paused"]) {
                at["paused"] = json!(true);
            }
            if truthy(&s["skip_until"]) {
                at["skip_until"] = s["skip_until"].clone();
            }
            o.insert("refresh_at".into(), at);
        }
    }
    sqlx::query("update columns set config = $3 where table_id::text = $1 and key = $2")
        .bind(table)
        .bind(key)
        .bind(&config)
        .execute(db)
        .await?;
    list_schedules(db, table).await
}

/// Run a schedule now, for the rows it would take (ignoring how old they are).
pub async fn run_schedule_now(db: &PgPool, table: &str, key: Option<&str>) -> Result<Value> {
    let all = cols(db, table).await?;
    let (picked, s): (Vec<ColumnRecord>, Value) = match key {
        Some(k) => {
            let c: Vec<ColumnRecord> = all.iter().filter(|c| c.key == k).cloned().collect();
            let s = c
                .first()
                .map(|c| col_sched(&c.config))
                .unwrap_or(Value::Null);
            (c, s)
        }
        None => {
            let raw = table_sched_raw(db, table).await?;
            let ts = clean(&if raw.is_null() { json!({}) } else { raw }, &json!({}));
            let steps = step_cols(all.clone());
            (pick_cols(&steps, &ts).into_iter().cloned().collect(), ts)
        }
    };
    if picked.is_empty() {
        return say("Nothing to run");
    }
    let mut now_s = s.clone();
    now_s["days"] = json!(0);
    now_s["hour"] = Value::Null;
    let ids: Vec<uuid::Uuid> = picked.iter().map(|c| c.id).collect();
    let rows = due_rows(
        db,
        table,
        &ids,
        &now_s,
        chrono::Utc::now().timestamp_millis() + 1000,
    )
    .await?;
    if rows.is_empty() {
        return say(if s["which"] == "errors" {
            "No rows with an error"
        } else if s["which"] == "empty" {
            "Every row has a value"
        } else {
            "No rows to run"
        });
    }
    let keys: Vec<String> = picked.iter().map(|c| c.key.clone()).collect();
    let (run_id, _) = super::tbl::run(db, table, &keys, "ui", Some(&rows)).await?;
    Ok(json!({ "ran": rows.len(), "run_id": run_id }))
}
