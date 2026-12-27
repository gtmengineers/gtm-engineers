//! Bing Webmaster Tools on the customer's own pasted key, and which Search Console / Bing site we use (Node
//! `pipeline/search/bing.ts` connectBing, disconnectBing, chooseBingSite; `gsc.ts` chooseSite). The key is kept as
//! Node keeps it (client_secrets), checked with Bing before it's saved, never returned or logged.

use crate::search::Search;
use crate::search::bing::{self, BingError, BingSite, SECRET, TOOL};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9]{16,64}$").expect("re"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));

fn label(key: &str, sites: &[BingSite]) -> (String, String) {
    let v: Vec<&BingSite> = sites.iter().filter(|s| s.verified).collect();
    let tail: String = key
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let label = format!(
        "Key …{tail} · {} {}",
        v.len(),
        if v.len() == 1 { "site" } else { "sites" }
    );
    let hover = if v.is_empty() {
        "No verified sites under this key yet".to_owned()
    } else {
        let names: Vec<String> = v
            .iter()
            .take(15)
            .map(|s| {
                let u = SCHEME.replace(&s.url, "");
                u.strip_suffix('/').unwrap_or(&u).to_owned()
            })
            .collect();
        let more = if v.len() > 15 {
            format!(" and {} more", v.len() - 15)
        } else {
            String::new()
        };
        format!("Sites: {}{more}", names.join(", "))
    };
    (label, hover)
}

/// Paste a key: check it with Bing (lists the sites), save it, mark Bing connected, start the warehouse sync.
/// Returns (sites, label).
pub async fn connect_bing(
    s: &Search,
    company: &str,
    key: &str,
    user: &str,
) -> Result<(Vec<BingSite>, String), BingError> {
    let key = crate::toolkit::js::trim(key);
    if !KEY.is_match(key) {
        return Err(BingError {
            code: "bad_key",
            message: "That doesn't look like a Bing API key · copy it from Bing Webmaster Tools › Settings › API access".into(),
        });
    }
    let sites = bing::user_sites(s, key).await?;
    let db_err = |e: sqlx::Error| {
        eprintln!("bing connect: {e}");
        // No code: the route answers as Node's catch-all.
        BingError {
            code: "",
            message: "Couldn't connect Bing. Try again in a minute.".into(),
        }
    };
    gtm_connections::keys::secrets::put(&s.db, company, SECRET, Some(key))
        .await
        .map_err(db_err)?;
    let (l, hover) = label(key, &sites);
    let who = json!({ "label": l, "hover": hover, "for": null, "ok": true });
    sqlx::query(
        "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, connected_at, last_checked_at, last_error, account_info, account_info_at)
         values ($1::uuid, $2, 'native', null, 'active', $3, now(), now(), null, $4, now())
         on conflict (company_id, tool_key) do update set provider = 'native', status = 'active', connected_by = excluded.connected_by,
           connected_at = now(), last_checked_at = now(), last_error = null, account_info = excluded.account_info, account_info_at = now()",
    )
    .bind(company)
    .bind(TOOL)
    .bind(user)
    .bind(&who)
    .execute(&s.db)
    .await
    .map_err(db_err)?;
    if let Err(e) = super::wh::sync_warehouse(&s.db, company).await {
        eprintln!("bing warehouse: {e}");
    }
    Ok((sites, l))
}

pub async fn disconnect_bing(s: &Search, company: &str) -> Result<(), sqlx::Error> {
    sqlx::query("delete from client_secrets where workspace_id::text = $1 and name = $2")
        .bind(company)
        .bind(SECRET)
        .execute(&s.db)
        .await?;
    sqlx::query("update connections set status = 'revoked', last_checked_at = now() where company_id::text = $1 and tool_key = $2")
        .bind(company)
        .bind(TOOL)
        .execute(&s.db)
        .await?;
    if let Err(e) = super::wh::sync_warehouse(&s.db, company).await {
        eprintln!("bing warehouse: {e}");
    }
    Ok(())
}

/// The site kept for a tool (`connections.prefs.site`), None = automatic.
pub async fn chosen(s: &Search, company: &str, tool: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>(
        "select prefs->>'site' from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .flatten()
}

/// Pick the site for a tool (search-console or bing-webmaster); None = back to automatic.
pub async fn choose(
    s: &Search,
    company: &str,
    tool: &str,
    site: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update connections set prefs = case when $2::text is null then coalesce(prefs, '{}'::jsonb) - 'site'
           else coalesce(prefs, '{}'::jsonb) || jsonb_build_object('site', $2::text) end
         where company_id::text = $1 and tool_key = $3",
    )
    .bind(company)
    .bind(site)
    .bind(tool)
    .execute(&s.db)
    .await?;
    Ok(())
}

/// Bing sites as the screen gets them.
pub fn sites_json(sites: &[BingSite]) -> Value {
    Value::Array(
        sites
            .iter()
            .map(|x| json!({ "url": x.url, "verified": x.verified }))
            .collect(),
    )
}
