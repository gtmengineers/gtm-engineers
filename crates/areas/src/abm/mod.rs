//! ABM's core (Node `pipeline/abm/`): settings, score and stage, target accounts and their buying committee,
//! signals, and the Monday / Friday reports. Landing pages, LinkedIn, flows and the play runner live in their own
//! modules; this is what they share.
pub mod accounts;
pub mod assets;
pub mod ctx;
pub mod enrich;
pub mod job_boards;
pub mod pages;
pub mod play_model;
pub mod plays;
pub mod program_plan;
pub mod programs;
pub mod providers;
pub mod reports;
pub mod score;
pub mod settings;
pub mod signal_plays;
pub mod signals;
pub mod table;
pub mod tag;
pub mod tag_loader;
pub mod tag_marks;

use serde_json::Value;
use sqlx::PgPool;

/// A route error with its HTTP status; the words are shown to customers as they are (Node `AbmError`). `Db` and
/// `Other` answer with the calm 503.
#[derive(Debug)]
pub enum Error {
    Say(u16, String, String),
    Db(sqlx::Error),
    Other(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Say(_, m, _) | Error::Other(m) => f.write_str(m),
            Error::Db(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for Error {}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Db(e)
    }
}
impl From<crate::outbound::Error> for Error {
    fn from(e: crate::outbound::Error) -> Self {
        Error::Other(e.to_string())
    }
}
impl From<gtm_engine::Error> for Error {
    fn from(e: gtm_engine::Error) -> Self {
        Error::Other(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// `throw new AbmError(status, message)`.
pub fn say<T>(status: u16, m: impl Into<String>) -> Result<T> {
    Err(Error::Say(status, m.into(), String::new()))
}

pub const DAY_MS: i64 = 86_400_000;

/// `${p}_${randomBytes(9).hex}`.
pub fn new_id(p: &str) -> String {
    let mut b = [0u8; 9];
    getrandom::fill(&mut b).expect("random bytes");
    format!(
        "{p}_{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}

/// "https://www.Acme.com/x" → "acme.com"; empty when it isn't one.
pub fn norm_domain(v: &Value) -> String {
    let s = if v.is_null() {
        String::new()
    } else {
        crate::toolkit::js::string(v)
    };
    norm_domain_str(&s)
}
pub fn norm_domain_str(s: &str) -> String {
    let d = crate::toolkit::js::trim(s).to_lowercase();
    let d = {
        let scheme = d
            .find("://")
            .filter(|&i| i > 0 && d[..i].bytes().all(|b| b.is_ascii_lowercase()));
        match scheme {
            Some(i) => d[i + 3..].to_owned(),
            None => d,
        }
    };
    let d = d.strip_prefix("www.").unwrap_or(&d);
    let d = d.split(['/', '?', '#', ':']).next().unwrap_or("");
    let ok = d.rsplit_once('.').is_some_and(|(head, tld)| {
        !head.is_empty()
            && tld.len() >= 2
            && tld.bytes().all(|b| b.is_ascii_lowercase())
            && head
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
    });
    if ok { d.to_owned() } else { String::new() }
}

/// sha256 hex, first 16 characters (Node `shortHash`).
pub fn short_hash(s: &str) -> String {
    use sha2::Digest;
    let d = sha2::Sha256::digest(s.as_bytes());
    d.iter().map(|x| format!("{x:02x}")).collect::<String>()[..16].to_owned()
}

/// One ABM worker job (max 2 attempts), replacing any waiting one with the same key.
pub async fn enqueue(db: &PgPool, task: &str, payload: Value, key: Option<String>) -> Result<()> {
    let mut j = gtm_jobs::NewJob::new(task, payload).max_attempts(2);
    if let Some(k) = key {
        j = j.key(k);
    }
    gtm_jobs::route::enqueue(db, j, false).await?;
    Ok(())
}

/// Node `classify` (engine/ai.ts): on mock data a stable pick; otherwise the judge through the data gateway.
pub async fn classify(
    question: &str,
    labels: &[String],
    context: gtm_ai::judgments::Context,
    company: &str,
) -> Result<(String, f64)> {
    use gtm_ai::judgments as j;
    if crate::outbound::is_mock() {
        let v = j::mock_classify(question, labels, &context);
        return Ok((v["label"].as_str().unwrap_or("").to_owned(), 0.));
    }
    let req = j::classify_request(question, labels, &context, company);
    let p = crate::outbound::providers_from_env()
        .ok_or_else(|| Error::Other("Live data isn't connected yet.".into()))?;
    let mut o =
        gtm_providers::CallOptions::new(req.workspace_id.clone(), req.idempotency_key.clone());
    o.max_cost_usd = Some(gtm_engine::managed::JUDGE_MAX_USD);
    let mut attempts = gtm_providers::Attempts::default();
    let r = p
        .call(
            req.endpoint,
            &req.body,
            &o,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .map_err(|e| Error::Other(e.0))?;
    let v = j::parse_classify(r.status, &r.body, r.cost_usd, labels)
        .map_err(|e| Error::Other(e.to_string()))?;
    // A cost the spending guard already kept is not returned to be charged again.
    let cost = if r.metered { 0. } else { r.cost_usd };
    Ok((v["label"].as_str().unwrap_or("").to_owned(), cost))
}

/// Credits for paid steps (CREDIT_USD, default 0.01).
pub fn credits() -> gtm_engine::ledger::Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| gtm_engine::ledger::Credits::new(v).ok())
        .unwrap_or_default()
}

/// A timestamp as Node's JSON shows it.
pub const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;
/// `to_char(x at time zone 'utc', …)` for a column.
pub fn iso(col: &str) -> String {
    format!("to_char({col} at time zone 'utc', {ISO})")
}
