//! Ads › Meta (Node `pipeline/ads/meta.ts`): every campaign in the picked Meta ad account with its numbers for the
//! range, read live with the company's own key. Same shape as the Google view: totals, then one row a campaign.

use super::publish::{Meta, MetaError};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// What counts as a conversion: leads, sign-ups and purchases Meta attributes (any of its pixel or on-Meta variants).
static CONV: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|\.)(lead|complete_registration|purchase|submit_application|contact|schedule|start_trial|subscribe)$")
        .expect("re")
});
static SIGNED_OUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)token|session").expect("re"));
/// `Number.isFinite(Number(x)) ? Number(x) : 0`.
fn num(x: &Value) -> f64 {
    let n = js::to_number(x);
    if n.is_finite() { n } else { 0. }
}

pub async fn meta_overview(m: &Meta, company: &str, range: u32) -> Result<Value, MetaError> {
    let v = m.view(company).await?;
    if v["connected"] != true {
        return Ok(json!({ "state": "not_connected" }));
    }
    if v["status"] == "expired" || v["status"] == "revoked" {
        let e = if v["lastError"].is_null() {
            json!("Meta signed us out · paste a new key")
        } else {
            v["lastError"].clone()
        };
        return Ok(json!({ "state": "reconnect", "error": e }));
    }
    let acc = &v["adAccount"];
    if !js::truthy(acc) {
        return Ok(json!({ "state": "pick_account" }));
    }
    let id = js::string(&acc["id"]);
    let act = if id.starts_with("act_") {
        id.clone()
    } else {
        format!("act_{id}")
    };
    let preset = match range {
        7 => "last_7d",
        90 => "last_90d",
        _ => "last_30d",
    };
    let read = async {
        let camps = m
            .call(
                company,
                "GET",
                &format!("{act}/campaigns"),
                &[
                    (
                        "fields",
                        json!("id,name,effective_status,objective,daily_budget,lifetime_budget"),
                    ),
                    ("limit", json!("200")),
                ],
            )
            .await?;
        let ins = m
            .call(
                company,
                "GET",
                &format!("{act}/insights"),
                &[
                    ("level", json!("campaign")),
                    (
                        "fields",
                        json!("campaign_id,spend,clicks,impressions,actions"),
                    ),
                    ("date_preset", json!(preset)),
                    ("limit", json!("500")),
                ],
            )
            .await?;
        Ok::<_, MetaError>((camps, ins))
    };
    let (camps, ins) = match read.await {
        Ok(x) => x,
        Err(e) if e.code == Some(190) || SIGNED_OUT.is_match(&e.message) => {
            return Ok(json!({ "state": "reconnect", "error": e.message }));
        }
        Err(e) => return Err(e),
    };
    let rows: Vec<Value> = ins["data"].as_array().cloned().unwrap_or_default();
    let mut campaigns: Vec<(f64, Value)> = camps["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let cid = js::string(&c["id"]);
            let none = json!({});
            let r = rows
                .iter()
                .rev()
                .find(|r| js::string(&r["campaign_id"]) == cid)
                .unwrap_or(&none);
            let conversions: f64 = r["actions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|a| CONV.is_match(&js::string(&a["action_type"])))
                .map(|a| num(&a["value"]))
                .sum();
            let cost = num(&r["spend"]);
            let name = if c["name"].is_null() {
                cid.clone()
            } else {
                js::string(&c["name"])
            };
            let status = if c["effective_status"].is_null() {
                String::new()
            } else {
                js::string(&c["effective_status"])
            };
            (
                cost,
                json!({ "id": cid, "name": name, "status": status.replace('_', " ").to_lowercase(),
                    "objective": if c["objective"].is_null() { Value::Null } else { c["objective"].clone() },
                    "budget": if js::truthy(&c["daily_budget"]) { js::jnum(num(&c["daily_budget"]) / 100.) } else { Value::Null },
                    "cost": js::jnum(cost), "clicks": js::jnum(num(&r["clicks"])), "impressions": js::jnum(num(&r["impressions"])),
                    "conversions": js::jnum(conversions) }),
            )
        })
        .collect();
    campaigns.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let sum = |k: &str| {
        campaigns
            .iter()
            .map(|(_, c)| c[k].as_f64().unwrap_or(0.))
            .sum::<f64>()
    };
    let total = json!({ "cost": js::jnum(sum("cost")), "clicks": js::jnum(sum("clicks")), "impressions": js::jnum(sum("impressions")), "conversions": js::jnum(sum("conversions")) });
    let currency = if acc["currency"].is_null() {
        json!("USD")
    } else {
        acc["currency"].clone()
    };
    Ok(
        json!({ "state": "ready", "account": { "id": acc["id"], "name": acc["name"], "currency": currency },
        "total": total, "campaigns": campaigns.into_iter().map(|(_, c)| c).collect::<Vec<_>>() }),
    )
}
