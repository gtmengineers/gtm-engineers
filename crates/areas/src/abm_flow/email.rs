//! The customer's sending tools (Instantly, Smartlead) and their campaigns, for ABM's "Emails from plays"
//! (Node `engine/destinations.ts` listDestinations + listCampaigns, and the sender's key lookups). Read-only.

use crate::abm_linkedin::util::{cut, js_str};
use serde_json::{Value, json};
use sqlx::PgPool;

fn is_mock() -> bool {
    std::env::var("PROVIDER_MODE").ok().as_deref() == Some("mock") && !gtm_providers::app_live()
}
fn app_name(app: &str) -> &'static str {
    if app == "smartlead" {
        "Smartlead"
    } else {
        "Instantly"
    }
}
fn instantly_status(s: &str) -> Option<&'static str> {
    Some(match s {
        "0" => "Draft",
        "1" | "4" => "Active",
        "2" => "Paused",
        "3" => "Completed",
        "-1" => "Mailboxes need attention",
        "-2" => "Paused by bounce protection",
        "-99" => "Suspended",
        _ => return None,
    })
}

async fn secret(db: &PgPool, ws: &str, name: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(db, ws, name)
        .await
        .ok()
        .flatten()
}

async fn instantly_campaigns(http: &reqwest::Client, key: &str) -> Result<Vec<Value>, String> {
    let base = std::env::var("INSTANTLY_BASE_URL")
        .unwrap_or_else(|_| "https://api.instantly.ai/api/v2".into());
    let mut out: Vec<Value> = vec![];
    let mut after: Option<String> = None;
    loop {
        let mut url = format!("{base}/campaigns?limit=100");
        if let Some(a) = &after {
            url.push_str(&format!(
                "&starting_after={}",
                url::form_urlencoded::byte_serialize(a.as_bytes()).collect::<String>()
            ));
        }
        let mut attempt = 0;
        let j = loop {
            let res = http
                .get(&url)
                .header("authorization", format!("Bearer {key}"))
                .timeout(std::time::Duration::from_secs(60))
                .send()
                .await
                .map_err(|_| "fetch failed".to_owned())?;
            let status = res.status().as_u16();
            if status == 429 && attempt < 4 {
                let wait = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .filter(|s| *s > 0)
                    .map_or(1500 * 2u64.pow(attempt), |s| s * 1000)
                    .min(30_000);
                tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                attempt += 1;
                continue;
            }
            let text = res.text().await.unwrap_or_default();
            let j: Value = if text.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&text).unwrap_or_else(|_| json!({ "message": text }))
            };
            if status == 401 || status == 403 {
                return Err("Instantly didn't accept this API key. Make a new key in Instantly › Settings › Integrations › API, with all scopes, and paste it again.".into());
            }
            if !(200..300).contains(&status) {
                let m = [&j["message"], &j["error"]]
                    .into_iter()
                    .find(|v| !v.is_null())
                    .map(js_str)
                    .unwrap_or_else(|| status.to_string());
                return Err(format!("Instantly said: {}", cut(&m, 200)));
            }
            break j;
        };
        out.extend(j["items"].as_array().cloned().unwrap_or_default());
        after = j["next_starting_after"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if after.is_none() || out.len() >= 1000 {
            break;
        }
    }
    out.truncate(1000);
    Ok(out
        .iter()
        .map(|c| {
            let st = js_str(&c["status"]);
            let status = instantly_status(&st).map_or_else(|| if c["status"].is_null() { String::new() } else { st.clone() }, str::to_owned);
            let name = if c["name"].is_null() { js_str(&c["id"]) } else { js_str(&c["name"]) };
            json!({ "id": js_str(&c["id"]), "name": name, "status": status, "active": c["status"] == 1 || c["status"] == 4 })
        })
        .collect())
}

async fn smartlead_campaigns(http: &reqwest::Client, key: &str) -> Result<Vec<Value>, String> {
    let base = std::env::var("SMARTLEAD_BASE_URL")
        .unwrap_or_else(|_| "https://server.smartlead.ai/api/v1".into());
    let base = base.trim_end_matches('/');
    let url = format!(
        "{base}/campaigns?api_key={}",
        crate::abm_linkedin::util::encode_uri_component(key)
    );
    let res = http
        .get(url)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .map_err(|_| "fetch failed".to_owned())?;
    let status = res.status().as_u16();
    let j: Value = res.json().await.unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let m = [&j["message"], &j["error"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map(js_str)
            .unwrap_or_default();
        return Err(format!("Smartlead refused: {status} {}", cut(&m, 200)));
    }
    let list = [&j, &j["items"], &j["campaigns"], &j["data"]]
        .into_iter()
        .find_map(|v| v.as_array().cloned())
        .unwrap_or_default();
    Ok(list
        .iter()
        .map(|c| json!({ "id": js_str(&c["id"]), "name": if c["name"].is_null() { js_str(&c["id"]) } else { js_str(&c["name"]) } }))
        .collect())
}

/// `{ tools: [{ app, name, campaigns, error? }] }` for one workspace.
pub async fn email_tools(db: &PgPool, http: &reqwest::Client, ws: &str) -> Vec<Value> {
    let mut apps: Vec<&str> = vec![];
    if is_mock() {
        let conns: Option<Value> = sqlx::query_scalar(
            "select connections from outbound_settings where workspace_id::text = $1",
        )
        .bind(ws)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        for app in ["smartlead", "instantly"] {
            if conns
                .as_ref()
                .is_some_and(|c| crate::abm_linkedin::util::truthy(&c[app]))
            {
                apps.push(app);
            }
        }
    } else {
        if secret(db, ws, "INSTANTLY_API_KEY").await.is_some() {
            apps.push("instantly");
        }
        if secret(db, ws, "SMARTLEAD_API_KEY").await.is_some() {
            apps.push("smartlead");
        }
    }
    let mut tools = vec![];
    for app in apps {
        let got: Result<Vec<Value>, String> = if is_mock() {
            Ok(if app == "instantly" {
                vec![
                    json!({ "id": "c1a7e2d0-0000-4000-8000-000000000001", "name": "Q4 outbound", "status": "Active", "active": true }),
                    json!({ "id": "c1a7e2d0-0000-4000-8000-000000000002", "name": "Hiring signals", "status": "Paused", "active": false }),
                ]
            } else {
                vec![
                    json!({ "id": "101", "name": "Q4 outbound" }),
                    json!({ "id": "102", "name": "Founders, cold" }),
                ]
            })
        } else if app == "instantly" {
            match secret(db, ws, "INSTANTLY_API_KEY").await {
                Some(k) => instantly_campaigns(http, &k).await,
                None => Err("Connect Instantly with your API key".into()),
            }
        } else {
            match secret(db, ws, "SMARTLEAD_API_KEY").await {
                Some(k) => smartlead_campaigns(http, &k).await,
                None => Err("Smartlead isn't connected".into()),
            }
        };
        tools.push(match got {
            Ok(c) => json!({ "app": app, "name": app_name(app), "campaigns": c }),
            Err(e) => {
                json!({ "app": app, "name": app_name(app), "campaigns": [], "error": cut(&e, 160) })
            }
        });
    }
    tools
}
