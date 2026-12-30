//! HubSpot on the customer's own service key (HubSpot › Development › Keys › Service keys): read straight from HubSpot,
//! none of it through Composio, so a CRM of any size can be copied for free. Only the warehouse reads with it. The key is
//! sealed like every other, checked before it is saved, never sent back or logged.

use crate::proxy::{ProxyError, Raw, Req};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::time::Duration;

pub const SECRET: &str = "key:hubspot";

pub fn base_from_env() -> String {
    std::env::var("HUBSPOT_BASE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "https://api.hubapi.com".into())
}

/// The company's key, None when it has none.
pub async fn of(db: &PgPool, company: &str) -> Result<Option<String>, sqlx::Error> {
    crate::keys::secrets::get(db, company, SECRET).await
}
/// Which key it is, for "signed in again?" (never the key).
pub fn mark(key: &str) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "key:{}",
        gtm_auth::compat::hex(&Sha256::digest(key.as_bytes())[..8])
    )
}

/// One request (`endpoint`: a path). HubSpot allows 100 in 10 seconds: past that it waits and asks again, a few times.
/// The day's limit, or anything else, goes back as HubSpot answered.
pub async fn send(base: &str, key: &str, r: &Req) -> Result<Raw, ProxyError> {
    let err = |m: String| ProxyError {
        status: 502,
        message: m,
        retry_after_ms: 0,
    };
    let method = reqwest::Method::from_bytes(r.method.as_deref().unwrap_or("GET").as_bytes())
        .map_err(|e| err(e.to_string()))?;
    let url = format!("{}{}", base.trim_end_matches('/'), r.endpoint);
    let mut tries = 0;
    loop {
        let mut q = gtm_providers::http()
            .request(method.clone(), &url)
            .bearer_auth(key)
            .timeout(Duration::from_secs(60));
        if let Some(b) = &r.body {
            q = q.json(b);
        }
        let got = q.send().await;
        tries += 1;
        let wait = match &got {
            Ok(a) if matches!(a.status().as_u16(), 502..=504) && tries < 3 => 2_000 * tries,
            Err(_) if tries < 3 => 2_000 * tries,
            _ => 0,
        };
        if wait > 0 {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            continue;
        }
        // (without_url: an address never ends up in a log with what was asked.)
        let a = got.map_err(|e| err(e.without_url().to_string()))?;
        let status = a.status().as_u16();
        let headers: Map<String, Value> = a
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.to_string(), json!(v.to_str().ok()?))))
            .collect();
        let data: Value = a.json().await.unwrap_or(Value::Null);
        if status == 429 && data["policyName"] != "DAILY" && tries < 6 {
            tokio::time::sleep(Duration::from_millis(2_500)).await;
            continue;
        }
        return Ok(Raw {
            status,
            data,
            headers: Value::Object(headers),
        });
    }
}

/// Can the key read what we copy? Err: what to tell the person.
pub async fn check(base: &str, key: &str) -> Result<(), String> {
    for what in ["deals", "companies", "contacts"] {
        let r = Req {
            endpoint: format!("/crm/v3/objects/{what}?limit=1"),
            ..Default::default()
        };
        let got = send(base, key, &r).await.map_err(|e| {
            eprintln!("[hubspot key] {}", e.message);
            "HubSpot couldn't be reached. Try again in a minute".to_owned()
        })?;
        match got.status {
            200..=299 => {}
            401 => return Err("That key didn't work. Check it and paste it again".into()),
            403 => {
                return Err(format!(
                    "This key can't read {what} yet. In HubSpot, edit the key and add crm.objects.{what}.read, then save it here again"
                ));
            }
            s => {
                eprintln!("[hubspot key] {s}");
                return Err("HubSpot couldn't check the key now. Try again in a minute".into());
            }
        }
    }
    Ok(())
}
