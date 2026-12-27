//! The area builders' data tools (`abm.tool.*`, `outbound.tool.*`, `linkedin.postSearch`, `creatives.tool.*`,
//! `pr.tool.news`, `ads.tool.*`): the app's AREA_TOOLS. A company with its own ABM is sent to ABM's own panel.

use super::{AR, Cx};
use serde_json::Value;

/// Run one tool for the session's company.
pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    Ok(gtm_areas::b::areas::tool(&cx.api.db, &cx.s.company_id, name, b).await?)
}
