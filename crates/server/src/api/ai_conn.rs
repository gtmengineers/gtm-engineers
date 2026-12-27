//! `/api/ai`: the signed-in person's own AI (the app's app/api/ai/route.ts, pipeline/ai/connections.ts and keys.ts).
//! GET → Claude and ChatGPT sign-in status, which one writes, and their own API key (never the key itself). POST
//! { action }: prefer | cancel | logout, and their own key: key_save { provider, key, model? } (checked by listing its
//! models, then sealed) | key_models | key_model { model } | key_remove.
//!
//! Signing Claude Code or Codex in on a hosted AI machine (start | check | code | token) needs a machine host, which
//! this server doesn't run: those answer "Connecting your AI isn't ready yet" (409), as the app does with no host.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_linkedin::util::{abm_key_from_env, seal, unseal};
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::Row;

const PROVIDERS: [&str; 2] = ["claude", "chatgpt"];
const NOT_READY: &str = "Connecting your AI isn't ready yet";
const ISO: &str = "'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'";

fn key_name(p: &str) -> &'static str {
    match p {
        "anthropic" => "Anthropic",
        "openai" => "OpenAI",
        _ => "OpenRouter",
    }
}
fn is_key_provider(p: &Value) -> bool {
    matches!(p.as_str(), Some("anthropic" | "openai" | "openrouter"))
}

fn blank(p: &str) -> Value {
    json!({ "provider": p, "status": "not_connected", "plan": null, "account": null, "login_url": null, "login_code": null,
            "connected_at": null, "last_ok_at": null, "last_error": null })
}
fn iso(col: &str) -> String {
    format!("to_char({col} at time zone 'utc', {ISO})")
}

/// The person's key, without the key: provider, last 4 characters, model, when added, last worked, last refusal.
async fn get_key(api: &Api, user: &str) -> Value {
    sqlx::query_scalar::<_, Value>(&format!(
        "select json_build_object('provider', provider, 'hint', hint, 'model', model, 'added_at', {}, 'last_ok_at', {}, 'last_error', last_error) from ai_keys where user_id = $1",
        iso("added_at"),
        iso("last_ok_at")
    ))
    .bind(user)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null)
}

/// The writer word for a desktop engine: Claude Code is "claude", Codex (the ChatGPT plan) "chatgpt", any other AI on
/// the Mac "desktop".
pub fn desktop_writer(engine: &str) -> &'static str {
    match engine {
        "claude" => "claude",
        "codex" => "chatgpt",
        _ => "desktop",
    }
}

/// The first ready AI on this Mac (engine id, its name), from the desktop's AI bridge (GTM_DESKTOP=1 and
/// AI_BASE_URL); None off the desktop, or when none is signed in.
async fn desktop_ai() -> Option<(String, String)> {
    let base = std::env::var("AI_BASE_URL").unwrap_or_default();
    if std::env::var("GTM_DESKTOP").as_deref() != Ok("1") || base.is_empty() {
        return None;
    }
    desktop_ai_at(&base, &std::env::var("AI_API_KEY").unwrap_or_default()).await
}

/// [`desktop_ai`] against a bridge at `base` (its `/models` lists only signed-in AIs, first the one picked).
pub async fn desktop_ai_at(base: &str, key: &str) -> Option<(String, String)> {
    let v: Value = gtm_providers::http()
        .get(format!("{}/models", base.trim_end_matches('/')))
        .bearer_auth(key)
        .timeout(std::time::Duration::from_secs(4))
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let first = v["data"].as_array()?.first()?;
    let id = first["id"].as_str()?;
    let engine = id.split(':').next().unwrap_or("").to_owned();
    let name = first["name"]
        .as_str()
        .and_then(|n| n.split(" · ").next())
        .unwrap_or("")
        .to_owned();
    (!engine.is_empty()).then_some((engine, name))
}

/// What Settings › Your AI shows (the app's `view`).
async fn view(api: &Api, user: &str, company: &str) -> Result<Value, sqlx::Error> {
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select json_build_object('provider', provider, 'status', status, 'plan', plan, 'account', account, 'login_url', login_url, 'login_code', login_code,
            'connected_at', {}, 'last_ok_at', {}, 'last_error', last_error, 'updated_at', {}) from (
           select distinct on (provider) * from ai_connections where user_id = $1 order by provider, (company_id::text = $2) desc, updated_at desc) x",
        iso("connected_at"),
        iso("last_ok_at"),
        iso("updated_at")
    ))
    .bind(user)
    .bind(company)
    .fetch_all(&api.db)
    .await?;
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let mut by: Map<String, Value> = PROVIDERS
        .iter()
        .map(|p| ((*p).to_owned(), blank(p)))
        .collect();
    for r in &rows {
        let p = js::string(&r["provider"]);
        if !PROVIDERS.contains(&p.as_str()) {
            continue;
        }
        let mut row = r.clone();
        if r["status"] == "signing_in" {
            let updated = js::parse_date(r["updated_at"].as_str().unwrap_or("")).unwrap_or(now);
            // No sign-in runs on this server, so one left "signing in" offers Try again.
            row["status"] = json!("error");
            row["last_error"] = json!(if now - updated > 30.0 * 60_000.0 {
                "That sign-in timed out · start again"
            } else {
                "Sign-in didn't finish · try again"
            });
        }
        by.insert(p, row);
    }
    let prefer: String = sqlx::query_scalar(
        "select prefer from ai_prefs where user_id = $1 and company_id::text = $2",
    )
    .bind(user)
    .bind(company)
    .fetch_optional(&api.db)
    .await?
    .unwrap_or_else(|| "claude".into());
    let other = if prefer == "claude" {
        "chatgpt"
    } else {
        "claude"
    };
    let writer = [prefer.as_str(), other]
        .into_iter()
        .find(|p| by.get(*p).is_some_and(|r| r["status"] == "connected"))
        .map(str::to_owned);
    let any_ever = rows
        .iter()
        .any(|r| r["status"] == "disconnected" || r["status"] == "error");
    // Never the sign-in code or link once the person isn't signing in.
    for p in PROVIDERS {
        if let Some(r) = by.get_mut(p)
            && r["status"] != "signing_in"
        {
            r["login_url"] = Value::Null;
            r["login_code"] = Value::Null;
        }
    }
    let key = get_key(api, user).await;
    let key_on = !key.is_null() && key["last_error"].is_null();
    // On the Mac: the person's own Claude Code / Codex through the app's AI bridge answers too (chats run there), so
    // a signed-in CLI is a writer even with nothing connected here ("Connect your AI" while Claude Code
    // was signed in).
    let desktop = if key_on || writer.is_some() {
        None
    } else {
        desktop_ai().await
    };
    let writer = if key_on {
        json!("key")
    } else if let Some(w) = writer.as_deref() {
        Value::from(w)
    } else if let Some((engine, _)) = &desktop {
        json!(desktop_writer(engine))
    } else {
        Value::Null
    };
    let desktop_v = desktop
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .unwrap_or(Value::Null);
    Ok(json!({
        "desktop": desktop_v,
        "claude": by.get("claude").cloned().unwrap_or(Value::Null),
        "chatgpt": by.get("chatgpt").cloned().unwrap_or(Value::Null),
        "prefer": prefer,
        "writer": writer,
        "waiting": !key_on && writer.is_null() && (any_ever || !key.is_null()),
        "key": key,
    }))
}

/// GET /api/ai
pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match view(&api, &m.user.id, &m.company_id).await {
        Ok(v) => {
            let mut o = Map::new();
            o.insert("ready".into(), json!(false));
            if let Value::Object(x) = v {
                o.extend(x);
            }
            Json(Value::Object(o)).into_response()
        }
        Err(e) => {
            eprintln!("[api/ai] {e}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                super::public::PLAIN_ERROR,
            )
        }
    }
}

/// A key the provider refused: the person's to fix, shown next to the field.
struct Refused(String);
enum KeyErr {
    Refused(Refused),
    /// The provider's own words (busy, an error), 502.
    Said(String),
}

use gtm_areas::b::ai::base;
async fn fail(p: &str, r: reqwest::Response) -> KeyErr {
    let status = r.status().as_u16();
    let body = r.text().await.unwrap_or_default();
    match gtm_areas::b::ai::key_fail(p, status, &body) {
        gtm_areas::b::ai::KeyFail::Refused(why) => KeyErr::Refused(Refused(why)),
        gtm_areas::b::ai::KeyFail::Said(why) => KeyErr::Said(why),
    }
}
fn with_key(req: reqwest::RequestBuilder, p: &str, key: &str) -> reqwest::RequestBuilder {
    if p == "anthropic" {
        req.header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
    } else {
        req.header("authorization", format!("Bearer {key}"))
    }
}

/// The models a key can use, newest first, and the one we'd pick (listing models is free, so it also checks the key).
async fn list_models(p: &str, key: &str) -> Result<(Vec<Value>, String), KeyErr> {
    let http = gtm_providers::http_builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| KeyErr::Said(e.to_string()))?;
    let down = |_| {
        KeyErr::Said(format!(
            "{} didn't answer · try again in a minute",
            key_name(p)
        ))
    };
    if p == "openrouter" {
        let r = with_key(http.get(format!("{}/key", base(p))), p, key)
            .send()
            .await
            .map_err(down)?;
        if !r.status().is_success() {
            return Err(fail(p, r).await);
        }
    }
    let q = if p == "anthropic" { "?limit=100" } else { "" };
    let r = with_key(http.get(format!("{}/models{q}", base(p))), p, key)
        .send()
        .await
        .map_err(down)?;
    if !r.status().is_success() {
        return Err(fail(p, r).await);
    }
    let j: Value = r.json().await.unwrap_or(Value::Null);
    static TEXT_OPENAI: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^(gpt-|o\d|chatgpt-)").expect("re"));
    static NOT_CHAT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"audio|realtime|tts|transcribe|image|search|embedding|instruct|moderation|codex|computer|deep-research|dall-e|whisper").expect("re")
    });
    static DATED: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\d{4}-\d{2}-\d{2}").expect("re"));
    let mut models: Vec<(String, String, f64)> = j["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            let id = js::string(&m["id"]);
            let name = [&m["display_name"], &m["name"]]
                .into_iter()
                .find(|v| !v.is_null())
                .map_or_else(|| id.clone(), js::string);
            let at = if m["created"].is_null() {
                js::parse_date(m["created_at"].as_str().unwrap_or("")).map_or(0.0, |t| t / 1000.0)
            } else {
                js::to_number(&m["created"])
            };
            (id, name, if at.is_finite() { at } else { 0.0 })
        })
        .collect();
    if p == "openai" {
        models.retain(|m| {
            TEXT_OPENAI.is_match(&m.0) && !NOT_CHAT.is_match(&m.0) && !DATED.is_match(&m.0)
        });
    }
    models.sort_by(|a, b| b.2.total_cmp(&a.2));
    if p == "openrouter" {
        static WEAK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"(?i)mini|nano|flash|lite|free|preview|beta").expect("re")
        });
        let pick = |re: &str| {
            let re = regex::Regex::new(re).ok()?;
            models
                .iter()
                .find(|m| re.is_match(&m.0) && !WEAK.is_match(&m.0))
                .cloned()
        };
        models = [
            pick(r"^anthropic/claude-sonnet"),
            pick(r"^anthropic/claude-opus"),
            pick(r"^openai/gpt-\d"),
            pick(r"^google/gemini-[\d.]+-pro"),
        ]
        .into_iter()
        .flatten()
        .collect();
    }
    let rec = match p {
        "anthropic" => models.iter().find(|m| m.0.contains("sonnet")),
        "openai" => models.iter().find(|m| {
            m.0.starts_with("gpt-")
                && m.0[4..].starts_with(|c: char| c.is_ascii_digit())
                && !m.0.contains("mini")
                && !m.0.contains("nano")
        }),
        _ => models.iter().find(|m| m.0.contains("claude-sonnet")),
    }
    .or(models.first())
    .map(|m| m.0.clone())
    .unwrap_or_default();
    Ok((
        models
            .into_iter()
            .map(|(id, name, _)| json!({ "id": id, "name": name }))
            .collect(),
        rec,
    ))
}

/// POST /api/ai { action, provider?, key?, model? }
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let p = &b["provider"];
    let is_p = matches!(p.as_str(), Some("claude" | "chatgpt"));
    let (user, company) = (m.user.id.as_str(), m.company_id.as_str());
    let ok = || Json(json!({ "ok": true })).into_response();
    let db_fail = |e: sqlx::Error| {
        eprintln!("[api/ai] {e}");
        error(
            StatusCode::INTERNAL_SERVER_ERROR,
            super::public::PLAIN_ERROR,
        )
    };
    match b["action"].as_str() {
        Some("start" | "check") if is_p => return error(StatusCode::CONFLICT, NOT_READY),
        Some("code") if b["code"].is_string() => return error(StatusCode::CONFLICT, NOT_READY),
        Some("token") if b["token"].is_string() => return error(StatusCode::CONFLICT, NOT_READY),
        Some("prefer") if is_p => {
            let r = sqlx::query("insert into ai_prefs (user_id, company_id, prefer) values ($1, $2::uuid, $3) on conflict (user_id, company_id) do update set prefer = excluded.prefer")
                .bind(user).bind(company).bind(p.as_str()).execute(&api.db).await;
            return r.map_or_else(db_fail, |_| ok());
        }
        // No AI machine here: nothing signed in to keep or delete, so the connection reads "not connected".
        Some("cancel" | "logout") if is_p => {
            let r = sqlx::query("update ai_connections set status = 'not_connected', last_error = null, login_url = null, login_code = null, updated_at = now() where user_id = $1 and provider = $2")
                .bind(user).bind(p.as_str()).execute(&api.db).await;
            return r.map_or_else(db_fail, |_| ok());
        }
        Some("key_save") if is_key_provider(p) && b["key"].is_string() => {
            let p = p.as_str().unwrap_or("");
            let key = b["key"].as_str().unwrap_or("").trim().to_owned();
            if key.encode_utf16().count() < 20 || key.chars().any(char::is_whitespace) {
                return error(
                    StatusCode::BAD_REQUEST,
                    &format!(
                        "That doesn't look like a {} key · copy it again",
                        key_name(p)
                    ),
                );
            }
            let (models, rec) = match list_models(p, &key).await {
                Ok(x) => x,
                Err(e) => return key_err(e),
            };
            let chosen = b["model"]
                .as_str()
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map_or(rec, str::to_owned);
            if chosen.is_empty() {
                return error(
                    StatusCode::BAD_GATEWAY,
                    &format!("{} didn't list any models this key can use", key_name(p)),
                );
            }
            let Ok(sealed) = seal(
                &abm_key_from_env(),
                &gtm_areas::b::ai::key_ctx(user, p),
                &json!(key),
            ) else {
                return error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    super::public::PLAIN_ERROR,
                );
            };
            let hint: String = key
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let r = sqlx::query("insert into ai_keys (user_id, provider, key_sealed, hint, model, added_at, last_ok_at, last_error) values ($1, $2, $3, $4, $5, now(), now(), null)
                on conflict (user_id) do update set provider = excluded.provider, key_sealed = excluded.key_sealed, hint = excluded.hint, model = excluded.model,
                  added_at = now(), last_ok_at = now(), last_error = null")
                .bind(user).bind(p).bind(sealed).bind(hint).bind(&chosen).execute(&api.db).await;
            if let Err(e) = r {
                return db_fail(e);
            }
            // Work in this company that waited for a writer starts again.
            let held: Vec<String> = sqlx::query_scalar("select distinct c.table_id::text from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'on_hold'")
                .bind(company).fetch_all(&api.db).await.unwrap_or_default();
            for t in held {
                let _ = gtm_engine::report::perform_action(&api.db, &t, "resume", "ui").await;
            }
            return Json(json!({ "models": models, "model": chosen })).into_response();
        }
        Some("key_models") => {
            let r =
                sqlx::query("select provider, key_sealed, model from ai_keys where user_id = $1")
                    .bind(user)
                    .fetch_optional(&api.db)
                    .await;
            let row = match r {
                Ok(r) => r,
                Err(e) => return db_fail(e),
            };
            let usable = row.and_then(|r| {
                let key = unseal(
                    &abm_key_from_env(),
                    &gtm_areas::b::ai::key_ctx(user, &r.get::<String, _>("provider")),
                    Some(r.get::<String, _>("key_sealed").as_str()),
                )?
                .as_str()?
                .to_owned();
                Some((
                    r.get::<String, _>("provider"),
                    key,
                    r.get::<String, _>("model"),
                ))
            });
            let Some((p, key, model)) = usable else {
                return Json(Value::Null).into_response();
            };
            return match list_models(&p, &key).await {
                Ok((models, _)) => {
                    Json(json!({ "models": models, "model": model })).into_response()
                }
                Err(e) => key_err(e),
            };
        }
        Some("key_model") if b["model"].as_str().is_some_and(|x| !x.trim().is_empty()) => {
            let model = js::slice(b["model"].as_str().unwrap_or("").trim(), 200);
            let r = sqlx::query("update ai_keys set model = $2 where user_id = $1")
                .bind(user)
                .bind(model)
                .execute(&api.db)
                .await;
            return r.map_or_else(db_fail, |_| ok());
        }
        Some("key_remove") => {
            let r = sqlx::query("delete from ai_keys where user_id = $1")
                .bind(user)
                .execute(&api.db)
                .await;
            return r.map_or_else(db_fail, |_| ok());
        }
        _ => {}
    }
    error(StatusCode::BAD_REQUEST, "Unknown request")
}

fn key_err(e: KeyErr) -> Response {
    match e {
        KeyErr::Refused(Refused(why)) => error(StatusCode::BAD_REQUEST, &why),
        KeyErr::Said(why) => error(StatusCode::BAD_GATEWAY, &why),
    }
}

#[cfg(test)]
mod desktop_tests {
    use super::*;

    /// On the Mac, a signed-in Claude Code counts as the person's AI (Search said "Connect your AI").
    #[tokio::test]
    async fn a_signed_in_cli_on_the_mac_is_a_writer() {
        let app = axum::Router::new().route(
            "/v1/models",
            axum::routing::get(|| async {
                Json(json!({ "object": "list", "data": [
                    { "id": "claude:claude-sonnet-5-5", "object": "model", "name": "Claude Code · Sonnet 5.5" },
                    { "id": "codex:gpt-5", "object": "model", "name": "Codex · GPT-5" } ] }))
            }),
        );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let at = l.local_addr().expect("addr");
        tokio::spawn(async move { axum::serve(l, app).await.ok() });
        let got = desktop_ai_at(&format!("http://{at}/v1"), "k").await;
        assert_eq!(got, Some(("claude".into(), "Claude Code".into())));
        assert_eq!(desktop_writer("claude"), "claude");
        assert_eq!(desktop_writer("codex"), "chatgpt");
        assert_eq!(desktop_writer("google"), "desktop");
        // Nothing signed in: no writer from the Mac.
        assert_eq!(desktop_ai_at("http://127.0.0.1:9/v1", "k").await, None);
    }
}
