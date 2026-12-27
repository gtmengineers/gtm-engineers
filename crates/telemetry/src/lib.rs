//! Anonymous usage counts to PostHog. On by default; off with the desktop menu's "Share anonymous usage", `GTM_TELEMETRY=off` or
//! `DO_NOT_TRACK=1`, and always off when no PostHog key is built in (`GTM_POSTHOG_KEY` at build or run time).
//!
//! What leaves the computer, and nothing else (`allowed` checks every event before it is sent):
//! - `app_started`: app version, operating system, chip, desktop or server.
//! - `usage`, at most once an hour: how many times each of the app's own routes was called (the route's pattern from
//!   the code, such as `POST /api/abm/linkedin/campaigns/{id}`, never the address with its ids), how many failed, and
//!   how many background jobs of each kind ran and failed.
//!
//! Sent with a random install id (table `install`), never a name, email, company, domain, text, prompt, key or address.
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

const HOST: &str = "https://us.i.posthog.com";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Keys every event carries, and the only keys allowed besides each event's own.
const COMMON: &[&str] = &[
    "app_version",
    "os",
    "arch",
    "mode",
    "$process_person_profile",
    "$lib",
];

static OFF: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Counts {
    /// "METHOD /pattern" → (calls, failed)
    routes: BTreeMap<String, (u64, u64)>,
    /// task → (ran, failed)
    jobs: BTreeMap<String, (u64, u64)>,
}
static COUNTS: LazyLock<Mutex<Counts>> = LazyLock::new(|| Mutex::new(Counts::default()));
static INSTALL: Mutex<Option<String>> = Mutex::new(None);
/// (key, host) set in code: tests point it at a fake PostHog.
static TARGET: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Send to this PostHog project and host instead of the built-in one.
pub fn set_target(key: &str, host: &str) {
    if let Ok(mut t) = TARGET.lock() {
        *t = Some((key.to_owned(), host.to_owned()));
    }
}
fn target() -> Option<(String, String)> {
    TARGET.lock().ok().and_then(|t| t.clone())
}

fn key() -> Option<String> {
    if let Some((k, _)) = target() {
        return Some(k);
    }
    std::env::var("GTM_POSTHOG_KEY")
        .ok()
        .or_else(|| option_env!("GTM_POSTHOG_KEY").map(str::to_owned))
        .filter(|k| !k.trim().is_empty())
}

/// Sending is on: a key is built in, nobody turned it off.
pub fn enabled() -> bool {
    let env_off = std::env::var("GTM_TELEMETRY")
        .is_ok_and(|v| matches!(v.to_lowercase().as_str(), "off" | "0" | "false" | "no"))
        || std::env::var("DO_NOT_TRACK").is_ok_and(|v| !v.is_empty() && v != "0");
    !OFF.load(Ordering::Relaxed) && !env_off && key().is_some()
}
/// The desktop's switch.
pub fn set_enabled(on: bool) {
    OFF.store(!on, Ordering::Relaxed);
    if !on && let Ok(mut c) = COUNTS.lock() {
        *c = Counts::default();
    }
}

/// A route pattern from the code: `/api/…` with only letters, digits, `/ _ - { }` (no dots, so no domain gets through).
fn is_pattern(p: &str) -> bool {
    p.starts_with("/api/")
        && p.len() <= 120
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/_-{}".contains(c))
}
/// A job's task name from the code.
fn is_task(t: &str) -> bool {
    !t.is_empty()
        && t.len() <= 60
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c))
}

/// One call to one of the app's routes, by its pattern (axum's `MatchedPath`).
pub fn count_route(method: &str, pattern: &str, failed: bool) {
    if !enabled() || !is_pattern(pattern) || !method.chars().all(|c| c.is_ascii_uppercase()) {
        return;
    }
    if let Ok(mut c) = COUNTS.lock() {
        let e = c.routes.entry(format!("{method} {pattern}")).or_default();
        e.0 += 1;
        e.1 += u64::from(failed);
    }
}
/// One background job finished.
pub fn count_job(task: &str, ok: bool) {
    if !enabled() || !is_task(task) {
        return;
    }
    if let Ok(mut c) = COUNTS.lock() {
        let e = c.jobs.entry(task.to_owned()).or_default();
        e.0 += 1;
        e.1 += u64::from(!ok);
    }
}

fn mode() -> String {
    match std::env::var("GTM_RUN_MODE").as_deref() {
        Ok("desktop") => "desktop".into(),
        _ => "server".into(),
    }
}
fn common() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("app_version".into(), json!(VERSION));
    m.insert("os".into(), json!(std::env::consts::OS));
    m.insert("arch".into(), json!(std::env::consts::ARCH));
    m.insert("mode".into(), json!(mode()));
    m.insert("$process_person_profile".into(), json!(false));
    m.insert("$lib".into(), json!("gtm-app"));
    m
}

/// The event is one we send, with only the fields we send.
pub fn allowed(e: &Value) -> bool {
    let Some(p) = e["properties"].as_object() else {
        return false;
    };
    let own: &[&str] = match e["event"].as_str() {
        Some("app_started") => &[],
        Some("usage") => &[
            "routes",
            "jobs",
            "route_calls",
            "route_failed",
            "jobs_ran",
            "jobs_failed",
        ],
        _ => return false,
    };
    let keys_ok = p
        .keys()
        .all(|k| COMMON.contains(&k.as_str()) || own.contains(&k.as_str()));
    let routes_ok = p.get("routes").is_none_or(|r| {
        r.as_object().is_some_and(|m| {
            m.iter().all(|(k, v)| {
                k.split_once(' ').is_some_and(|(m, pat)| {
                    m.chars().all(|c| c.is_ascii_uppercase()) && is_pattern(pat)
                }) && v
                    .as_array()
                    .is_some_and(|a| a.len() == 2 && a.iter().all(Value::is_u64))
            })
        })
    });
    let jobs_ok = p.get("jobs").is_none_or(|r| {
        r.as_object().is_some_and(|m| {
            m.iter().all(|(k, v)| {
                is_task(k)
                    && v.as_array()
                        .is_some_and(|a| a.len() == 2 && a.iter().all(Value::is_u64))
            })
        })
    });
    let scalars_ok = ["route_calls", "route_failed", "jobs_ran", "jobs_failed"]
        .iter()
        .all(|k| p.get(*k).is_none_or(Value::is_u64));
    let common_ok = p
        .get("os")
        .and_then(Value::as_str)
        .is_some_and(|o| o == std::env::consts::OS)
        && p.get("mode")
            .and_then(Value::as_str)
            .is_some_and(|m| m == "desktop" || m == "server");
    keys_ok
        && routes_ok
        && jobs_ok
        && scalars_ok
        && common_ok
        && e["distinct_id"].as_str().is_some_and(is_uuid)
}
fn is_uuid(s: &str) -> bool {
    uuid::Uuid::parse_str(s).is_ok()
}

/// The hour's counts as one `usage` event (None when nothing happened); the counts start again.
fn take_usage(id: &str) -> Option<Value> {
    let c = std::mem::take(&mut *COUNTS.lock().ok()?);
    if c.routes.is_empty() && c.jobs.is_empty() {
        return None;
    }
    let sum =
        |m: &BTreeMap<String, (u64, u64)>| m.values().fold((0, 0), |a, v| (a.0 + v.0, a.1 + v.1));
    let (rc, rf) = sum(&c.routes);
    let (jr, jf) = sum(&c.jobs);
    let mut p = common();
    p.insert(
        "routes".into(),
        json!(
            c.routes
                .iter()
                .map(|(k, v)| (k.clone(), json!([v.0, v.1])))
                .collect::<Map<_, _>>()
        ),
    );
    p.insert(
        "jobs".into(),
        json!(
            c.jobs
                .iter()
                .map(|(k, v)| (k.clone(), json!([v.0, v.1])))
                .collect::<Map<_, _>>()
        ),
    );
    p.insert("route_calls".into(), json!(rc));
    p.insert("route_failed".into(), json!(rf));
    p.insert("jobs_ran".into(), json!(jr));
    p.insert("jobs_failed".into(), json!(jf));
    Some(event("usage", id, p))
}
fn event(name: &str, id: &str, p: Map<String, Value>) -> Value {
    json!({ "event": name, "distinct_id": id, "timestamp": chrono::Utc::now().to_rfc3339(), "properties": p })
}

async fn install_id(db: Option<&sqlx::PgPool>) -> String {
    if let Some(id) = INSTALL.lock().ok().and_then(|g| g.clone()) {
        return id;
    }
    let from_db = match db {
        Some(db) => sqlx::query_scalar::<_, uuid::Uuid>(
            "insert into install default values on conflict (only_one) do update set only_one = true returning id",
        )
        .fetch_one(db)
        .await
        .ok()
        .map(|u| u.to_string()),
        None => None,
    };
    let id = from_db.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if let Ok(mut g) = INSTALL.lock() {
        *g = Some(id.clone());
    }
    id
}

async fn send(batch: Vec<Value>) {
    let Some(k) = key() else { return };
    let batch: Vec<Value> = batch.into_iter().filter(allowed).collect();
    if batch.is_empty() || !enabled() {
        return;
    }
    let host = target()
        .map(|t| t.1)
        .or_else(|| std::env::var("GTM_POSTHOG_HOST").ok())
        .unwrap_or_else(|| HOST.into());
    let http = gtm_providers::http_builder()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    if let Ok(http) = http {
        // Usage counts never get in the way: one try, errors dropped.
        let _ = http
            .post(format!("{}/batch/", host.trim_end_matches('/')))
            .json(&json!({ "api_key": k, "batch": batch }))
            .send()
            .await;
    }
}

/// Send what's counted now (the hourly tick, and when the app stops).
pub async fn flush(db: Option<&sqlx::PgPool>) {
    if !enabled() {
        return;
    }
    let id = install_id(db).await;
    if let Some(e) = take_usage(&id) {
        send(vec![e]).await;
    }
}

/// `app_started` now (when sending is on), then the counts every hour. Once per process (the desktop runs the server
/// and the worker in one); the switch is read at each tick.
pub fn start(db: Option<sqlx::PgPool>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) || key().is_none() {
        return;
    }
    tokio::spawn(async move {
        if enabled() {
            let id = install_id(db.as_ref()).await;
            send(vec![event("app_started", &id, common())]).await;
        }
        let mut t = tokio::time::interval(std::time::Duration::from_secs(3600));
        t.tick().await;
        loop {
            t.tick().await;
            flush(db.as_ref()).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(name: &str, extra: Value) -> Value {
        let mut p = common();
        for (k, v) in extra.as_object().cloned().unwrap_or_default() {
            p.insert(k, v);
        }
        event(name, "3f2b6a4e-8a52-4a43-9d38-0c1f1d2b9e11", p)
    }

    #[test]
    fn only_the_listed_events_and_fields_leave() {
        assert!(allowed(&ev("app_started", json!({}))));
        assert!(allowed(&ev(
            "usage",
            json!({ "routes": { "POST /api/abm/linkedin/campaigns/{id}": [3, 1] }, "jobs": { "search.write": [2, 0] }, "route_calls": 3 })
        )));
        // Anything personal or made up is refused.
        for bad in [
            ev("app_started", json!({ "email": "ana@nova.com" })),
            ev(
                "usage",
                json!({ "routes": { "GET /api/accounts/acme.com?q=ana@nova.com": [1, 0] } }),
            ),
            ev("usage", json!({ "routes": { "GET /settings": [1, 0] } })),
            ev(
                "usage",
                json!({ "jobs": { "write for Ana Champ": [1, 0] } }),
            ),
            ev("usage", json!({ "route_calls": "3" })),
            ev("signed_in", json!({})),
        ] {
            assert!(!allowed(&bad), "{bad}");
        }
        let mut no_id = ev("app_started", json!({}));
        no_id["distinct_id"] = json!("ana@nova.com");
        assert!(!allowed(&no_id));
    }

    #[test]
    fn real_addresses_are_never_counted() {
        assert!(is_pattern("/api/abm/flow/{id}"));
        assert!(!is_pattern("/api/abm/accounts/acme.com/people"));
        assert!(!is_pattern("/api/abm/accounts/x/people?name=Ana"));
        assert!(!is_pattern("/api/x/ana@nova.com"));
        assert!(!is_pattern("/abm/settings"));
        assert!(!is_task("write for Ana"));
    }
}
