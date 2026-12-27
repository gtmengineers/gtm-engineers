//! The press desk (Node `pipeline/pr/mail.ts` + `openmail.ts`): each company gets its own mailbox ("<Company> press
//! desk") on the mail service, signs up to the request digests with it, and every answer and pitch goes out from it with
//! Reply-To the spokesperson. The service's name never reaches a screen: errors leave here as `MailError` codes.
//!
//! REST, Bearer OPENMAIL_API_KEY, base OPENMAIL_BASE_URL (https://api.openmail.sh). Webhooks: HMAC-SHA256(secret,
//! "{X-Timestamp}.{raw body}") as hex in X-Signature, X-Timestamp in seconds, nothing over 5 minutes old.

use super::util::{iso_ms, js_number, jstr, txt};
use super::{A, Pr, PrError, R, one, rows};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone)]
pub struct MailError {
    /// not_configured | cold_cap | rate_limited | paid_plan | suspended | suppressed | refused, or "error" for anything
    /// that wasn't the service's answer (a network failure, a database error), as Node's plain `Error`.
    pub code: &'static str,
    pub message: String,
    pub resets_at: Option<String>,
}
impl MailError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            resets_at: None,
        }
    }
}
impl From<PrError> for MailError {
    fn from(e: PrError) -> Self {
        Self::new("error", e.message)
    }
}

#[derive(Debug, Clone, Default)]
pub struct OutMail {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub reply_to: Option<String>,
    pub thread_id: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Inbound {
    Message {
        inbox_id: String,
        id: String,
        from: String,
        subject: String,
        text: String,
        html: Option<String>,
        received_at: String,
        to: Vec<String>,
        cc: Vec<String>,
    },
    Status {
        suspended: bool,
        inbox_id: String,
        reason: String,
    },
}

#[derive(Clone)]
pub struct OpenMail {
    pub base: String,
    pub key: Option<String>,
    pub secret: Option<String>,
    http: reqwest::Client,
}

impl OpenMail {
    pub fn new(base: &str, key: Option<String>, secret: Option<String>) -> Self {
        Self {
            base: base.trim_end_matches('/').to_owned(),
            key: key.filter(|k| !k.is_empty()),
            secret: secret.filter(|k| !k.is_empty()),
            http: gtm_providers::http_builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
        }
    }
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Self::new(
            &get("OPENMAIL_BASE_URL").unwrap_or_else(|| "https://api.openmail.sh".into()),
            get("OPENMAIL_API_KEY"),
            get("OPENMAIL_WEBHOOK_SECRET"),
        )
    }
    pub fn configured(&self) -> bool {
        self.key.is_some()
    }

    async fn api(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        idem: Option<&str>,
    ) -> Result<(u16, Value, Option<String>), MailError> {
        let key = self
            .key
            .as_ref()
            .ok_or_else(|| MailError::new("not_configured", "The press desk isn't set up yet"))?;
        let mut r = self
            .http
            .request(method, format!("{}{path}", self.base))
            .header("authorization", format!("Bearer {key}"));
        if let Some(b) = body {
            r = r.json(b);
        }
        if let Some(k) = idem {
            r = r.header("idempotency-key", k);
        }
        let res = r
            .send()
            .await
            .map_err(|e| MailError::new("error", format!("fetch failed: {e}")))?;
        let status = res.status().as_u16();
        let retry = res
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let j = res.json::<Value>().await.unwrap_or(Value::Null);
        Ok((status, j, retry))
    }

    /// Their error body → our code (the raw message stays in logs: it names the service).
    fn fail(&self, op: &str, status: u16, j: &Value, retry: Option<String>, now: i64) -> MailError {
        let code = txt(&j["error"]);
        let resets_at = if super::util::truthy(&j["resetsAt"]) {
            Some(jstr(&j["resetsAt"]))
        } else {
            retry.map(|r| iso_ms(now + (js_number(&json!(r)) * 1000.) as i64))
        };
        let mut e = if status == 429 && code == "cold_outreach_limit" {
            MailError::new("cold_cap", "Sending resumes tomorrow")
        } else if status == 429 {
            MailError::new("rate_limited", "Sending resumes shortly")
        } else if status == 403 && code == "feature_requires_paid_plan" {
            MailError::new(
                "paid_plan",
                "Sending isn't switched on yet · check the press-desk mail plan",
            )
        } else if (status == 403 && (code.contains("suspended") || code.contains("banned")))
            || status == 402
        {
            MailError::new(
                "suspended",
                "Sending from your press desk is paused · check the press-desk mail account",
            )
        } else if status == 422 && code == "recipient_suppressed" {
            MailError::new(
                "suppressed",
                "This journalist's address doesn't take mail from us any more",
            )
        } else {
            MailError::new(
                "refused",
                format!(
                    "{op} failed ({status} {code} {})",
                    super::util::slice16(&txt(&j["message"]), 160)
                ),
            )
        };
        e.resets_at = resets_at;
        e
    }

    /// One pod per company (addressed by our company id, so a retry finds it) and one inbox in it.
    pub async fn create_desk(
        &self,
        company_id: &str,
        company: &str,
        now: i64,
    ) -> Result<(String, String, String), MailError> {
        use reqwest::Method;
        let mut pod = self
            .api(
                Method::POST,
                "/v1/pods",
                Some(
                    &json!({ "clientId": company_id, "name": super::util::slice16(company, 200) }),
                ),
                None,
            )
            .await?;
        if pod.0 == 409 {
            pod = self
                .api(
                    Method::GET,
                    &format!("/v1/pods/{}", super::util::encode_uri_component(company_id)),
                    None,
                    None,
                )
                .await?;
        }
        if pod.0 >= 300 || !super::util::truthy(&pod.1["id"]) {
            return Err(self.fail("create pod", pod.0, &pod.1, pod.2, now));
        }
        let pod_id = jstr(&pod.1["id"]);
        let have = self
            .api(
                Method::GET,
                &format!(
                    "/v1/inboxes?podId={}&limit=10",
                    super::util::encode_uri_component(&pod_id)
                ),
                None,
                None,
            )
            .await?;
        if have.0 < 300
            && let Some(x) = have.1["data"].as_array().and_then(|a| {
                a.iter()
                    .find(|x| super::util::truthy(&x["id"]) && super::util::truthy(&x["address"]))
            })
        {
            return Ok((pod_id, jstr(&x["id"]), jstr(&x["address"])));
        }
        for _ in 0..3 {
            let r = self
                .api(
                    Method::POST,
                    "/v1/inboxes",
                    Some(&json!({ "podId": pod_id, "mailboxName": mailbox_name(company, &salt()), "displayName": super::util::slice16(&format!("{company} press desk"), 200) })),
                    None,
                )
                .await?;
            if r.0 == 409 {
                continue;
            }
            if r.0 >= 300
                || !super::util::truthy(&r.1["id"])
                || !super::util::truthy(&r.1["address"])
            {
                return Err(self.fail("create inbox", r.0, &r.1, r.2, now));
            }
            return Ok((pod_id, jstr(&r.1["id"]), jstr(&r.1["address"])));
        }
        Err(MailError::new(
            "refused",
            "create inbox failed (names taken three times)",
        ))
    }

    pub async fn send(
        &self,
        inbox_id: &str,
        m: &OutMail,
        idempotency_key: &str,
        now: i64,
    ) -> Result<(String, Option<String>), MailError> {
        let mut body = json!({ "to": m.to, "subject": m.subject, "body": m.text });
        if let Some(r) = m.reply_to.as_ref().filter(|r| !r.is_empty()) {
            body["replyTo"] = json!(r);
        }
        if let Some(t) = m.thread_id.as_ref().filter(|t| !t.is_empty()) {
            body["threadId"] = json!(t);
        }
        let r = self
            .api(
                reqwest::Method::POST,
                &format!(
                    "/v1/inboxes/{}/send",
                    super::util::encode_uri_component(inbox_id)
                ),
                Some(&body),
                Some(idempotency_key),
            )
            .await?;
        if r.0 >= 300 || !super::util::truthy(&r.1["messageId"]) {
            return Err(self.fail("send", r.0, &r.1, r.2, now));
        }
        if r.1["status"] == "failed" {
            return Err(MailError::new("refused", "send failed (status failed)"));
        }
        let thread = super::util::truthy(&r.1["threadId"]).then(|| jstr(&r.1["threadId"]));
        Ok((jstr(&r.1["messageId"]), thread))
    }

    /// New recipients the desk may still email today (None = unknown).
    pub async fn cold_remaining(&self, inbox_id: &str) -> (Option<f64>, Option<String>) {
        let Ok(r) = self
            .api(
                reqwest::Method::GET,
                &format!(
                    "/v1/limits/cold?inboxId={}",
                    super::util::encode_uri_component(inbox_id)
                ),
                None,
                None,
            )
            .await
        else {
            return (None, None);
        };
        if r.0 >= 300 {
            return (None, None);
        }
        let left: Vec<f64> = [&r.1["account"]["remaining"], &r.1["inbox"]["remaining"]]
            .iter()
            .filter_map(|x| x.as_f64())
            .collect();
        let resets = super::util::truthy(&r.1["resetsAt"]).then(|| jstr(&r.1["resetsAt"]));
        (left.into_iter().reduce(f64::min), resets)
    }

    /// The webhook's signature: HMAC of "{ts}.{raw}" with the secret, within 5 minutes of now. Constant-time compare.
    pub fn verify_webhook(
        &self,
        raw: &str,
        ts: Option<&str>,
        sig: Option<&str>,
        now_ms: i64,
    ) -> bool {
        let (Some(secret), Some(ts), Some(sig)) = (
            self.secret.as_deref(),
            ts.filter(|t| !t.is_empty()),
            sig.filter(|s| !s.is_empty()),
        ) else {
            return false;
        };
        let t = js_number(&json!(ts));
        if !t.is_finite() || (now_ms as f64 / 1000. - t).abs() > 300. {
            return false;
        }
        let got = sig.trim();
        let lower = got.to_lowercase();
        let got = ["sha256=", "v1=", "v1,"]
            .iter()
            .find(|p| lower.starts_with(**p))
            .map_or(lower.as_str(), |p| &lower[p.len()..]);
        if got.is_empty() || !got.bytes().all(|b| b.is_ascii_hexdigit()) || got.len() != 64 {
            return false;
        }
        let Ok(bytes) = hex::decode(got) else {
            return false;
        };
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
            return false;
        };
        mac.update(format!("{ts}.{raw}").as_bytes());
        mac.verify_slice(&bytes).is_ok()
    }
}

/// An event we use, or None.
pub fn parse_event(evt: &Value, now_ms: i64) -> Option<Inbound> {
    let kind = txt(super::util::or(&[&evt["event"], &evt["type"]]));
    let inbox_id = txt(super::util::or(&[
        &evt["inbox_id"],
        &evt["data"]["inbox_id"],
    ]));
    let list = |v: &Value| -> Vec<String> {
        let items: Vec<String> = match v {
            Value::Array(a) => a
                .iter()
                .map(|x| {
                    jstr(super::util::or(&[&x["address"], &x["email"], x]))
                        .trim()
                        .to_owned()
                })
                .collect(),
            Value::String(s) if !s.is_empty() => {
                s.split(',').map(|x| x.trim().to_owned()).collect()
            }
            _ => vec![],
        };
        items
            .into_iter()
            .filter(|x| !x.is_empty())
            .take(50)
            .collect()
    };
    if kind == "message.received" {
        let m = match super::util::or(&[&evt["message"], &evt["data"]["message"]]) {
            Value::Null => &Value::Null,
            m => m,
        };
        let id = txt(&m["id"]);
        if id.is_empty() || inbox_id.is_empty() {
            return None;
        }
        let html = super::util::or(&[&m["body_html"], &m["html"]]);
        let now = json!(iso_ms(now_ms));
        return Some(Inbound::Message {
            inbox_id,
            id,
            from: txt(&m["from"]),
            subject: txt(&m["subject"]),
            text: txt(super::util::or(&[&m["body_text"], &m["text"]])),
            html: (!html.is_null()).then(|| jstr(html)),
            received_at: jstr(super::util::or(&[
                &m["received_at"],
                &evt["occurred_at"],
                &now,
            ])),
            to: list(&m["to"]),
            cc: list(&m["cc"]),
        });
    }
    if kind == "inbox.suspended" || kind == "inbox.reactivated" {
        if inbox_id.is_empty() {
            return None;
        }
        return Some(Inbound::Status {
            suspended: kind == "inbox.suspended",
            inbox_id,
            reason: if super::util::truthy(&evt["reason"]) {
                jstr(&evt["reason"])
            } else {
                "other".into()
            },
        });
    }
    None
}

fn salt() -> String {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).expect("the system random number source failed");
    b.iter()
        .map(|x| char::from_digit(u32::from(*x) % 36, 36).unwrap_or('0'))
        .collect()
}
/// "Fernway" → "fernway-press-7k2m" (3–30 characters, their mailbox rules).
pub fn mailbox_name(company: &str, salt: &str) -> String {
    let s: String = company.to_lowercase().nfkd().collect();
    let mut slug = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
            dash = false;
        } else if !dash {
            slug.push('-');
            dash = true;
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(16).collect();
    let slug = if slug.is_empty() {
        "team".to_owned()
    } else {
        slug
    };
    format!("{slug}-press-{salt}").chars().take(30).collect()
}

// ---- the desk -------------------------------------------------------------------------------------------------------

pub async fn get_desk(pr: &Pr, company: &str) -> R<Option<Value>> {
    one(
        &pr.db,
        "select * from pr_inboxes where company_id = $1",
        &[company.into()],
    )
    .await
}

/// The company's press desk, made on first call (one pod + one inbox). Two calls at once make one desk.
pub async fn setup_desk(pr: &Pr, company: &str, name: &str) -> Result<Value, MailError> {
    if let Some(d) = get_desk(pr, company).await? {
        return Ok(d);
    }
    if !pr.mail.configured() {
        return Err(MailError::new(
            "not_configured",
            "The press desk isn't set up yet",
        ));
    }
    let mut tx = pr.db.begin().await.map_err(PrError::from)?;
    sqlx::query("select pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("pr_desk:{company}"))
        .execute(&mut *tx)
        .await
        .map_err(PrError::from)?;
    if let Some(d) = one(
        &mut *tx,
        "select * from pr_inboxes where company_id = $1",
        &[company.into()],
    )
    .await?
    {
        return Ok(d);
    }
    let n = name.trim();
    let (pod, inbox, address) = pr
        .mail
        .create_desk(
            company,
            if n.is_empty() { "Our team" } else { n },
            pr.now_ms(),
        )
        .await?;
    let d = rows(
        &mut *tx,
        "insert into pr_inboxes (company_id, pod_id, inbox_id, address) values ($1, $2, $3, $4) returning *",
        &[company.into(), pod.into(), inbox.into(), address.into()],
    )
    .await?
    .remove(0);
    tx.commit().await.map_err(PrError::from)?;
    Ok(d)
}

/// Send from the company's press desk. Checks the new-recipient cap first so a full day says so instead of failing.
pub async fn send_from_desk(
    pr: &Pr,
    company: &str,
    m: &OutMail,
    key: &str,
) -> Result<(String, Option<String>), MailError> {
    let Some(desk) = get_desk(pr, company).await? else {
        return Err(MailError::new(
            "not_configured",
            "Set up your press desk first",
        ));
    };
    if super::util::truthy(&desk["suspended"]) {
        return Err(MailError::new(
            "suspended",
            "Sending from your press desk is paused · check the press-desk mail account",
        ));
    }
    let inbox = txt(&desk["inbox_id"]);
    let (remaining, resets) = pr.mail.cold_remaining(&inbox).await;
    if remaining.is_some_and(|r| r <= 0.) {
        let mut e = MailError::new("cold_cap", "Sending resumes tomorrow");
        e.resets_at = resets;
        return Err(e);
    }
    pr.mail.send(&inbox, m, key, pr.now_ms()).await
}

/// Mark a desk paused (or running again) from the mail service's event.
pub async fn set_suspended(pr: &Pr, inbox_id: &str, reason: Option<&str>) -> R<()> {
    super::exec(
        &pr.db,
        "update pr_inboxes set suspended = $2 where inbox_id = $1",
        &[inbox_id.into(), A::O(reason.map(str::to_owned))],
    )
    .await?;
    Ok(())
}
