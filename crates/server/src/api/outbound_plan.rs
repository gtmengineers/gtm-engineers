//! Plan a list (Node `app/api/outbound/plan/route.ts`): GET a plan (`?id=`) or the list of plans with the ICPs to start
//! from; POST create / add_source / preview / pull / domains, criteria / save_criteria / sample / rest / suggest_facts /
//! add_fact / people. Each source shows count and cost before anything is pulled.

use super::Api;
use super::outbound::{body, guard, ok};
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use gtm_areas::outbound::{self as ob, Error as ObError, listplan as lp, liststeps as ls, tbl};
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;

macro_rules! member {
    ($api:expr, $h:expr, $need:expr) => {
        match guard(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn reply(r: Result<Value, ObError>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(ObError::NotConnected(_)) => super::error(
            StatusCode::BAD_REQUEST,
            "Connect your Claude in Settings to plan a list",
        ),
        Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}
/// `String(x)` for an id from the body (missing → "undefined", which matches nothing).
fn id_of(v: &Value) -> String {
    tbl::js_string(v)
}
/// `b.x || null`.
fn or_null(v: &Value) -> Option<String> {
    tbl::truthy(v).then(|| tbl::s(v))
}

/// GET /api/outbound/plan.
pub async fn plan_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let (db, ws) = (&api.db, m.company_id.as_str());
    let r = async {
        if let Some(id) = q.get("id").filter(|x| !x.is_empty()) {
            let plan = lp::get_plan(db, ws, id).await?;
            let missing = lp::missing_domains(db, &plan["table_id"]).await?;
            return Ok(
                json!({ "plan": plan, "missing_domains": missing, "steps": ls::plan_steps(db, ws, id).await? }),
            );
        }
        let icps: Vec<Value> = ob::icps::list_icps(db, ws, false)
            .await?
            .into_iter()
            .map(|i| {
                let offer = if i["fields"]["offer"].is_null() {
                    json!("")
                } else {
                    i["fields"]["offer"].clone()
                };
                json!({ "id": i["id"], "name": i["name"], "offer": offer })
            })
            .collect();
        Ok(json!({ "plans": lp::list_plans(db, ws).await?, "icps": icps }))
    }
    .await;
    reply(r)
}

/// POST /api/outbound/plan.
pub async fn plan_post(State(api): State<Api>, headers: HeaderMap, raw: Bytes) -> Response {
    let b = body(&raw);
    let m = member!(api, headers, Access::Edit);
    let (db, ws) = (&api.db, m.company_id.as_str());
    let data = tbl::providers();
    let data = data.as_ref();
    let mock_ai = ob::writer_mock();
    let id = id_of(&b["id"]);
    let r = async {
        let action = b["action"].as_str().unwrap_or("");
        match action {
            "create" => {
                let plan = lp::create_plan(
                    db,
                    data,
                    ws,
                    mock_ai,
                    &b["offer"],
                    or_null(&b["icp_id"]).as_deref(),
                    or_null(&b["table_id"]).as_deref(),
                )
                .await?;
                return Ok(json!({ "plan": plan }));
            }
            "add_source" => {
                return Ok(
                    json!({ "plan": lp::add_source(db, ws, &id, &b["url"], &b["name"]).await? }),
                );
            }
            "preview" => {
                return Ok(
                    json!({ "plan": lp::preview_source(db, data, ws, &id, &b["source"]).await? }),
                );
            }
            "pull" => {
                let o = lp::Gather {
                    pages: b["pages"].clone(),
                    limit: b["limit"].clone(),
                    ..Default::default()
                };
                let mut r = lp::pull_source(db, data, ws, &id, &b["source"], &o).await?;
                let missing = lp::missing_domains(db, &r["table_id"]).await?;
                r["missing_domains"] = json!(missing);
                return Ok(r);
            }
            "domains" => return lp::find_missing_domains(db, ws, &id).await,
            _ => {}
        }
        // Fit criteria and the 1% sample, fact columns, people on two paths. Each answers with the steps.
        let mut out = match action {
            "criteria" => json!({ "criteria": ls::write_criteria(db, ws, mock_ai, &id).await? }),
            "save_criteria" => {
                json!({ "fit": ls::save_criteria(db, ws, &id, &b["criteria"]).await? })
            }
            "sample" => ls::score_sample(db, ws, &id).await?,
            "rest" => ls::score_rest(db, ws, &id).await?,
            "suggest_facts" => json!({ "facts": ls::suggest_facts(db, ws, mock_ai, &id).await? }),
            "add_fact" => ls::add_fact(db, ws, &id, &b["fact"]).await?,
            "people" => ls::find_people(db, ws, &id, b["generic"].as_bool()).await?,
            _ => return Err(ObError::Say("Unknown action".into())),
        };
        out["steps"] = ls::plan_steps(db, ws, &id).await?;
        Ok(out)
    }
    .await;
    reply(r)
}
