//! A request through a company's connected account, for reports Composio has no ready action for (live app
//! `composio-proxy.ts`). Composio adds the sign-in. Two quick retries on 502/503/504.

use crate::{composio::Client, keys};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
#[error("{status}: {message}")]
pub struct ProxyError {
    pub status: u16,
    pub message: String,
    pub retry_after_ms: u64,
}

fn err(status: u16, message: impl Into<String>) -> ProxyError {
    ProxyError {
        status,
        message: message.into(),
        retry_after_ms: 0,
    }
}

/// A call that never reached the connection service (nothing was sent): a 4xx, so a write counts as not done; reads
/// still try again.
const NOT_SENT: u16 = 424;
fn transport(e: crate::ConnectError) -> ProxyError {
    let m = e.to_string();
    let never = m.contains("couldn't connect");
    err(if never { NOT_SENT } else { 502 }, m)
}

/// Does this request only read? A GET, or a POST that asks a question (a search, a report, a batch read). Anything
/// else changes something in the tool, and is tried once: a 502/503/504 may already have gone through.
fn reads(r: &Req) -> bool {
    if r.method
        .as_deref()
        .is_none_or(|m| m.eq_ignore_ascii_case("GET"))
    {
        return true;
    }
    let path = r
        .endpoint
        .split('?')
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let last = path.rsplit(['/', ':']).next().unwrap_or("");
    r.method
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("POST"))
        && ([
            "search",
            "searchStream",
            "query",
            "read",
            "coql",
            "auth.test",
        ]
        .contains(&last)
            || last.to_lowercase().ends_with("report")
            || last.to_lowercase().ends_with("reports"))
}
fn again(r: &Req, status: u16, tries: u64) -> bool {
    tries < 2 && [NOT_SENT, 502, 503, 504].contains(&status) && reads(r)
}

#[derive(Default)]
pub struct Req {
    pub endpoint: String,
    pub method: Option<String>,
    pub body: Option<Value>,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
}

pub async fn proxy(
    db: &PgPool,
    base: &str,
    company: &str,
    tool: &str,
    r: &Req,
) -> Result<Value, ProxyError> {
    let mut i = 0;
    loop {
        match once(db, base, company, tool, r).await {
            Err(e) if again(r, e.status, i) => {
                i += 1;
                tokio::time::sleep(Duration::from_millis(1500 * i)).await;
            }
            other => return other,
        }
    }
}

/// The same request through one named connected account (a person's own mailbox, not a company-wide tool).
pub async fn proxy_account(
    db: &PgPool,
    base: &str,
    company: &str,
    account: &str,
    r: &Req,
) -> Result<Value, ProxyError> {
    let mut i = 0;
    loop {
        match send(db, base, company, account, r).await {
            Err(e) if again(r, e.status, i) => {
                i += 1;
                tokio::time::sleep(Duration::from_millis(1500 * i)).await;
            }
            other => return other,
        }
    }
}

/// The same request through one named connected account, tried once: for a send (an email, a post) a 502/503/504
/// may already have gone out, so it is never repeated here; the caller records it as uncertain.
pub async fn proxy_account_once(
    db: &PgPool,
    base: &str,
    company: &str,
    account: &str,
    r: &Req,
) -> Result<Value, ProxyError> {
    send(db, base, company, account, r).await
}

/// A tool's whole answer through Composio: its status, body and headers (the warehouse reads Retry-After and a
/// tool's credits-left header). Errors only when the company isn't connected or Composio can't be reached; any
/// status the tool answered comes back as it is. Two quick retries on 502/503/504, as [`proxy`].
pub struct Raw {
    pub status: u16,
    pub data: Value,
    pub headers: Value,
}
impl Raw {
    /// One header, any case.
    pub fn header(&self, name: &str) -> Option<String> {
        let o = self.headers.as_object()?;
        o.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| match v {
                Value::String(s) => s.clone(),
                Value::Array(a) => a.first().and_then(Value::as_str).unwrap_or("").to_owned(),
                x => x.to_string(),
            })
    }
    /// The tool's error text for logs (first 300 characters).
    pub fn message(&self) -> String {
        self.data.to_string().chars().take(300).collect()
    }
}

pub async fn proxy_raw(
    db: &PgPool,
    base: &str,
    company: &str,
    tool: &str,
    r: &Req,
) -> Result<Raw, ProxyError> {
    let mut i = 0;
    loop {
        let got = raw_once(db, base, company, tool, r).await;
        match got {
            Ok(x) if again(r, x.status, i) => {}
            Err(e) if again(r, e.status, i) => {}
            other => return other,
        }
        i += 1;
        tokio::time::sleep(Duration::from_millis(1500 * i)).await;
    }
}

async fn raw_once(
    db: &PgPool,
    base: &str,
    company: &str,
    tool: &str,
    r: &Req,
) -> Result<Raw, ProxyError> {
    let row: Option<(Option<String>, String)> = sqlx::query_as(
        "select account_id, status from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(db)
    .await
    .map_err(|e| err(500, e.to_string()))?;
    let Some((Some(account), status)) = row else {
        return Err(err(404, "not connected"));
    };
    if status != "active" {
        return Err(err(404, "not connected"));
    }
    let key = keys::for_company(db, company)
        .await
        .map_err(|e| err(500, e.to_string()))?
        .ok_or_else(|| err(409, "Connections aren't set up yet"))?;
    let c = Client::new(base, &key.value);
    crate::usage::add(company);
    let (_, http, j) = c
        .request(
            "POST",
            "v3",
            "/tools/execute/proxy",
            Some(&body_of(company, &account, r)),
            Duration::from_secs(90),
        )
        .await
        .map_err(transport)?;
    let status = j
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|s| u16::try_from(s).ok())
        .unwrap_or(http);
    let status = if status == 200 && !(200..300).contains(&http) {
        http
    } else {
        status
    };
    Ok(Raw {
        status,
        data: j.get("data").cloned().unwrap_or_else(|| j.clone()),
        headers: j.get("headers").cloned().unwrap_or(Value::Null),
    })
}

/// Composio's proxy names where a parameter goes `type` ("query" or "header"), and needs it on each one.
fn body_of(company: &str, account: &str, r: &Req) -> Value {
    let parameters: Vec<Value> = r
        .query
        .iter()
        .map(|(n, v)| json!({"type": "query", "name": n, "value": v}))
        .chain(
            r.headers
                .iter()
                .map(|(n, v)| json!({"type": "header", "name": n, "value": v})),
        )
        .collect();
    let mut body = json!({ "endpoint": r.endpoint, "method": r.method.as_deref().unwrap_or("GET"), "connected_account_id": account, "user_id": company });
    if let Some(b) = &r.body {
        body["body"] = b.clone();
    }
    if !parameters.is_empty() {
        body["parameters"] = Value::Array(parameters);
    }
    body
}

async fn once(
    db: &PgPool,
    base: &str,
    company: &str,
    tool: &str,
    r: &Req,
) -> Result<Value, ProxyError> {
    let row: Option<(Option<String>, String)> = sqlx::query_as(
        "select account_id, status from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(db)
    .await
    .map_err(|e| err(500, e.to_string()))?;
    let Some((Some(account), status)) = row else {
        return Err(err(404, "not connected"));
    };
    if status != "active" {
        return Err(err(404, "not connected"));
    }
    send(db, base, company, &account, r).await
}

async fn send(
    db: &PgPool,
    base: &str,
    company: &str,
    account: &str,
    r: &Req,
) -> Result<Value, ProxyError> {
    let key = keys::for_company(db, company)
        .await
        .map_err(|e| err(500, e.to_string()))?
        .ok_or_else(|| err(409, "Connections aren't set up yet"))?;
    let body = body_of(company, account, r);
    let c = Client::new(base, &key.value);
    crate::usage::add(company);
    let (ok, http, j) = c
        .request(
            "POST",
            "v3",
            "/tools/execute/proxy",
            Some(&body),
            Duration::from_secs(90),
        )
        .await
        .map_err(transport)?;
    let status = j
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|s| u16::try_from(s).ok())
        .unwrap_or(http);
    // A write whose answer never arrived whole (no body where one is always sent) may have gone through.
    if ok && http != 204 && j.is_null() && !reads(r) {
        return Err(err(502, "no answer"));
    }
    if !ok || status >= 400 {
        let msg: String = j
            .get("data")
            .or_else(|| j.get("error"))
            .unwrap_or(&j)
            .to_string()
            .chars()
            .take(300)
            .collect();
        let s = if status == 200 { http } else { status };
        return Err(ProxyError {
            status: s,
            message: msg,
            retry_after_ms: if s == 429 { 3_600_000 } else { 0 },
        });
    }
    Ok(j.get("data").cloned().unwrap_or(j))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parameters_say_where_they_go() {
        let b = body_of(
            "co",
            "ca_1",
            &Req {
                endpoint: "https://api.kit.com/v4/segments".into(),
                query: vec![("per_page".into(), "5".into())],
                headers: vec![("X-A".into(), "1".into())],
                ..Req::default()
            },
        );
        assert_eq!(
            b["parameters"],
            json!([{ "type": "query", "name": "per_page", "value": "5" }, { "type": "header", "name": "X-A", "value": "1" }])
        );
    }
    #[test]
    fn only_reads_are_tried_again() {
        let r = |m: &str, e: &str| Req {
            endpoint: e.into(),
            method: Some(m.into()),
            ..Req::default()
        };
        assert!(reads(&r("GET", "https://api.github.com/user")));
        assert!(reads(&r(
            "POST",
            "https://api.hubapi.com/crm/v3/objects/contacts/search"
        )));
        assert!(reads(&r(
            "POST",
            "https://analyticsdata.googleapis.com/v1beta/properties/1:runReport"
        )));
        assert!(reads(&r(
            "POST",
            "https://api.hubapi.com/crm/v3/objects/contacts/batch/read"
        )));
        assert!(!reads(&r("POST", "https://slack.com/api/chat.postMessage")));
        assert!(!reads(&r(
            "POST",
            "https://api.hubapi.com/crm/v3/objects/contacts/batch/upsert"
        )));
        assert!(!reads(&r(
            "PATCH",
            "https://api.hubapi.com/crm/v3/objects/companies/1"
        )));
    }
}
