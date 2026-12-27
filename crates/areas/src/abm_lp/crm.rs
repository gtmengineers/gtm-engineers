//! Company pages › Send to CRM (Node `pipeline/abm-lp/crm.ts`): each account's page link written to the "ABM page link"
//! property of its HubSpot company. Accounts not matched to a HubSpot company are skipped and counted.

use super::base::{self, ToolError, js_str};
use super::{Lp, LpError, R};
use serde_json::{Value, json};

const CREATE_PROPS: &str = "HUBSPOT_CREATE_BATCH_OF_PROPERTIES";
const UPDATE_COMPANIES: &str = "HUBSPOT_HUBSPOT_UPDATE_COMPANIES";
fn link_prop() -> Value {
    json!({ "name": "abm_page_link", "label": "ABM page link", "type": "string", "fieldType": "text", "groupName": "companyinformation" })
}
fn not_connected() -> LpError {
    LpError::new(
        409,
        "Connect HubSpot first (Connections), then send the links",
    )
}

/// → `{ sent, skipped }` (Node `sendLinksToCrm`).
pub async fn send_links_to_crm(
    lp: &Lp,
    company: &str,
    page_id: &str,
    account_ids: &Value,
) -> R<Value> {
    let mut ids: Vec<String> = vec![];
    for a in account_ids.as_array().into_iter().flatten().map(js_str) {
        if !ids.contains(&a) {
            ids.push(a);
        }
    }
    ids.truncate(500);
    if ids.is_empty() {
        return Err(LpError::new(400, "Pick the companies first"));
    }
    let page = super::pages::get_page(lp, company, page_id).await?;
    let (doc, _) = base::flow_load(&lp.db, company).await?;
    let url = super::serve::base_url(lp, company, &page).await?;
    let accs = doc["accounts"].as_array().cloned().unwrap_or_default();
    let matched: Vec<&Value> = ids
        .iter()
        .filter_map(|id| accs.iter().find(|a| a["id"] == json!(id)))
        .filter(|a| base::truthy(&a["crm"]["id"]))
        .collect();
    if matched.is_empty() {
        return Ok(json!({ "sent": 0, "skipped": ids.len() }));
    }
    let ex = |slug: &'static str, args: Value| async move {
        base::exec(
            &lp.db,
            &lp.env.composio_base,
            company,
            slug,
            "hubspot",
            &args,
        )
        .await
    };
    match ex(
        CREATE_PROPS,
        json!({ "objectType": "companies", "inputs": [link_prop()] }),
    )
    .await
    {
        Ok(_) => {}
        Err(ToolError::NotConnected(_)) => return Err(not_connected()),
        Err(ToolError::Failed(m)) if m.to_lowercase().contains("exist") => {}
        Err(ToolError::Failed(m)) => return Err(LpError::internal(m)),
    }
    let toks = base::tokens_for(
        &lp.db,
        &lp.env.tag_secret,
        company,
        &matched.iter().map(|a| js_str(&a["id"])).collect::<Vec<_>>(),
    )
    .await?;
    let inputs: Vec<Value> = matched
        .iter()
        .map(|a| json!({ "id": a["crm"]["id"], "properties": { "abm_page_link": format!("{url}?a={}", js_str(&toks[js_str(&a["id"]).as_str()])) } }))
        .collect();
    for part in inputs.chunks(100) {
        match ex(UPDATE_COMPANIES, json!({ "inputs": part })).await {
            Ok(_) => {}
            Err(ToolError::NotConnected(_)) => return Err(not_connected()),
            Err(ToolError::Failed(m)) => return Err(LpError::internal(m)),
        }
    }
    Ok(json!({ "sent": matched.len(), "skipped": ids.len() - matched.len() }))
}
