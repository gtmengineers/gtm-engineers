//! Outbound (Node `pipeline/outbound/`), part 1: setup and settings, ICPs, offers, AI contexts, segments, the copy
//! checks and frameworks, and what the screens read (Home, Review, Results, record pages). One file per Node file, same
//! names. Files marked "part" port only what these screens call; later parts extend them.

pub mod agent;
pub mod apikeys;
pub mod bookings;
pub mod campaign;
pub mod checks;
pub mod columns;
pub mod contexts;
pub mod diagnose;
pub mod enrich;
pub mod finding;
pub mod frameworks;
pub mod goes;
pub mod health;
pub mod icp_pick;
pub mod icp_split;
pub mod icps;
pub mod linkedin_send;
pub mod listplan;
pub mod listscore;
pub mod liststeps;
pub mod r#loop;
pub mod metrics;
pub mod more;
pub mod needs;
pub mod offer;
pub mod onemessage;
pub mod ownkeys;
pub mod planner;
pub mod ramp;
pub mod registries;
pub mod replies;
pub mod rules;
pub mod saved;
pub mod search;
pub mod search_into;
pub mod segments;
pub mod send;
pub mod sender;
pub mod settings;
pub mod shared;
pub mod similarity;
pub mod spin;
pub mod tableio;
pub mod tablemeta;
pub mod tabletools;
pub mod tbl;
pub mod tsched;
pub mod views;
pub mod wf;

use serde_json::Value;

#[derive(Debug)]
pub enum Error {
    Db(sqlx::Error),
    /// Words the person is shown.
    Say(String),
    /// The server has no AI key (Node's `WriterNotConnected`).
    NotConnected(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Db(e) => e.fmt(f),
            Error::Say(s) | Error::NotConnected(s) => f.write_str(s),
        }
    }
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        match e {
            // Node's `one()` with nothing found.
            sqlx::Error::RowNotFound => Error::Say("Expected a row, got none".into()),
            e => Error::Db(e),
        }
    }
}
impl From<gtm_engine::Error> for Error {
    fn from(e: gtm_engine::Error) -> Self {
        match e {
            gtm_engine::Error::Database(d) => Error::from(d),
            other => Error::Say(other.to_string()),
        }
    }
}
impl From<crate::plays::engine::Error> for Error {
    fn from(e: crate::plays::engine::Error) -> Self {
        match e {
            crate::plays::engine::Error::Db(d) => Error::from(d),
            crate::plays::engine::Error::Say(s) => Error::Say(s),
        }
    }
}
impl From<gtm_ai::Error> for Error {
    fn from(e: gtm_ai::Error) -> Self {
        if e.not_connected {
            Error::NotConnected(e.message)
        } else {
            Error::Say(e.message)
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn say<T>(s: impl Into<String>) -> Result<T> {
    Err(Error::Say(s.into()))
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}
static FORCED_MOCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Tests: mock data and the stand-in writer for this process, as `PROVIDER_MODE=mock WRITER=mock` (the workspace
/// forbids `unsafe`, so tests can't set the environment).
pub fn force_mock() {
    FORCED_MOCK.store(true, std::sync::atomic::Ordering::Relaxed);
}
fn forced() -> bool {
    FORCED_MOCK.load(std::sync::atomic::Ordering::Relaxed)
}
/// `PROVIDER_MODE=mock` (Node `isMock`).
pub fn is_mock() -> bool {
    forced() || (env("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live())
}
/// `WRITER=mock` (Node `writer() === "mock"`). Never in a live app.
pub fn writer_mock() -> bool {
    forced() || (env("WRITER").as_deref() == Some("mock") && !gtm_providers::app_live())
}
/// The server's AI (AI_API_KEY / AI_MODEL). Calls fail with "not connected" when it isn't set.
pub fn ai() -> Result<gtm_ai::Client> {
    Ok(gtm_ai::Client::new(gtm_ai::Config::from_lookup(env))?)
}

/// Node `writeOrExtract`: WRITER=mock answers with the stand-in; otherwise the server's AI (an error when it has no key,
/// never the stand-in: Rust's own helper falls back to it on mock data, Node doesn't).
pub async fn write_or_extract(
    prompt: &str,
    schema: Option<&Value>,
    context: &Value,
) -> Result<Value> {
    if writer_mock() {
        return Ok(gtm_ai::writer::mock_write(context));
    }
    let mut c = ai()?;
    if !c.config.configured() {
        return Err(Error::NotConnected(
            "Connect your AI in Settings › Your AI".into(),
        ));
    }
    c.config.mock = false;
    Ok(c.write_or_extract(prompt, schema, context).await?)
}

/// Node `cliTurn(prompt, {timeoutMs, fast})`: one AI answer as text.
pub async fn cli_turn(prompt: &str, fast: bool, timeout_ms: u64) -> Result<String> {
    if writer_mock() {
        return say("cliTurn is not used with WRITER=mock");
    }
    let c = ai()?;
    let o = gtm_ai::ChatOptions {
        timeout_ms: Some(timeout_ms),
        ..Default::default()
    };
    Ok(c.complete(prompt, None, fast, &o).await?)
}

/// The first `{…}` to the last `}` in a text (Node `text.match(/\{[\s\S]*\}/)`).
pub fn json_in(text: &str) -> Option<Value> {
    let a = text.find('{')?;
    let b = text.rfind('}')?;
    if b < a {
        return None;
    }
    serde_json::from_str(&text[a..=b]).ok()
}

/// Node `listplan.think`: one JSON answer from the AI (research and judgment, never copy); WRITER=mock uses `mock`.
pub async fn think(prompt: &str, mock: impl FnOnce() -> Value) -> Result<Value> {
    if writer_mock() {
        return Ok(mock());
    }
    let text = cli_turn(
        &format!("{prompt}\n\nReply with only one JSON object, nothing else."),
        false,
        180_000,
    )
    .await?;
    let Some(a) = text.find('{') else {
        return say("The AI didn't return a plan; try again");
    };
    let b = text.rfind('}').filter(|b| *b >= a);
    let Some(b) = b else {
        return say("The AI didn't return a plan; try again");
    };
    serde_json::from_str(&text[a..=b]).map_err(|e| Error::Say(e.to_string()))
}

/// `String(x ?? "")`.
pub(crate) fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        crate::toolkit::js::string(v)
    }
}
/// `String(x ?? "").trim()`.
pub(crate) fn st(v: &Value) -> String {
    crate::toolkit::js::trim(&s(v)).to_owned()
}
/// A number as JSON writes it.
pub(crate) fn n(x: f64) -> Value {
    crate::toolkit::js::jnum(x)
}
/// `x.toLocaleString("en-US")`.
pub(crate) fn fmt(x: f64) -> String {
    crate::toolkit::js::locale(x)
}

/// Paid data for a call made from these screens: demo answers (None) on mock data; else live through the data
/// gateway on TREG_TOKEN, as the table engine does.
pub fn providers_from_env() -> Option<gtm_providers::Providers> {
    if is_mock() {
        return None;
    }
    let base = env("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into());
    gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        base,
        env("TREG_TOKEN"),
        Default::default(),
    )
    .ok()
}

/// One registry operation for a workspace (Node `callOperation(getOperation(id), input, {workspaceId, …})`).
pub async fn call_op(
    db: &sqlx::PgPool,
    ws: &str,
    op: &str,
    input: &Value,
    row: Option<&str>,
    column: &str,
) -> Result<gtm_engine::data::CallResult> {
    let op = gtm_engine::registry::get_operation(op)?;
    let Ok(w) = ws.parse::<uuid::Uuid>() else {
        return say("Unknown workspace");
    };
    let mut o = gtm_engine::data::CallOptions::new(w);
    o.providers = providers_from_env();
    o.row_id = row.and_then(|r| r.parse().ok());
    o.column_key = Some(column.into());
    Ok(gtm_engine::data::call_operation(db, &op, input, &o, chrono::Utc::now()).await?)
}
