//! Table engine. Explicit database and provider ownership; no environment or credential reads.
pub mod api_step;
pub mod budgets;
pub mod cache;
pub mod credits;
pub mod data;
pub mod email_prefs;
pub mod executor;
pub mod ledger;
pub mod live;
mod live_signals;
pub mod lookup_op;
pub mod lookups;
mod mail;
pub mod managed;
mod mock;
mod mock_more;
pub mod regions;
pub mod registry;
pub mod report;
pub mod research_report;
pub mod runs;
#[cfg(test)]
mod sends_tests;
pub mod signals;
pub mod spend;
pub mod tables;
pub mod template;
pub mod toolkit;
pub mod types;
pub mod waterfall;
pub mod work_graph;

pub use gtm_db::PgPool;
use std::fmt;
pub use types::*;

#[derive(Debug)]
pub enum Error {
    Database(sqlx::Error),
    Message(String),
    Retryable(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(e) => e.fmt(f),
            Self::Message(s) | Self::Retryable(s) => s.fmt(f),
        }
    }
}
impl std::error::Error for Error {}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Message(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn bad(s: impl Into<String>) -> Error {
    Error::Message(s.into())
}
pub(crate) fn id(s: &str) -> Result<uuid::Uuid> {
    uuid::Uuid::parse_str(s).map_err(|e| bad(e.to_string()))
}
pub(crate) fn text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(a) => a.iter().map(text).collect::<Vec<_>>().join(","),
        serde_json::Value::Object(_) => "[object Object]".into(),
        _ => v.to_string(),
    }
}
