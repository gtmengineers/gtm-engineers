//! A picture or video made on the customer's own fal or Higgsfield account, under the spending guard.
//!
//! - Before the request is sent, its listed price is held for the job it works for through the guard
//!   (`gtm_providers::spend`): a paused plan, a plan past its limit or a job past its approved maximum refuses it.
//!   Own-key work is billed by the provider; it counts at its listed price.
//! - The provider's request handle (its status and result addresses) is saved in `paid_requests` under a stable key
//!   (e.g. `ad:<job>:<version>:image`) before polling. After a restart the same key polls the saved request again
//!   instead of buying the same work twice; a finished one gives its saved result.
//! - A request that may have been sent but whose handle never came back is not sent again automatically: it says so,
//!   and the person makes it again (it may have been made on their account).
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

/// Said when a request may have reached the provider but its handle was never saved.
pub const UNCERTAIN: &str = "This may already have been made on your account (the app closed while it was being sent), so it wasn't sent again · check your provider's dashboard, then make it again";

/// Said when the provider no longer has what was asked for (the app was closed for days): making it again is a new
/// charge, so the person decides.
pub fn gone(provider: &str, usd: f64) -> String {
    format!(
        "{} no longer has this one (it may have been made and charged there) · Making it again costs about ${usd:.2} on your account",
        who(provider)
    )
}
/// The provider no longer has a finished request's file: the next try, a person's, is a new request.
pub async fn lost(db: &PgPool, key: &str) {
    set(db, key, "failed", None, None).await;
}

/// One own-key request.
pub struct OwnRun<'a> {
    pub db: &'a PgPool,
    pub company: &'a str,
    /// Stable for this piece of work (the same after a restart).
    pub request_key: String,
    /// `fal` or `higgsfield`.
    pub provider: &'a str,
    pub api_key: &'a str,
    pub base: &'a str,
    /// The model (fal) or path (Higgsfield).
    pub path: &'a str,
    pub input: &'a Value,
    pub wait: Duration,
    /// How many times to poll at most.
    pub polls: usize,
    /// The listed price of this request, in dollars (held and counted).
    pub listed_usd: f64,
}

fn who(p: &str) -> &'static str {
    if p == "fal" { "fal" } else { "Higgsfield" }
}

fn detail(j: &Value) -> Option<String> {
    let d = &j["detail"];
    if d.is_null() {
        return j["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
    }
    Some(match &d[0]["msg"] {
        Value::Null => crate::toolkit::js::string(d),
        m => crate::toolkit::js::string(m),
    })
}

async fn set(db: &PgPool, key: &str, state: &str, handle: Option<&Value>, result: Option<&Value>) {
    let _ = sqlx::query(
        "update paid_requests set state = $2, handle = coalesce($3, handle), result = coalesce($4, result), updated_at = now() where key = $1",
    )
    .bind(key)
    .bind(state)
    .bind(handle)
    .bind(result)
    .execute(db)
    .await;
}

/// Make it (or carry on polling the request already made for this key). Returns the provider's result.
pub async fn run(o: OwnRun<'_>) -> Result<Value, String> {
    let w = who(o.provider);
    let saved: Option<(String, Value, Option<Value>)> =
        sqlx::query_as("select state, handle, result from paid_requests where key = $1")
            .bind(&o.request_key)
            .fetch_optional(o.db)
            .await
            .map_err(|e| e.to_string())?;
    let handle = match saved {
        Some((state, _, Some(result))) if state == "done" => return Ok(result),
        Some((state, handle, _)) if state == "submitted" => handle,
        Some((state, _, _)) if state == "submitting" => return Err(UNCERTAIN.into()),
        // Failed before (refused, or the provider said it failed): a new request.
        Some(_) => {
            let _ = sqlx::query("delete from paid_requests where key = $1")
                .bind(&o.request_key)
                .execute(o.db)
                .await;
            submit(&o).await?
        }
        None => submit(&o).await?,
    };
    poll(&o, &handle).await.map_err(|e| {
        if e.is_empty() {
            format!("{w}: the job failed")
        } else {
            e
        }
    })
}

/// A person said to make it again after being told it may already have been sent ([`UNCERTAIN`]): requests under
/// `prefix` that never got an answer may be sent anew. Their holds stay (they may have been charged).
pub async fn again(db: &PgPool, company: &str, prefix: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update paid_requests set state = 'failed', updated_at = now()
          where company_id::text = $1 and starts_with(key, $2) and state = 'submitting'",
    )
    .bind(company)
    .bind(prefix)
    .execute(db)
    .await?;
    Ok(())
}

/// Hold its listed price, save that it is being sent, send it, save its handle.
async fn submit(o: &OwnRun<'_>) -> Result<Value, String> {
    let w = who(o.provider);
    // Higgsfield takes links only: files travelling with the request go through its own upload first (free).
    let mut input = o.input.clone();
    if o.provider != "fal" {
        crate::pic_ref::upload_to_higgsfield(o.base, o.api_key, &mut input).await?;
    }
    let held = gtm_providers::spend::hold(gtm_providers::spend::Ask {
        company: o.company.to_owned(),
        what: format!("{}:{}", o.provider, o.path),
        ceiling_usd: o.listed_usd,
        own_key: true,
        spend_as: Some(("creatives".into(), "creatives.own_key".into())),
        parent: None,
        can_shrink: false,
    })
    .await?;
    let saved = sqlx::query(
        "insert into paid_requests (key, company_id, provider, state, hold) values ($1, $2::uuid, $3, 'submitting', $4::uuid)
         on conflict (key) do update set state = 'submitting', hold = excluded.hold, handle = '{}'::jsonb, result = null, updated_at = now()",
    )
    .bind(&o.request_key)
    .bind(o.company)
    .bind(o.provider)
    .bind(held.as_ref().map(|h| h.id.clone()).filter(|s| !s.is_empty()))
    .execute(o.db)
    .await;
    if let Err(e) = saved {
        // Not sent: nothing spent.
        if let Some(h) = held {
            h.release().await;
        }
        return Err(e.to_string());
    }
    let http = gtm_providers::http();
    let sent = http
        .post(format!("{}/{}", o.base.trim_end_matches('/'), o.path))
        .header("authorization", format!("Key {}", o.api_key))
        .header("content-type", "application/json")
        .body(input.to_string())
        .send()
        .await;
    let r = match sent {
        Ok(r) => r,
        Err(e) if e.is_connect() => {
            // Never reached the provider: nothing spent, nothing to resume.
            set(o.db, &o.request_key, "failed", None, None).await;
            if let Some(h) = held {
                h.release().await;
            }
            return Err(format!("{w} couldn't be reached · try again"));
        }
        // It may have reached the provider: the hold and the "submitting" mark stay.
        Err(_) => return Err(UNCERTAIN.into()),
    };
    let status = r.status().as_u16();
    let j: Value = serde_json::from_str(&r.text().await.unwrap_or_default()).unwrap_or(json!({}));
    let status_url = j["status_url"].as_str().filter(|s| !s.is_empty());
    // The key only ever goes to the provider's own address. It may have been accepted: its hold stays.
    if (200..300).contains(&status)
        && [status_url, j["response_url"].as_str()]
            .into_iter()
            .flatten()
            .any(|u| !same_host(u, o.base))
    {
        set(o.db, &o.request_key, "failed", None, None).await;
        return Err(format!(
            "{w} answered with an address that isn't its own, so it was stopped"
        ));
    }
    let Some(status_url) = status_url.filter(|_| (200..300).contains(&status)) else {
        // Refused: not made, not charged.
        set(o.db, &o.request_key, "failed", None, None).await;
        if let Some(h) = held {
            h.release().await;
        }
        if status == 401 || status == 403 {
            return Err(format!(
                "{w} didn't accept your key · check it in Settings › Pictures"
            ));
        }
        if status == 402 || j.to_string().to_lowercase().contains("balance") {
            return Err(format!(
                "Your {w} account is out of credit · Add balance there, then try again"
            ));
        }
        return Err(detail(&j).unwrap_or_else(|| format!("{w} refused the request ({status})")));
    };
    let handle = json!({ "status_url": status_url, "response_url": j["response_url"] });
    set(o.db, &o.request_key, "submitted", Some(&handle), None).await;
    // Accepted: it counts at its listed price.
    if let Some(h) = held {
        h.settle(o.listed_usd, Some(w)).await;
    }
    Ok(handle)
}

fn same_host(u: &str, base: &str) -> bool {
    match (url::Url::parse(u), url::Url::parse(base)) {
        (Ok(a), Ok(b)) => a.host_str() == b.host_str(),
        _ => false,
    }
}

/// Poll a submitted request until it is done.
async fn poll(o: &OwnRun<'_>, handle: &Value) -> Result<Value, String> {
    let w = who(o.provider);
    let http = gtm_providers::http();
    let h = |r: reqwest::RequestBuilder| {
        r.header("authorization", format!("Key {}", o.api_key))
            .header("content-type", "application/json")
    };
    let status_url = handle["status_url"].as_str().unwrap_or_default();
    if status_url.is_empty() {
        return Err(UNCERTAIN.into());
    }
    let mut missing = 0;
    for _ in 0..o.polls.max(1) {
        tokio::time::sleep(o.wait).await;
        let st: Value = match h(http.get(status_url)).send().await {
            Ok(r) if matches!(r.status().as_u16(), 404 | 410) => {
                missing += 1;
                if missing >= 3 {
                    lost(o.db, &o.request_key).await;
                    return Err(gone(o.provider, o.listed_usd));
                }
                continue;
            }
            Ok(r) => serde_json::from_str(&r.text().await.unwrap_or_default()).unwrap_or(json!({})),
            Err(_) => json!({}),
        };
        if o.provider == "fal" {
            if st["status"] == "COMPLETED" {
                let resp = handle["response_url"].as_str().unwrap_or_default();
                let r = h(http.get(resp)).send().await.map_err(|e| e.to_string())?;
                if matches!(r.status().as_u16(), 404 | 410) {
                    lost(o.db, &o.request_key).await;
                    return Err(gone(o.provider, o.listed_usd));
                }
                let out: Value = r.json().await.map_err(|e| e.to_string())?;
                if let Some(d) = detail(&out) {
                    set(o.db, &o.request_key, "failed", None, None).await;
                    return Err(d);
                }
                set(o.db, &o.request_key, "done", None, Some(&out)).await;
                return Ok(out);
            }
            if st["status"] == "FAILED" || crate::toolkit::js::truthy(&st["error"]) {
                let e = if st["error"].is_null() {
                    "the job failed".into()
                } else {
                    crate::toolkit::js::string(&st["error"])
                };
                set(o.db, &o.request_key, "failed", None, None).await;
                return Err(format!("{w}: {e}"));
            }
        } else {
            let s = crate::toolkit::js::tpl(&st["status"]);
            if s == "completed" {
                set(o.db, &o.request_key, "done", None, Some(&st)).await;
                return Ok(st);
            }
            if ["failed", "nsfw", "canceled", "cancelled", "error"].contains(&s.as_str()) {
                let e = if st["error"].is_null() {
                    s
                } else {
                    crate::toolkit::js::string(&st["error"])
                };
                set(o.db, &o.request_key, "failed", None, None).await;
                return Err(format!("{w}: {e}"));
            }
        }
    }
    // Still running at the provider: the saved handle is polled again next time.
    Err(format!("{w} took too long"))
}
