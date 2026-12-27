use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

pub type RowValues = serde_json::Map<String, Value>;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnRecord {
    pub id: Uuid,
    pub table_id: Uuid,
    pub key: String,
    pub name: String,
    pub kind: String,
    pub config: Value,
    pub run_condition: Option<String>,
    pub depends_on: Vec<String>,
    pub position: i32,
    pub version: i32,
}
impl ColumnRecord {
    pub(crate) fn read(r: &sqlx::postgres::PgRow) -> std::result::Result<Self, sqlx::Error> {
        Ok(Self {
            id: r.try_get("id")?,
            table_id: r.try_get("table_id")?,
            key: r.try_get("key")?,
            name: r.try_get("name")?,
            kind: r.try_get("kind")?,
            config: r.try_get("config")?,
            run_condition: r.try_get("run_condition")?,
            depends_on: r.try_get("depends_on")?,
            position: r.try_get("position")?,
            version: r.try_get("version")?,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellJob {
    pub run_id: Uuid,
    pub row_id: Uuid,
    pub column_id: Uuid,
}
impl CellJob {
    pub fn job(&self) -> gtm_jobs::NewJob {
        gtm_jobs::NewJob::new("run_cell", serde_json::json!(self))
            .key(format!(
                "cell:{}:{}:{}",
                self.run_id, self.row_id, self.column_id
            ))
            .max_attempts(5)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpResult {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<Value>,
    pub cost_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treg_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retryable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl OpResult {
    pub fn new(kind: &str, data: Option<Value>, cost: f64, provider: &str) -> Self {
        Self {
            kind: kind.into(),
            data,
            raw: None,
            cost_usd: cost,
            provider: Some(provider.into()),
            treg_call_id: None,
            retryable: None,
            message: None,
        }
    }
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            retryable: Some(false),
            ..Self::new("error", None, 0., "none")
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub status: String,
    pub display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    pub cost: f64,
    pub payer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
impl Outcome {
    pub fn new(
        status: &str,
        display: impl Into<String>,
        data: Option<Value>,
        cost: f64,
        payer: &str,
    ) -> Self {
        Self {
            status: status.into(),
            display: display.into(),
            data,
            cost,
            payer: payer.into(),
            error: None,
        }
    }
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::new("error", "Error", None, 0., "none")
        }
    }
}
