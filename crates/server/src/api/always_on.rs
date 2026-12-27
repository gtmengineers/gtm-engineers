//! `/api/b/always-on`: Settings › Always on (the app's app/api/b/always-on/route.ts and pipeline/ops/copy-db.ts). GET:
//! the copy's progress and whether this copy can hand over its sealing secrets. POST { action: test | copy | ping | env }
//! (owners only): check a database, copy this copy's data into it, check the server answers, and the settings the
//! server needs.
//!
//! The copy: the target gets the numbered migrations first, then every table's rows parents-first in batches, then the
//! sequences. Sessions, sign-in links and the migrations list stay behind. A target with other companies is refused.

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_auth::own::Role;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// The copy's progress (the app's `CopyState`), kept in memory like the app.
static CURRENT: LazyLock<Mutex<Value>> = LazyLock::new(|| {
    Mutex::new(json!({ "state": "idle", "step": "", "tables": 0, "done": 0, "rows": 0, "at": 0 }))
});
fn state() -> Value {
    CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}
fn set(f: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut g = CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(m) = g.as_object_mut() {
        f(m);
    }
}
fn bump(k: &str, by: u64) {
    set(|m| {
        let n = m.get(k).and_then(Value::as_u64).unwrap_or(0) + by;
        m.insert(k.into(), json!(n));
    });
}
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn handover() -> bool {
    std::env::var("DESKTOP_LOCAL").as_deref() == Ok("1")
}

/// Postgres addresses the server can use. The transaction pooler (port 6543) drops LISTEN, so it's out.
pub fn check_address(url: &str) -> Option<&'static str> {
    const WHOLE: &str = "Paste the whole address, starting with postgresql://";
    let Ok(u) = url::Url::parse(url) else {
        return Some(WHOLE);
    };
    if u.scheme() != "postgres" && u.scheme() != "postgresql" {
        return Some(WHOLE);
    }
    if u.port() == Some(6543) {
        return Some(
            "That's the transaction pooler (port 6543). Use the Session pooler address (port 5432) from Supabase › Connect.",
        );
    }
    if u.password().is_none_or(str::is_empty) {
        return Some("The address needs your database password in it (replace [YOUR-PASSWORD]).");
    }
    None
}

/// One connection to a database, with the app's search path (its triggers rely on it).
async fn connect(url: &str) -> Result<PgPool, String> {
    let opts: sqlx::postgres::PgConnectOptions =
        url.parse().map_err(|e: sqlx::Error| e.to_string())?;
    gtm_db::pool_options(1)
        .acquire_timeout(std::time::Duration::from_secs(15))
        .connect_with(opts.options([("search_path", "pipeline, public, extensions")]))
        .await
        .map_err(|e| e.to_string())
}

/// Can the server use it: reachable, the password works, and vector search is available.
pub async fn test_database(url: &str) -> Value {
    if let Some(bad) = check_address(url) {
        return json!({ "ok": false, "error": bad });
    }
    let r = async {
        let c = connect(url).await?;
        let row = sqlx::query("select current_setting('server_version') as v, exists (select 1 from pg_available_extensions where name = 'vector') as vector, to_regclass('pipeline.workspaces') is not null as t")
            .fetch_one(&c)
            .await
            .map_err(|e| e.to_string())?;
        let (v, vector, has): (String, bool, bool) = (row.get("v"), row.get("vector"), row.get("t"));
        let companies: i64 = if has {
            sqlx::query_scalar("select count(*) from pipeline.workspaces")
                .fetch_one(&c)
                .await
                .map_err(|e| e.to_string())?
        } else {
            0
        };
        c.close().await;
        Ok::<_, String>(json!({ "ok": true, "version": v, "vector": vector, "companies": companies }))
    }
    .await;
    r.unwrap_or_else(|m| {
        let has = |p: &[&str]| {
            p.iter()
                .any(|x| m.to_lowercase().contains(&x.to_lowercase()))
        };
        let error = if has(&["password authentication"]) {
            "The password in the address isn't right".to_owned()
        } else if has(&[
            "ENOTFOUND",
            "getaddrinfo",
            "failed to lookup",
            "nodename nor servname",
        ]) {
            "That address can't be found. Copy it again from Supabase › Connect.".to_owned()
        } else if has(&["ENETUNREACH", "EHOSTUNREACH", "unreachable"]) {
            "Can't reach it from here. Use the Session pooler address (it works everywhere)."
                .to_owned()
        } else if has(&["timeout", "timed out"]) {
            "It didn't answer in 15 seconds".to_owned()
        } else {
            gtm_areas::toolkit::js::slice(&m, 200).to_owned()
        };
        json!({ "ok": false, "error": error })
    })
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Copy every row from `from` into `to` (the app's `copyDatabase`); progress in the shared state.
async fn copy_database(from: String, to: String) {
    let r = copy_inner(&from, &to).await;
    match r {
        Ok(()) => set(|m| {
            m.insert("state".into(), json!("done"));
            m.insert("step".into(), json!("Copied"));
            m.insert("at".into(), json!(now_ms()));
        }),
        Err(e) => set(|m| {
            m.insert("state".into(), json!("failed"));
            m.insert(
                "error".into(),
                json!(gtm_areas::toolkit::js::slice(&e, 300)),
            );
            m.insert("at".into(), json!(now_ms()));
        }),
    }
}

async fn ids(url: &str) -> Result<Vec<String>, String> {
    let c = connect(url).await?;
    let v = sqlx::query_scalar("select id::text from pipeline.workspaces")
        .fetch_all(&c)
        .await
        .map_err(|e| e.to_string());
    c.close().await;
    v
}

async fn copy_inner(from: &str, to: &str) -> Result<(), String> {
    let t = test_database(to).await;
    if t["ok"] != json!(true) {
        return Err(t["error"].as_str().unwrap_or("").to_owned());
    }
    if t["companies"].as_i64().unwrap_or(0) > 0 {
        let ours: HashSet<String> = ids(from).await?.into_iter().collect();
        if !ids(to).await?.iter().all(|x| ours.contains(x)) {
            return Err("That database already has other companies in it. Use an empty one, so nothing is overwritten.".into());
        }
        set(|m| {
            m.insert("step".into(), json!("Continuing the last copy"));
        });
    }
    set(|m| {
        m.insert("step".into(), json!("Setting up the tables"));
    });
    let dir = std::path::PathBuf::from(
        std::env::var("MIGRATIONS_DIR").unwrap_or_else(|_| "migrations".into()),
    );
    let pool = gtm_db::connect(to, 2)
        .await
        .map_err(|e| format!("Setting up the database failed: {e}"))?;
    gtm_db::migrate::migrate(&pool, &dir, |_| {})
        .await
        .map_err(|e| {
            format!(
                "Setting up the database failed: {}",
                gtm_areas::toolkit::js::slice(&e.to_string(), 200)
            )
        })?;
    pool.close().await;

    let src = connect(from).await?;
    let dst = connect(to).await?;
    let tables = ordered(&src).await?;
    set(|m| {
        m.insert("tables".into(), json!(tables.len()));
    });
    let triggered: Vec<(String, String)> = sqlx::query_as("select distinct n.nspname::text, c.relname::text from pg_trigger t join pg_class c on c.oid = t.tgrelid join pg_namespace n on n.oid = c.relnamespace
        where not t.tgisinternal and n.nspname not in ('pg_catalog', 'information_schema')")
        .fetch_all(&dst)
        .await
        .map_err(|e| e.to_string())?;
    let id = |s: &str, n: &str| format!("{}.{}", quote(s), quote(n));
    for (s, n) in &triggered {
        let _ = sqlx::query(&format!("alter table {} disable trigger user", id(s, n)))
            .execute(&dst)
            .await;
    }
    let r = copy_tables(&src, &dst, &tables).await;
    for (s, n) in &triggered {
        let _ = sqlx::query(&format!("alter table {} enable trigger user", id(s, n)))
            .execute(&dst)
            .await;
    }
    r?;
    set(|m| {
        m.insert("step".into(), json!("Setting counters"));
    });
    let seqs: Vec<(String, String, String, String)> = sqlx::query_as("select s.seqrelid::regclass::text, n.nspname::text, c.relname::text, a.attname::text from pg_sequence s
        join pg_depend d on d.objid = s.seqrelid and d.deptype in ('a','i') join pg_class c on c.oid = d.refobjid join pg_namespace n on n.oid = c.relnamespace
        join pg_attribute a on a.attrelid = c.oid and a.attnum = d.refobjsubid")
        .fetch_all(&dst)
        .await
        .map_err(|e| e.to_string())?;
    for (seq, schema, name, col) in seqs {
        let _ = sqlx::query(&format!(
            "select setval($1, greatest((select coalesce(max({}), 0) from {}), 1))",
            quote(&col),
            id(&schema, &name)
        ))
        .bind(seq)
        .execute(&dst)
        .await;
    }
    src.close().await;
    dst.close().await;
    Ok(())
}

/// Tables parents-first, so every row's foreign keys already exist when it lands.
async fn ordered(c: &PgPool) -> Result<Vec<(String, String)>, String> {
    let all: Vec<(String, String)> = sqlx::query_as("select n.nspname::text, c.relname::text from pg_class c join pg_namespace n on n.oid = c.relnamespace
        where c.relkind in ('r','p') and not c.relispartition and n.nspname <> all($1) and n.nspname not like 'pg_%' order by 1, 2")
        .bind(vec!["pg_catalog", "information_schema", "graphile_worker", "pg_toast"])
        .fetch_all(c)
        .await
        .map_err(|e| e.to_string())?;
    let skip = [
        "pipeline.sessions",
        "pipeline.login_links",
        "pipeline.schema_migrations",
    ];
    let keep: Vec<(String, String)> = all
        .into_iter()
        .filter(|(s, n)| !skip.contains(&format!("{s}.{n}").as_str()))
        .collect();
    let deps: Vec<(String, String)> = sqlx::query_as("select cn.nspname || '.' || cl.relname, pn.nspname || '.' || pl.relname from pg_constraint k
        join pg_class cl on cl.oid = k.conrelid join pg_namespace cn on cn.oid = cl.relnamespace join pg_class pl on pl.oid = k.confrelid join pg_namespace pn on pn.oid = pl.relnamespace
        where k.contype = 'f' and k.conrelid <> k.confrelid")
        .fetch_all(c)
        .await
        .map_err(|e| e.to_string())?;
    let key = |t: &(String, String)| format!("{}.{}", t.0, t.1);
    let by_key: HashMap<String, (String, String)> =
        keep.iter().map(|t| (key(t), t.clone())).collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut visiting = HashSet::new();
    fn visit(
        k: &str,
        by_key: &HashMap<String, (String, String)>,
        deps: &[(String, String)],
        seen: &mut HashSet<String>,
        visiting: &mut HashSet<String>,
        out: &mut Vec<(String, String)>,
    ) {
        if seen.contains(k) || visiting.contains(k) {
            return;
        }
        visiting.insert(k.to_owned());
        for (child, parent) in deps {
            if child == k && by_key.contains_key(parent) {
                visit(parent, by_key, deps, seen, visiting, out);
            }
        }
        visiting.remove(k);
        seen.insert(k.to_owned());
        if let Some(t) = by_key.get(k) {
            out.push(t.clone());
        }
    }
    for t in &keep {
        visit(&key(t), &by_key, &deps, &mut seen, &mut visiting, &mut out);
    }
    Ok(out)
}

async fn copy_tables(
    src: &PgPool,
    dst: &PgPool,
    tables: &[(String, String)],
) -> Result<(), String> {
    let target: HashSet<String> = sqlx::query_scalar::<_, String>("select n.nspname || '.' || c.relname from pg_class c join pg_namespace n on n.oid = c.relnamespace where c.relkind in ('r','p')")
        .fetch_all(dst)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();
    for (s, n) in tables {
        set(|m| {
            m.insert("step".into(), json!(format!("Copying {n}")));
        });
        if !target.contains(&format!("{s}.{n}")) {
            bump("done", 1);
            continue;
        }
        let tid = format!("{}.{}", quote(s), quote(n));
        let cols: Vec<(String, String)> = sqlx::query_as("select a.attname::text, a.attidentity::text from pg_attribute a where a.attrelid = $1::regclass and a.attnum > 0 and not a.attisdropped and a.attgenerated = '' order by a.attnum")
            .bind(&tid)
            .fetch_all(src)
            .await
            .map_err(|e| e.to_string())?;
        let always = cols.iter().any(|(_, i)| i == "a");
        let list = cols
            .iter()
            .map(|(c, _)| quote(c))
            .collect::<Vec<_>>()
            .join(", ");
        let mut after = "(0,0)".to_owned();
        loop {
            let row: (Option<String>, Option<String>, i64) = sqlx::query_as(&format!(
                "select json_agg(x)::text, max(x.__ctid)::text, count(*) from (select ctid as __ctid, {list} from {tid} where ctid > $1::tid order by ctid limit 500) x"
            ))
            .bind(&after)
            .fetch_one(src)
            .await
            .map_err(|e| e.to_string())?;
            let (Some(rows), Some(last), count) = row else {
                break;
            };
            sqlx::query(&format!(
                "insert into {tid} ({list}) {} select {list} from json_populate_recordset(null::{tid}, $1::json) on conflict do nothing",
                if always { "overriding system value" } else { "" }
            ))
            .bind(rows)
            .execute(dst)
            .await
            .map_err(|e| e.to_string())?;
            bump("rows", u64::try_from(count).unwrap_or(0));
            after = last;
        }
        bump("done", 1);
    }
    Ok(())
}

async fn owner(api: &Api, h: &HeaderMap) -> Result<gtm_auth::own::CompanySession, Response> {
    super::data::company_session(api, h, Role::Owner).await
}

/// GET /api/b/always-on
pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = owner(&api, &headers).await {
        return r;
    }
    Json(json!({ "copy": state(), "handover": handover(), "pairing": std::env::var("PAIR_CODE").is_ok_and(|v| !v.is_empty()) }))
        .into_response()
}

fn random_b64(n: usize) -> String {
    use base64::Engine;
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system random number source failed");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// POST /api/b/always-on { action, url, ai, adminEmail }
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let s = match owner(&api, &headers).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let raw = if b["url"].is_null() {
        String::new()
    } else {
        gtm_areas::toolkit::js::string(&b["url"])
    };
    let url = raw.trim().to_owned();
    match b["action"].as_str() {
        Some("test") => Json(test_database(&url).await).into_response(),
        Some("copy") => {
            if let Some(bad) = check_address(&url) {
                return super::error(StatusCode::BAD_REQUEST, bad);
            }
            let Some(from) = std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty()) else {
                return super::error(StatusCode::BAD_REQUEST, "This copy has no database to copy");
            };
            if state()["state"] == json!("running") {
                return super::error(StatusCode::CONFLICT, "A copy is already running");
            }
            // durable-ok: progress is on screen, and pressing Copy again after a restart continues the same copy.
            set(|m| {
                *m = json!({ "state": "running", "step": "Checking the database", "tables": 0, "done": 0, "rows": 0, "at": now_ms() })
                    .as_object()
                    .cloned()
                    .unwrap_or_default();
            });
            // Its own thread and runtime: the migration runner's future isn't Send.
            std::thread::spawn(move || {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt.block_on(copy_database(from, url)),
                    Err(e) => set(|m| {
                        m.insert("state".into(), json!("failed"));
                        m.insert("error".into(), json!(e.to_string()));
                    }),
                }
            });
            Json(json!({ "copy": state() })).into_response()
        }
        Some("ping") => {
            let Ok(server) = url::Url::parse(&url) else {
                return Json(json!({ "ok": false, "error": "Paste the server's address, starting with https://" })).into_response();
            };
            if server.scheme() != "https" {
                return Json(
                    json!({ "ok": false, "error": "Use the https:// address your host gave you" }),
                )
                .into_response();
            }
            let Ok(health) = server.join("/api/health") else {
                return Json(json!({ "ok": false, "error": "Paste the server's address, starting with https://" })).into_response();
            };
            let client = gtm_providers::http_builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(10))
                .build();
            let r = match client {
                Ok(c) => c.get(health).send().await.ok(),
                Err(_) => None,
            };
            Json(match r {
                Some(r) if r.status().is_success() => {
                    json!({ "ok": true, "address": server.origin().ascii_serialization() })
                }
                Some(r) => json!({ "ok": false, "error": format!("It answered {}. Is it still starting? Hosts take a few minutes the first time.", r.status().as_u16()) }),
                None => json!({ "ok": false, "error": "It didn't answer. Check the address, or wait a minute while it starts." }),
            })
            .into_response()
        }
        Some("env") => {
            let pair = random_b64(9);
            let secret = |k: &str| {
                if handover() {
                    std::env::var(k).unwrap_or_default()
                } else {
                    random_b64(32)
                }
            };
            let admin = b["adminEmail"]
                .as_str()
                .filter(|x| !x.is_empty())
                .map_or_else(|| s.user.email.clone(), str::to_owned);
            let mut env = serde_json::Map::new();
            for (k, v) in [
                (
                    "DATABASE_URL",
                    if url.is_empty() {
                        "postgresql://…".to_owned()
                    } else {
                        url.clone()
                    },
                ),
                ("APP_URL", "https://<your server's address>".into()),
                ("AUTH_MODE", "local".into()),
                ("APP_MODE", "live".into()),
                ("NODE_ENV", "production".into()),
                ("ADMIN_EMAILS", admin),
                ("PAIR_CODE", pair.clone()),
                ("ABM_SECRET_KEY", secret("ABM_SECRET_KEY")),
                ("GEN_KEYS_SECRET", secret("GEN_KEYS_SECRET")),
                // Sealed secrets v2: a live server refuses to start without its sealing keys.
                ("CONNECTIONS_SECRET_KEY", secret("CONNECTIONS_SECRET_KEY")),
                ("X_TOKEN_KEY", secret("X_TOKEN_KEY")),
            ] {
                env.insert(k.into(), json!(v));
            }
            match b["ai"].as_str() {
                Some("claude") => {
                    env.insert("SERVER_CLI".into(), json!("yes"));
                }
                Some("key") => {
                    env.insert(
                        "ANTHROPIC_API_KEY".into(),
                        json!("<your Anthropic key, or OPENAI_API_KEY / OPENROUTER_API_KEY>"),
                    );
                }
                _ => {}
            }
            Json(json!({ "env": env, "pair": pair, "sameSecrets": handover() })).into_response()
        }
        _ => super::error(StatusCode::BAD_REQUEST, "Unknown request"),
    }
}

#[cfg(test)]
mod tests {
    use super::check_address;
    #[test]
    fn addresses() {
        assert!(check_address("nope").is_some());
        assert!(check_address("postgresql://u:p@h:6543/d").is_some_and(|m| m.contains("6543")));
        assert!(check_address("postgresql://u@h:5432/d").is_some_and(|m| m.contains("password")));
        assert!(check_address("postgresql://u:p@h:5432/d").is_none());
    }
}
