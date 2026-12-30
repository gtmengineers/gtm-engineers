//! The AI's only window on the company's data, as tools for an outside AI (the rules and the reads: `gtm_areas::wh::ask`).

use crate::Ctx;
use gtm_areas::wh::ask;
use serde_json::Value;

pub const NAMES: &[&str] = &["warehouse_overview", "warehouse_query"];

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "warehouse_overview" => ask::overview(ctx.db, &ctx.workspace_id).await,
        "warehouse_query" => match a.get("sql").and_then(Value::as_str) {
            Some(sql) => ask::query(ctx.db, &ctx.workspace_id, sql).await,
            None => Err("Missing or bad input: sql".into()),
        },
        _ => return None,
    })
}
