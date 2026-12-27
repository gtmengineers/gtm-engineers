//! The one doorway to Composio (live app `composioRequest`): every call goes through `Client`, with the company's key.

use crate::ConnectError;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: String,
    key: String,
}

impl Client {
    /// `base` is `COMPOSIO_BASE_URL` (tests point it at a fake on 127.0.0.1).
    pub fn new(base: &str, key: &str) -> Self {
        Client {
            http: gtm_providers::http(),
            base: base.trim_end_matches('/').to_owned(),
            key: key.to_owned(),
        }
    }

    pub fn base_from_env() -> String {
        std::env::var("COMPOSIO_BASE_URL")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "https://backend.composio.dev".into())
    }

    /// A short fingerprint of the key, for caches (never the key).
    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        gtm_auth::compat::hex(&Sha256::digest(self.key.as_bytes())[..8])
    }

    /// One call under `/api/<version>`: (ok, status, json).
    pub async fn request(
        &self,
        method: &str,
        version: &str,
        path: &str,
        body: Option<&Value>,
        timeout: Duration,
    ) -> Result<(bool, u16, Value), ConnectError> {
        let m = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|e| ConnectError::Refused(e.to_string()))?;
        let mut req = self
            .http
            .request(m, format!("{}/api/{version}{path}", self.base))
            .header("x-api-key", &self.key)
            .timeout(timeout);
        if let Some(b) = body {
            req = req.json(b);
        }
        let res = req.send().await.map_err(|e| {
            // Never connected: nothing was sent. Any other end (a timeout, a dropped answer) may have gone through.
            ConnectError::Refused(if e.is_connect() {
                format!("Connection service couldn't connect: {e}")
            } else {
                format!("Connection service unreachable: {e}")
            })
        })?;
        let status = res.status();
        let json = res.json::<Value>().await.unwrap_or(Value::Null);
        Ok((status.is_success(), status.as_u16(), json))
    }

    /// A call that must succeed; Composio's own error stays in the log text, never on screen.
    pub async fn api(
        &self,
        method: &str,
        version: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, ConnectError> {
        let (ok, status, j) = self
            .request(method, version, path, body, Duration::from_secs(30))
            .await?;
        if !ok {
            let msg = j
                .pointer("/error/message")
                .or_else(|| j.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("");
            return Err(ConnectError::Refused(format!(
                "Connection service {status}: {}",
                msg.chars().take(160).collect::<String>()
            )));
        }
        Ok(j)
    }
}

/// Encode a query value.
pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
