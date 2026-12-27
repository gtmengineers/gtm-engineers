//! Connections → warehouse (Node `pipeline/wh/link.ts`): a tool turning active starts its sync (history first);
//! disconnected or expired pauses it. Called wherever connection statuses change (the connections refresh and
//! webhook, Disconnect, the Google Ads and LinkedIn Ads sign-ins). One small read when nothing changed.

use super::BUILTIN;
use super::sync::{disable_source, enable_source};
use sqlx::PgPool;

/// Connection tool key → warehouse source. HubSpot and Zoho CRM now connect through Composio like the rest (Node
/// started them from Nango's webhook). Meta Ads is built but off, as in Node: add ("meta-ads", "meta_ads") to switch
/// it on. Bing: the customer's own API key, saved on Connections.
pub const WH_SOURCES: &[(&str, &str)] = &[
    ("search-console", "search_console"),
    ("analytics", "google_analytics"),
    ("bing-webmaster", "bing_webmaster"),
    ("hubspot", "hubspot"),
    ("zoho-crm", "zoho_crm"),
];

pub async fn sync_warehouse(db: &PgPool, company: &str) -> Result<(), super::sync::Error> {
    let keys: Vec<&str> = WH_SOURCES.iter().map(|x| x.0).collect();
    let map: serde_json::Map<String, serde_json::Value> = WH_SOURCES
        .iter()
        .map(|(k, v)| ((*k).to_owned(), serde_json::Value::from(*v)))
        .collect();
    let rows: Vec<(String, String, Option<bool>)> = sqlx::query_as(
        "select c.tool_key, c.status, s.enabled from connections c
           left join wh.sources s on s.company_id::text = c.company_id::text and s.source = (($2::jsonb) ->> c.tool_key)
         where c.company_id::text = $1 and c.tool_key = any($3)",
    )
    .bind(company)
    .bind(serde_json::Value::Object(map))
    .bind(&keys)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    // LinkedIn Ads comes through our own app (abm_linkedin): on once an ad account is picked.
    let li: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
        "select (l.status = 'active' and l.ad_account_id is not null), s.enabled
           from abm_linkedin l left join wh.sources s on s.company_id::text = l.company_id and s.source = 'linkedin_ads' where l.company_id = $1",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    // Google Ads is our own app too: on once the sign-in is active and ad accounts are picked.
    let ga: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
        "select (c.status = 'active' and jsonb_array_length(coalesce(c.prefs->'accounts', '[]'::jsonb)) > 0), s.enabled
           from connections c left join wh.sources s on s.company_id::text = c.company_id::text and s.source = 'google_ads'
          where c.company_id::text = $1 and c.tool_key = 'google-ads'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    if rows.is_empty() && li.is_none() && ga.is_none() {
        return Ok(());
    }
    for (row, source, tool) in [
        (li, "linkedin_ads", "linkedin-ads"),
        (ga, "google_ads", "google-ads"),
    ] {
        let Some((on, enabled)) = row else { continue };
        let (on, enabled) = (on.unwrap_or(false), enabled.unwrap_or(false));
        if on && !enabled {
            enable_source(db, BUILTIN, company, source, Some(tool)).await?;
        } else if !on && enabled {
            disable_source(db, company, source).await?;
        }
    }
    for (tool, status, enabled) in rows {
        let Some((_, src)) = WH_SOURCES.iter().find(|x| x.0 == tool) else {
            continue;
        };
        let (on, enabled) = (status == "active", enabled.unwrap_or(false));
        if on && !enabled {
            enable_source(db, BUILTIN, company, src, Some(&tool)).await?;
        } else if !on && enabled {
            disable_source(db, company, src).await?;
        }
    }
    Ok(())
}

/// The warehouse hook for the connections module: any change re-checks which sources run (errors only logged).
#[derive(Clone)]
pub struct Link {
    pub db: PgPool,
}
impl gtm_connections::AfterChange for Link {
    fn changed<'a>(
        &'a self,
        company: &'a str,
        _tools: &'a [String],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if let Err(e) = sync_warehouse(&self.db, company).await {
                eprintln!("warehouse link {company}: {e}");
            }
        })
    }
}
