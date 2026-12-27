//! Sealed secrets v2, the one-time pass (security plan item 15): every stored secret still sealed the old way (v1,
//! with a key being rotated out, or plain text where a secret belongs) is sealed again with the current key, tied to
//! its row. Runs in the background when the server starts (desktop and server alike; the worker shares the work
//! safely: each row is written only if it still holds what was read). Idempotent: a second run changes nothing.
//! Logs a count, never a value.

use gtm_auth::sealed::{Keys, Purpose, looks_sealed};
use gtm_connections::keys::{NAME as COMPOSIO, ctx as secret_ctx, data::OLD_NAME as TREG_OLD};
use serde_json::Value;
use sqlx::PgPool;

/// The value sealed again, when it needs it (None: already current, or it doesn't open; never guessed).
fn fresh(keys: &Keys, ctx: &str, stored: &str) -> Option<String> {
    if stored.is_empty() {
        return None;
    }
    let o = keys.open(ctx, stored)?;
    if !o.stale {
        return None;
    }
    keys.seal(ctx, &o.plain).ok()
}

/// Names in `client_secrets` sealed with the connections key, as raw text.
fn connections_name(name: &str) -> bool {
    name == COMPOSIO || name == "COMPOSIO_WEBHOOK_SECRET" || name == TREG_OLD
}

/// Plain-text rows from before sealing: sealed the way their reader expects (raw for the connections key, a JSON
/// string for everything else).
fn seal_plain(keys: &Keys, ctx: &str, name: &str, plain: &str) -> Option<String> {
    if connections_name(name) {
        keys.seal(ctx, plain.as_bytes()).ok()
    } else {
        keys.seal(ctx, Value::String(plain.to_owned()).to_string().as_bytes())
            .ok()
    }
}

/// One pass over every table that holds sealed values. Returns how many were sealed again.
pub async fn run(db: &PgPool) -> Result<u64, sqlx::Error> {
    run_with(db, &|k| std::env::var(k).ok()).await
}

/// [`run`] with the settings from `get` (tests).
pub async fn run_with(
    db: &PgPool,
    get: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<u64, sqlx::Error> {
    let abm = Keys::from_lookup(Purpose::Abm, get);
    let conn = Keys::from_lookup(Purpose::Connections, get);
    let x = Keys::from_lookup(Purpose::X, get);
    let gen_keys = Keys::from_lookup(Purpose::Gen, get);
    let meta = Keys::from_lookup(Purpose::Meta, get);
    let wp = Keys::from_lookup(Purpose::Wp, get);
    let mut n = 0u64;

    // client_secrets: every company's saved keys and tokens.
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "select workspace_id::text, name, value from client_secrets where value <> '' and value not like 'v2.%'",
    )
    .fetch_all(db)
    .await?;
    for (co, name, v) in rows {
        let here = secret_ctx(&co, &name);
        let keys = if connections_name(&name) { &conn } else { &abm };
        let now = if looks_sealed(&v) {
            fresh(keys, &here, &v)
        } else {
            seal_plain(keys, &here, &name, &v)
        };
        if let Some(now) = now {
            n += sqlx::query("update client_secrets set value = $4 where workspace_id::text = $1 and name = $2 and value = $3")
                .bind(&co).bind(&name).bind(&v).bind(now).execute(db).await?.rows_affected();
        }
    }
    // Rows sealed v2 with a key being rotated out.
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "select workspace_id::text, name, value from client_secrets where value like 'v2.%'",
    )
    .fetch_all(db)
    .await?;
    for (co, name, v) in rows {
        let keys = if connections_name(&name) { &conn } else { &abm };
        if let Some(now) = fresh(keys, &secret_ctx(&co, &name), &v) {
            n += sqlx::query("update client_secrets set value = $4 where workspace_id::text = $1 and name = $2 and value = $3")
                .bind(&co).bind(&name).bind(&v).bind(now).execute(db).await?.rows_affected();
        }
    }

    // One sealed column per row: (select of key columns + value, ctx, keys, update).
    struct Simple<'a> {
        select: &'a str,
        update: &'a str,
        ctx: fn(&[String]) -> String,
        keys: &'a Keys,
    }
    let simple = [
        Simple {
            select: "select company_id::text, sealed from abm_linkedin where sealed is not null",
            update: "update abm_linkedin set sealed = $3 where company_id::text = $1 and sealed = $2",
            ctx: |k| format!("abm_linkedin|{}", k[0]),
            keys: &abm,
        },
        Simple {
            select: "select company_id::text, provider, sealed from abm_providers where sealed is not null",
            update: "update abm_providers set sealed = $4 where company_id::text = $1 and provider = $2 and sealed = $3",
            ctx: |k| format!("abm_providers|{}|{}", k[0], k[1]),
            keys: &abm,
        },
        Simple {
            select: "select company_id::text, sealed from meta_access",
            update: "update meta_access set sealed = $3 where company_id::text = $1 and sealed = $2",
            ctx: |k| gtm_areas::meta::publish::ctx(&k[0]),
            keys: &meta,
        },
        Simple {
            select: "select workspace_id::text, app, name, sealed from own_accounts",
            update: "update own_accounts set sealed = $5 where workspace_id::text = $1 and app = $2 and name = $3 and sealed = $4",
            ctx: |k| {
                format!(
                    "own_accounts|{}|{}|{}",
                    k[0].to_ascii_lowercase(),
                    k[1],
                    k[2]
                )
            },
            keys: &abm,
        },
        Simple {
            select: "select company_id::text, id, hook_sealed from agent_triggers where hook_sealed is not null",
            update: "update agent_triggers set hook_sealed = $4 where company_id::text = $1 and id = $2 and hook_sealed = $3",
            ctx: |k| gtm_areas::b::triggers::hook_ctx(&k[0], &k[1]),
            keys: &abm,
        },
        Simple {
            select: "select key, value from install_settings",
            update: "update install_settings set value = $3 where key = $1 and value = $2",
            ctx: |k| gtm_areas::b::mail::install_ctx(&k[0]),
            keys: &abm,
        },
        Simple {
            select: "select user_id, provider, key_sealed from ai_keys",
            update: "update ai_keys set key_sealed = $4 where user_id = $1 and provider = $2 and key_sealed = $3",
            ctx: |k| gtm_areas::b::ai::key_ctx(&k[0], &k[1]),
            keys: &abm,
        },
        Simple {
            select: "select workspace_id, sealed from x_import_tokens",
            update: "update x_import_tokens set sealed = $3 where workspace_id = $1 and sealed = $2",
            ctx: |k| format!("x_import_tokens|{}", k[0]),
            keys: &x,
        },
    ];
    for t in &simple {
        let rows = sqlx::query(t.select).fetch_all(db).await?;
        for r in rows {
            use sqlx::Row;
            let cols: Vec<String> = (0..r.len()).map(|i| r.get::<String, _>(i)).collect();
            let (key, v) = cols.split_at(cols.len() - 1);
            let Some(now) = fresh(t.keys, &(t.ctx)(key), &v[0]) else {
                continue;
            };
            let mut q = sqlx::query(t.update);
            for k in key {
                q = q.bind(k);
            }
            n += q.bind(&v[0]).bind(now).execute(db).await?.rows_affected();
        }
    }

    // WordPress: the password inside the company's `search_wordpress` state.
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "select company_id, doc from company_state where key = 'search_wordpress' and doc ? 'sealed'",
    )
    .fetch_all(db)
    .await?;
    for (co, doc) in rows {
        let Some(v) = doc["sealed"].as_str() else {
            continue;
        };
        if let Some(now) = fresh(&wp, &format!("company_state|{co}|search_wordpress"), v) {
            let mut d = doc.clone();
            d["sealed"] = Value::String(now);
            n += sqlx::query("update company_state set doc = $3 where company_id = $1 and key = 'search_wordpress' and doc = $2")
                .bind(&co).bind(&doc).bind(&d).execute(db).await?.rows_affected();
        }
    }

    // Own media keys: one sealed key per provider inside the company's `gen_keys` doc.
    let rows: Vec<(String, String)> = sqlx::query_as("select company_id, doc from gen_keys")
        .fetch_all(db)
        .await?;
    for (co, raw) in rows {
        let Ok(mut d) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let mut changed = false;
        if let Some(keys) = d["keys"].as_object_mut() {
            for (p, k) in keys.iter_mut() {
                let Some(v) = k["sealed"].as_str() else {
                    continue;
                };
                if let Some(now) = fresh(&gen_keys, &gtm_areas::gads::keys::gen_ctx(&co, p), v) {
                    k["sealed"] = Value::String(now);
                    changed = true;
                }
            }
        }
        if changed {
            n += sqlx::query("update gen_keys set doc = $3, updated_at = now() where company_id = $1 and doc = $2")
                .bind(&co).bind(&raw).bind(d.to_string()).execute(db).await?.rows_affected();
        }
    }
    Ok(n)
}

/// The pass in the background, with one line saying how many were sealed again.
pub fn start(db: PgPool) {
    tokio::spawn(async move {
        match run(&db).await {
            Ok(0) => {}
            Ok(n) => {
                eprintln!("gtm-server: sealed {n} stored secret(s) again with the current key")
            }
            Err(e) => eprintln!("gtm-server: resealing stored secrets: {e}"),
        }
    });
}
