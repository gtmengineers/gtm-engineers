//! Connections → warehouse (Node `pipeline/wh/link.ts`): a tool turning active starts its sync (history first);
//! disconnected or expired pauses it. Called wherever connection statuses change (the connections refresh and
//! webhook, Disconnect, the Google Ads and LinkedIn Ads sign-ins). One small read when nothing changed.

use super::BUILTIN;
use super::sync::{disable_source, enable_source};
use sqlx::PgPool;

/// Connection tool key → warehouse source. HubSpot and Zoho CRM now connect through Composio like the rest (Node
/// started them from Nango's webhook), and Meta Ads. Bing: the customer's own API key, saved on Connections.
pub const WH_SOURCES: &[(&str, &str)] = &[
    ("search-console", "search_console"),
    ("analytics", "google_analytics"),
    ("bing-webmaster", "bing_webmaster"),
    ("meta-ads", "meta_ads"),
    ("hubspot", "hubspot"),
    ("zoho-crm", "zoho_crm"),
    ("salesforce", "salesforce"),
];

pub async fn sync_warehouse(db: &PgPool, company: &str) -> Result<(), super::sync::Error> {
    let keys: Vec<&str> = WH_SOURCES.iter().map(|x| x.0).collect();
    let map: serde_json::Map<String, serde_json::Value> = WH_SOURCES
        .iter()
        .map(|(k, v)| ((*k).to_owned(), serde_json::Value::from(*v)))
        .collect();
    let rows: Vec<(String, String, Option<bool>)> = sqlx::query_as(
        // HubSpot is on with its own key too, whatever the sign-in says.
        "select c.tool_key, c.status, s.enabled from (
             select tool_key, status from connections where company_id::text = $1 and tool_key = any($3) and not (tool_key = 'hubspot' and exists (select 1 from client_secrets where workspace_id::text = $1 and name = $4))
             union all select 'hubspot', 'active' from client_secrets where workspace_id::text = $1 and name = $4
             union all select 'hubspot', 'revoked' from wh.sources x where x.company_id::text = $1 and x.source = 'hubspot'
                and not exists (select 1 from connections where company_id::text = $1 and tool_key = 'hubspot') and not exists (select 1 from client_secrets where workspace_id::text = $1 and name = $4)) c
           left join wh.sources s on s.company_id::text = $1 and s.source = (($2::jsonb) ->> c.tool_key)",
    )
    .bind(company)
    .bind(serde_json::Value::Object(map))
    .bind(&keys)
    .bind(gtm_connections::hubspot_key::SECRET)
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
    // Microsoft Clarity is one of the added tools: on while it's there and signed in.
    let cl: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
        "select on_now, enabled from (
           select exists (select 1 from added_tools a where a.company_id::text = $1 and a.preset = 'clarity' and a.status = 'ok') as on_now,
                  (select s.enabled from wh.sources s where s.company_id::text = $1 and s.source = 'clarity') as enabled) x
          where on_now or enabled",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    // Any other tool signed in to from the directory: on while it's there.
    let apps: Vec<(String, bool, bool)> = sqlx::query_as(
        "select coalesce(a.source, s.source), a.source is not null, coalesce(s.enabled, false)
           from (select distinct 'app:' || (args->>0) as source from added_tools where company_id::text = $1 and transport = 'app' and status = 'ok') a
           full join (select source, enabled from wh.sources where company_id::text = $1 and source like 'app:%') s on s.source = a.source",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for (source, on, enabled) in apps {
        if on && !enabled {
            enable_source(db, BUILTIN, company, &source, None).await?;
        } else if !on && enabled {
            disable_source(db, company, &source).await?;
        }
    }
    if rows.is_empty() && li.is_none() && ga.is_none() && cl.is_none() {
        return Ok(());
    }
    for (row, source, tool) in [
        (li, "linkedin_ads", "linkedin-ads"),
        (ga, "google_ads", "google-ads"),
        (cl, "clarity", "clarity"),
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

/// Every company's connected tools, checked again: one connected before the app could store its data starts now.
pub async fn sync_all(db: &PgPool) -> Result<(), sqlx::Error> {
    let companies: Vec<String> = sqlx::query_scalar(
        "select distinct company_id::text from connections where status = 'active'
         union select workspace_id::text from client_secrets where name = 'key:hubspot'
         union select company_id::text from added_tools where (preset = 'clarity' or transport = 'app') and status = 'ok'",
    )
    .fetch_all(db)
    .await?;
    for co in companies {
        if let Err(e) = sync_warehouse(db, &co).await {
            eprintln!("warehouse link {co}: {e}");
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
