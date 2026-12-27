//! The website read's state in Postgres (Node `pipeline/site/store.ts`): 7-day cache, read limits, page hashes, what
//! the weekly re-read found. On a database error it falls back to process memory so onboarding still works, as Node.

use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const CACHE_MS: i64 = 7 * 24 * 3_600_000;

#[derive(Default)]
struct Mem {
    cache: HashMap<String, (i64, Value)>,
    hits: HashMap<String, i64>,
    pages: HashMap<String, Map<String, Value>>,
    /// Each change with its `seen` flag.
    changes: HashMap<String, Vec<(Value, bool)>>,
}
static MEM: LazyLock<Mutex<Mem>> = LazyLock::new(|| Mutex::new(Mem::default()));

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn fallback(e: &sqlx::Error) {
    eprintln!("site store: {e}");
}
fn has_sell(r: &Value) -> bool {
    crate::competitors::net::truthy(&r["pitch"])
        || r["offerings"].as_array().is_some_and(|a| !a.is_empty())
}

// ---- cache ---------------------------------------------------------------------------------------------------------
/// A read of this domain from the last 7 days, for this market ("auto" = the one we detected). A read that found
/// nothing to sell isn't reused.
pub async fn cache_get(db: &PgPool, domain: &str, market: &str) -> Option<Value> {
    let r: Result<Option<Value>, _> = sqlx::query_scalar("select result from site_reads where domain = $1 and market = $2 and read_at > now() - interval '7 days'")
        .bind(domain)
        .bind(market)
        .fetch_optional(db)
        .await;
    match r {
        Ok(hit) => hit.filter(has_sell),
        Err(e) => {
            fallback(&e);
            let m = MEM
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            m.cache
                .get(&format!("{domain}|{market}"))
                .filter(|h| now_ms() - h.0 < CACHE_MS)
                .map(|h| h.1.clone())
        }
    }
}
pub async fn cache_put(db: &PgPool, domain: &str, market: &str, result: &Value, cost_usd: f64) {
    let r = sqlx::query(
        "insert into site_reads (domain, market, result, cost_usd) values ($1, $2, $3, $4)
         on conflict (domain, market) do update set result = excluded.result, read_at = now(), cost_usd = excluded.cost_usd",
    )
    .bind(domain)
    .bind(market)
    .bind(result)
    .bind(cost_usd)
    .execute(db)
    .await;
    if let Err(e) = r {
        fallback(&e);
        MEM.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cache
            .insert(format!("{domain}|{market}"), (now_ms(), result.clone()));
    }
}

// ---- limits --------------------------------------------------------------------------------------------------------
/// Count one use of `key` in a fixed window; true when that pushes it over `max`.
pub async fn over_limit(db: &PgPool, key: &str, window_ms: i64, max: i64) -> bool {
    let start_ms = now_ms().div_euclid(window_ms) * window_ms;
    let start = chrono::DateTime::from_timestamp_millis(start_ms).unwrap_or_default();
    let r: Result<i32, _> = sqlx::query_scalar(
        "insert into rate_limits (key, window_start, count) values ($1, $2, 1)
         on conflict (key, window_start) do update set count = rate_limits.count + 1 returning count",
    )
    .bind(key)
    .bind(start)
    .fetch_one(db)
    .await;
    match r {
        Ok(n) => i64::from(n) > max,
        Err(e) => {
            fallback(&e);
            let mut m = MEM
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let n = m.hits.entry(format!("{key}|{start_ms}")).or_insert(0);
            *n += 1;
            *n > max
        }
    }
}

// ---- page hashes ---------------------------------------------------------------------------------------------------
fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.strip_prefix("www.").unwrap_or(h).to_owned())
        })
        .unwrap_or_default()
}
/// Last time's page hashes for this workspace and domain (url → hash).
pub async fn get_page_hashes(db: &PgPool, workspace: &str, domain: &str) -> Map<String, Value> {
    let r: Result<Vec<(String, String)>, _> =
        sqlx::query_as("select url, hash from site_pages where workspace_id = $1")
            .bind(workspace)
            .fetch_all(db)
            .await;
    match r {
        Ok(rows) => rows
            .into_iter()
            .filter(|(u, _)| host_of(u) == domain)
            .map(|(u, h)| (u, json!(h)))
            .collect(),
        Err(e) => {
            fallback(&e);
            MEM.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .pages
                .get(&format!("{workspace}|{domain}"))
                .cloned()
                .unwrap_or_default()
        }
    }
}
pub async fn save_page_hashes(
    db: &PgPool,
    workspace: &str,
    domain: &str,
    rows: &[(String, String)],
    removed: &[String],
) {
    let r: Result<(), sqlx::Error> = async {
        for (url, hash) in rows {
            sqlx::query("insert into site_pages (workspace_id, url, hash) values ($1, $2, $3) on conflict (workspace_id, url) do update set hash = excluded.hash, read_at = now()")
                .bind(workspace)
                .bind(url)
                .bind(hash)
                .execute(db)
                .await?;
        }
        if !removed.is_empty() {
            sqlx::query("delete from site_pages where workspace_id = $1 and url = any($2)").bind(workspace).bind(removed).execute(db).await?;
        }
        Ok(())
    }
    .await;
    if let Err(e) = r {
        fallback(&e);
        let mut m = MEM
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cur = m.pages.entry(format!("{workspace}|{domain}")).or_default();
        for (url, hash) in rows {
            cur.insert(url.clone(), json!(hash));
        }
        for u in removed {
            cur.remove(u);
        }
    }
}
/// Workspaces whose site was last read more than 7 days ago (oldest first), for the weekly tick: (workspace, domain).
pub async fn due_rereads(db: &PgPool, limit: i64) -> Vec<(String, String)> {
    let r: Result<Vec<(String, String)>, _> = sqlx::query_as(
        r"select workspace_id, host from (select workspace_id, regexp_replace(split_part(split_part(url, '://', 2), '/', 1), '^www\.', '') as host, max(read_at) as last
            from site_pages group by 1, 2 having max(read_at) < now() - interval '7 days' order by last limit $1) t",
    )
    .bind(limit)
    .fetch_all(db)
    .await;
    r.unwrap_or_else(|e| {
        fallback(&e);
        vec![]
    })
}

// ---- what changed --------------------------------------------------------------------------------------------------
/// `change` is `{ id, domain, at, pages, facts }`.
pub async fn add_change(db: &PgPool, workspace: &str, change: &Value) {
    let at = change["at"]
        .as_str()
        .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
        .map(|t| t.with_timezone(&chrono::Utc))
        .unwrap_or_else(chrono::Utc::now);
    let r = sqlx::query("insert into site_changes (id, workspace_id, domain, pages, facts, at) values ($1, $2, $3, $4, $5, $6) on conflict (id) do nothing")
        .bind(change["id"].as_str())
        .bind(workspace)
        .bind(change["domain"].as_str())
        .bind(&change["pages"])
        .bind(&change["facts"])
        .bind(at)
        .execute(db)
        .await;
    if let Err(e) = r {
        fallback(&e);
        MEM.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .changes
            .entry(workspace.into())
            .or_default()
            .push((change.clone(), false));
    }
}
/// The unseen changes, newest first (up to 10).
pub async fn list_changes(db: &PgPool, workspace: &str) -> Vec<Value> {
    type Row = (String, String, Value, Value, chrono::DateTime<chrono::Utc>);
    let r: Result<Vec<Row>, _> = sqlx::query_as("select id, domain, pages, facts, at from site_changes where workspace_id = $1 and not seen order by at desc limit 10")
        .bind(workspace)
        .fetch_all(db)
        .await;
    match r {
        Ok(rows) => rows.into_iter().map(|(id, domain, pages, facts, at)| json!({ "id": id, "domain": domain, "pages": pages, "facts": facts, "at": crate::competitors::net::iso(at) })).collect(),
        Err(e) => {
            fallback(&e);
            let m = MEM.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            m.changes.get(workspace).map(|l| l.iter().filter(|c| !c.1).rev().map(|c| c.0.clone()).collect()).unwrap_or_default()
        }
    }
}
pub async fn mark_seen(db: &PgPool, workspace: &str, ids: &[String]) {
    let r =
        sqlx::query("update site_changes set seen = true where workspace_id = $1 and id = any($2)")
            .bind(workspace)
            .bind(ids)
            .execute(db)
            .await;
    if let Err(e) = r {
        fallback(&e);
        let mut m = MEM
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for c in m.changes.get_mut(workspace).into_iter().flatten() {
            if c.0["id"]
                .as_str()
                .is_some_and(|id| ids.iter().any(|x| x == id))
            {
                c.1 = true;
            }
        }
    }
}
