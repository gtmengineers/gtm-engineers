//! Settings › Data source. Where outside data
//! comes from: finding companies and people, keyword and search data, competitor ads, enrichment. treg is the
//! default here; the other sources per kind are picked in the chat-first Settings (`data_sources.rs`). The company
//! pastes its own key; it's checked, kept sealed in `client_secrets` as the app keeps it (`key:treg`, so the app's
//! Settings › Keys and this read the same row), and the data client uses it for that company's calls.
//!
//! A server with its own key (`TREG_TOKEN`, the hosted app) keeps it: there the setting only shows "set up on this
//! server" and can't be changed, so no company can swap the key everyone uses.
//!
//! GET → {provider, connected, own, managed}; PUT {provider?, key}; DELETE. Owners and admins only for changes.
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_auth::member::Role;
use gtm_connections::keys::data;
use serde_json::{Value, json};

const PROVIDER: &str = "treg";

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}
/// The server has its own data key: the setting can't change it.
fn managed() -> bool {
    env("TREG_TOKEN").is_some()
}

/// The saved keys into the data client, now and every minute (a save in another process, such as the worker).
pub async fn load(db: &sqlx::PgPool) {
    if let Ok(all) = data::all(db).await {
        gtm_providers::set_saved_keys(all);
    }
    if let Ok(all) = ready_sources(db, None).await {
        gtm_providers::sources::set_all_ready_kinds(all);
    }
}

/// Which kinds each company (or just `company`) can get from a source it picked, with that source's key saved.
async fn ready_sources(
    db: &sqlx::PgPool,
    company: Option<&str>,
) -> Result<std::collections::BTreeMap<String, Vec<&'static str>>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "select workspace_id::text, name, value from client_secrets
         where (name like 'source:%' or name = any($1)) and ($2::text is null or workspace_id::text = $2)",
    )
    .bind(gtm_providers::sources::READINESS_NAMES)
    .bind(company)
    .fetch_all(db)
    .await?;
    let mut by: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        Default::default();
    for (c, name, v) in rows {
        if let Some(v) = gtm_connections::keys::secrets::read(&c, &name, &v) {
            by.entry(c).or_default().insert(name, v);
        }
    }
    Ok(by
        .into_iter()
        .map(|(c, saved)| (c, gtm_providers::sources::ready_kinds(&saved)))
        .filter(|(_, k)| !k.is_empty())
        .collect())
}

/// One company's picked sources or their keys changed: the data client knows at once.
pub async fn refresh_sources(db: &sqlx::PgPool, company: &str) {
    if let Ok(mut m) = ready_sources(db, Some(company)).await {
        gtm_providers::sources::set_ready_kinds(company, m.remove(company).unwrap_or_default());
    }
}
/// The data client reads companies' secrets from this database: their picked sources and source keys
/// (`gtm_providers::sources`), and their own data key, fresh for every call.
pub fn read_secrets_from(db: sqlx::PgPool) {
    gtm_providers::sources::set_secret_lookup(Some(std::sync::Arc::new(
        move |company: String, name: String| {
            let db = db.clone();
            Box::pin(async move {
                let got = if name == data::NAME {
                    data::get(&db, &company).await
                } else {
                    gtm_connections::keys::secrets::get(&db, &company, &name).await
                };
                got.ok().flatten()
            })
        },
    )));
}
pub fn keep_loaded(db: sqlx::PgPool) {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ON.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    read_secrets_from(db.clone());
    tokio::spawn(async move {
        loop {
            load(&db).await;
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

async fn view(api: &Api, company: &str) -> Result<Value, sqlx::Error> {
    let own = data::all(&api.db).await?.contains_key(company);
    Ok(
        json!({ "provider": PROVIDER, "connected": managed() || own, "own": own, "managed": managed() }),
    )
}

pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match view(&api, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't load · try again"),
    }
}

pub async fn put(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change this",
        );
    }
    if managed() {
        return error(StatusCode::CONFLICT, "Data is set up on this server");
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if b.get("provider")
        .and_then(Value::as_str)
        .is_some_and(|p| p != PROVIDER)
    {
        return error(
            StatusCode::BAD_REQUEST,
            "That data source isn't available yet",
        );
    }
    let key = b
        .get("key")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_owned());
    let Some(key) =
        key.filter(|k| (8..=300).contains(&k.len()) && !k.contains(char::is_whitespace))
    else {
        return error(StatusCode::BAD_REQUEST, "Paste the whole key");
    };
    // A free check that the key works before saving it.
    let works = match gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        api.data_base.clone(),
        Some(key.clone()),
        Default::default(),
    ) {
        Ok(p) => p.key_works().await,
        Err(_) => false,
    };
    if !works {
        return error(
            StatusCode::BAD_REQUEST,
            "That key didn't work · check it and paste it again",
        );
    }
    if data::save(&api.db, &m.company_id, &key).await.is_err() {
        return error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't save · try again");
    }
    gtm_providers::set_saved_key(&m.company_id, Some(key));
    match view(&api, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't load · try again"),
    }
}

pub async fn delete(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change this",
        );
    }
    if data::remove(&api.db, &m.company_id).await.is_err() {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Couldn't remove · try again",
        );
    }
    gtm_providers::set_saved_key(&m.company_id, None);
    match view(&api, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Couldn't load · try again"),
    }
}
