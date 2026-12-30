//! Every warehouse connector (Node `pipeline/wh/connectors/`). Each reads through the connections module: Search
//! Console, Google Analytics, Meta Ads, HubSpot and Zoho CRM on the company's Composio connection; Google Ads and
//! LinkedIn Ads on our own sign-ins; Bing on the pasted key.

pub mod app_pick;
pub mod apps;
pub mod bing;
pub mod clarity;
pub mod google_ads;
pub mod google_analytics;
pub mod hubspot;
pub mod linkedin_ads;
pub mod meta_ads;
pub mod salesforce;
pub mod search_console;
pub mod zoho_crm;

use super::{BUILTIN, Connector, Meta};
use std::sync::Arc;

fn meta(source: &str) -> Meta {
    *BUILTIN
        .iter()
        .find(|m| m.source == source)
        .expect("a built-in source")
}

/// Every connector, in Node's registration order.
pub fn all() -> Vec<Arc<dyn Connector>> {
    vec![
        Arc::new(search_console::SearchConsole),
        Arc::new(linkedin_ads::LinkedinAds),
        Arc::new(hubspot::Hubspot),
        Arc::new(zoho_crm::ZohoCrm),
        Arc::new(salesforce::Salesforce),
        Arc::new(google_analytics::GoogleAnalytics),
        Arc::new(meta_ads::MetaAds),
        Arc::new(bing::Bing),
        Arc::new(google_ads::GoogleAdsSource),
        Arc::new(clarity::ClaritySource),
    ]
}

/// `domainOf`: a website → its bare host ("" when it isn't one).
pub fn domain_of(v: &serde_json::Value) -> String {
    let s = match v {
        serde_json::Value::Null => String::new(),
        x => crate::toolkit::js::string(x),
    };
    let s = crate::toolkit::js::trim(&s).to_lowercase();
    if s.is_empty() {
        return String::new();
    }
    let full = if s.starts_with("http://") || s.starts_with("https://") {
        s
    } else {
        format!("https://{s}")
    };
    url::Url::parse(&full)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").map(str::to_owned).unwrap_or(h))
        .unwrap_or_default()
}

/// `new Date().toISOString()`.
pub fn now_iso(now: chrono::DateTime<chrono::Utc>) -> String {
    now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
