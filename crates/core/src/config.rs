//! Environment configuration. No dotenv, credential files, or home-directory fallback.
use std::fmt;
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);
impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError(pub Vec<String>);
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid configuration: {}", self.0.join("; "))
    }
}
impl std::error::Error for ConfigError {}
/// All direct process.env.X reads in app/, lib/, pipeline/, plus proxy.ts OWN_HOSTS.
/// Excludes e2e*, test*, *.check.*, *.test.*, *.spec.*, ops/query-plans.ts.
/// Optional fields retain absence because fallback and feature requirements depend on use.
/// Only DATABASE_URL is globally required; Supabase, AI and provider credentials
/// are feature-specific (local sign-in and mock providers remain possible).
/// All invalid numeric settings and missing required variables are reported together.
/// Empty-string `||` fallbacks apply to AI_BASE_URL, META_GRAPH_VERSION, NANGO_HOST,
/// GOOGLE_ADS_API_VERSION, LINKEDIN_API_VERSION, LINKEDIN_SCOPES and SHARED_SALT.
/// | Variable | Rust type | OSS default/fallback | Required at startup |
/// |---|---|---|---|
/// | `ABM_LINKEDIN_READONLY_ACCOUNTS` | `Option<String>` | empty list | no (integration-specific checks remain at use) |
/// | `ABM_SECRET_KEY` | `Option<Secret>` | hash of service-role key, database URL, or dev | no (integration-specific checks remain at use) |
/// | `ABM_TAG_SECRET` | `Option<Secret>` | hash of database URL or dev | no (integration-specific checks remain at use) |
/// | `AD_CHECKS` | `Option<String>` | enabled unless off | no (integration-specific checks remain at use) |
/// | `AI_API_KEY` | `Option<Secret>` | empty at AI client use | no (integration-specific checks remain at use) |
/// | `AI_BASE_URL` | `String` | https://openrouter.ai/api/v1 | no (integration-specific checks remain at use) |
/// | `AI_MODEL` | `Option<String>` | empty at AI client use | no (integration-specific checks remain at use) |
/// | `AI_MODEL_FAST` | `Option<String>` | AI_MODEL or empty | no (integration-specific checks remain at use) |
/// | `APP_URL` | `Option<String>` | caller dependent: NEXT_PUBLIC_APP_URL, request origin, or http://localhost:3300 | no (integration-specific checks remain at use) |
/// | `CLOUDFLARE_API_TOKEN` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `CLOUDFLARE_ZONE_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `COMPANY_NAME` | `Option<String>` | trimmed value or My company | no (integration-specific checks remain at use) |
/// | `COMPETITOR_KEYWORDS` | `f64` | 400 | no (integration-specific checks remain at use) |
/// | `COMPETITOR_MAX_RUN_USD` | `f64` | 15 | no (integration-specific checks remain at use) |
/// | `CREDIT_USD` | `f64` | 0.01 | no (integration-specific checks remain at use) |
/// | `DATABASE_URL` | `Secret` | unset | yes |
/// | `DB_POOL_MAX` | `f64` | 20 | no (integration-specific checks remain at use) |
/// | `EMAIL_FROM` | `Option<String>` | reports at APP_URL host or example.com | no (integration-specific checks remain at use) |
/// | `GEN_KEYS_SECRET` | `Option<Secret>` | X_TOKEN_KEY | no (integration-specific checks remain at use) |
/// | `GOOGLE_ADS_API_VERSION` | `String` | v26 | no (integration-specific checks remain at use) |
/// | `GOOGLE_ADS_CLIENT_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `GOOGLE_ADS_CLIENT_SECRET` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `GOOGLE_ADS_DEVELOPER_TOKEN` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `GOOGLE_ADS_REDIRECT_URI` | `Option<String>` | APP_URL + /api/connections/google-ads/callback | no (integration-specific checks remain at use) |
/// | `INLINE_CONCURRENCY` | `f64` | 8 | no (integration-specific checks remain at use) |
/// | `INSTANTLY_BASE_URL` | `String` | https://api.instantly.ai/api/v2 | no (integration-specific checks remain at use) |
/// | `LEADFEEDER_BASE_URL` | `String` | https://api.leadfeeder.com | no (integration-specific checks remain at use) |
/// | `LINKEDIN_API_TIER` | `Option<String>` | development unless standard | no (integration-specific checks remain at use) |
/// | `LINKEDIN_API_VERSION` | `String` | 202610 | no (integration-specific checks remain at use) |
/// | `LINKEDIN_CLIENT_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `LINKEDIN_CLIENT_SECRET` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `LINKEDIN_MATCHED_AUDIENCES` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `LINKEDIN_REDIRECT_URI` | `Option<String>` | APP_URL + /api/abm/linkedin/callback | no (integration-specific checks remain at use) |
/// | `LINKEDIN_SCOPES` | `String` | r_ads rw_ads r_ads_reporting w_organization_social | no (integration-specific checks remain at use) |
/// | `LP_CNAME_TARGET` | `Option<String>` | `pages.<own zone>` | no (integration-specific checks remain at use) |
/// | `LP_EDGE` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `LP_EDGE_KEY` | `Option<Secret>` | empty at edge verification use | no (integration-specific checks remain at use) |
/// | `LP_LOCAL_DIR` | `Option<String>` | cwd/.uploads | no (integration-specific checks remain at use) |
/// | `LP_SNAPSHOT_TTL_MS` | `f64` | 60000 | no (integration-specific checks remain at use) |
/// | `LP_VIEWS_FLUSH_MS` | `f64` | 30000 | no (integration-specific checks remain at use) |
/// | `META_GRAPH_URL` | `String` | https://graph.facebook.com | no (integration-specific checks remain at use) |
/// | `META_GRAPH_VERSION` | `String` | v26.0 | no (integration-specific checks remain at use) |
/// | `NANGO_HOST` | `String` | https://api.nango.dev | no (integration-specific checks remain at use) |
/// | `NANGO_SECRET_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `NANGO_WEBHOOK_SECRET` | `Option<Secret>` | empty at verification use | no (integration-specific checks remain at use) |
/// | `NEXT_PUBLIC_APP_URL` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `NEXT_PUBLIC_AUTH_GOOGLE` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `NEXT_PUBLIC_SUPABASE_ANON_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `NEXT_PUBLIC_SUPABASE_URL` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `NODE_ENV` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `OPENMAIL_API_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `OPENMAIL_BASE_URL` | `String` | https://api.openmail.sh | no (integration-specific checks remain at use) |
/// | `OPENMAIL_WEBHOOK_SECRET` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `OWNER_EMAILS` | `Option<String>` | empty list | no (integration-specific checks remain at use) |
/// | `OWN_HOSTS` | `Option<String>` | empty list | no (integration-specific checks remain at use) |
/// | `PIPELINE_PG_PORT` | `f64` | 54341 | no (integration-specific checks remain at use) |
/// | `PIPELINE_WEB_PORT` | `String` | 3300 | no (integration-specific checks remain at use) |
/// | `PROVIDER_MODE` | `Option<String>` | live unless mock | no (integration-specific checks remain at use) |
/// | `PR_MAIL_PROVIDER` | `String` | openmail | no (integration-specific checks remain at use) |
/// | `QUEUE_MODE` | `String` | graphile | no (integration-specific checks remain at use) |
/// | `R2_ACCESS_KEY_ID` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `R2_ACCOUNT_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `R2_BUCKET` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `R2_SECRET_ACCESS_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `RESEND_API_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `SEARCH_RETRY_MS` | `f64` | 3600000 | no (integration-specific checks remain at use) |
/// | `SHARED_DEMO` | `Option<String>` | enabled in mock unless off | no (integration-specific checks remain at use) |
/// | `SHARED_SALT` | `Secret` | gtme-shared-v1 | no (integration-specific checks remain at use) |
/// | `SKIP_ASK_READ` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `SKIP_STRUCTURE` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `SMARTLEAD_BASE_URL` | `String` | https://server.smartlead.ai/api/v1 | no (integration-specific checks remain at use) |
/// | `SNITCHER_BASE_URL` | `String` | https://api.snitcher.com/v1 | no (integration-specific checks remain at use) |
/// | `STRUCTURE_MAX_FILES` | `f64` | 200 | no (integration-specific checks remain at use) |
/// | `STRUCTURE_MAX_MS` | `f64` | 90000 | no (integration-specific checks remain at use) |
/// | `SUPABASE_SERVICE_ROLE_KEY` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `THREAD_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `TREG_BASE_URL` | `String` | https://treg.to | no (integration-specific checks remain at use) |
/// | `TREG_TOKEN` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `WEEKLY_PARALLEL` | `f64` | 4 | no (integration-specific checks remain at use) |
/// | `WORKER_CONCURRENCY` | `f64` | 24 | no (integration-specific checks remain at use) |
/// | `WORKSPACE_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `WRITER` | `Option<String>` | api unless mock | no (integration-specific checks remain at use) |
/// | `X_CLIENT_ID` | `Option<String>` | unset | no (integration-specific checks remain at use) |
/// | `X_CLIENT_SECRET` | `Option<Secret>` | unset | no (integration-specific checks remain at use) |
/// | `X_REDIRECT_URI` | `Option<String>` | APP_URL + /api/imports/x/callback | no (integration-specific checks remain at use) |
/// | `X_TOKEN_KEY` | `Option<Secret>` | hash of X_CLIENT_SECRET | no (integration-specific checks remain at use) |
#[derive(Debug, Clone)]
pub struct Config {
    pub abm_linkedin_readonly_accounts: Option<String>,
    pub abm_secret_key: Option<Secret>,
    pub abm_tag_secret: Option<Secret>,
    pub ad_checks: Option<String>,
    pub ai_api_key: Option<Secret>,
    pub ai_base_url: String,
    pub ai_model: Option<String>,
    pub ai_model_fast: Option<String>,
    pub app_url: Option<String>,
    pub cloudflare_api_token: Option<Secret>,
    pub cloudflare_zone_id: Option<String>,
    pub company_name: Option<String>,
    pub competitor_keywords: f64,
    pub competitor_max_run_usd: f64,
    pub credit_usd: f64,
    pub database_url: Secret,
    pub db_pool_max: f64,
    pub email_from: Option<String>,
    pub gen_keys_secret: Option<Secret>,
    pub google_ads_api_version: String,
    pub google_ads_client_id: Option<String>,
    pub google_ads_client_secret: Option<Secret>,
    pub google_ads_developer_token: Option<Secret>,
    pub google_ads_redirect_uri: Option<String>,
    pub inline_concurrency: f64,
    pub instantly_base_url: String,
    pub leadfeeder_base_url: String,
    pub linkedin_api_tier: Option<String>,
    pub linkedin_api_version: String,
    pub linkedin_client_id: Option<String>,
    pub linkedin_client_secret: Option<Secret>,
    pub linkedin_matched_audiences: Option<String>,
    pub linkedin_redirect_uri: Option<String>,
    pub linkedin_scopes: String,
    pub lp_cname_target: Option<String>,
    pub lp_edge: Option<String>,
    pub lp_edge_key: Option<Secret>,
    pub lp_local_dir: Option<String>,
    pub lp_snapshot_ttl_ms: f64,
    pub lp_views_flush_ms: f64,
    pub meta_graph_url: String,
    pub meta_graph_version: String,
    pub nango_host: String,
    pub nango_secret_key: Option<Secret>,
    pub nango_webhook_secret: Option<Secret>,
    pub next_public_app_url: Option<String>,
    pub next_public_auth_google: Option<String>,
    pub next_public_supabase_anon_key: Option<Secret>,
    pub next_public_supabase_url: Option<String>,
    pub node_env: Option<String>,
    pub openmail_api_key: Option<Secret>,
    pub openmail_base_url: String,
    pub openmail_webhook_secret: Option<Secret>,
    pub owner_emails: Option<String>,
    pub own_hosts: Option<String>,
    pub pipeline_pg_port: f64,
    pub pipeline_web_port: String,
    pub provider_mode: Option<String>,
    pub pr_mail_provider: String,
    pub queue_mode: String,
    pub r2_access_key_id: Option<Secret>,
    pub r2_account_id: Option<String>,
    pub r2_bucket: Option<String>,
    pub r2_secret_access_key: Option<Secret>,
    pub resend_api_key: Option<Secret>,
    pub search_retry_ms: f64,
    pub shared_demo: Option<String>,
    pub shared_salt: Secret,
    pub skip_ask_read: Option<String>,
    pub skip_structure: Option<String>,
    pub smartlead_base_url: String,
    pub snitcher_base_url: String,
    pub structure_max_files: f64,
    pub structure_max_ms: f64,
    pub supabase_service_role_key: Option<Secret>,
    pub thread_id: Option<String>,
    pub treg_base_url: String,
    pub treg_token: Option<Secret>,
    pub weekly_parallel: f64,
    pub worker_concurrency: f64,
    pub workspace_id: Option<String>,
    pub writer: Option<String>,
    pub x_client_id: Option<String>,
    pub x_client_secret: Option<Secret>,
    pub x_redirect_uri: Option<String>,
    pub x_token_key: Option<Secret>,
}
impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }
    pub fn from_lookup(mut get: impl FnMut(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let mut errors = Vec::new();
        let config = Self {
            abm_linkedin_readonly_accounts: get("ABM_LINKEDIN_READONLY_ACCOUNTS"),
            abm_secret_key: get("ABM_SECRET_KEY").map(Secret),
            abm_tag_secret: get("ABM_TAG_SECRET").map(Secret),
            ad_checks: get("AD_CHECKS"),
            ai_api_key: get("AI_API_KEY").map(Secret),
            ai_base_url: get("AI_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "https://openrouter.ai/api/v1".to_owned()),
            ai_model: get("AI_MODEL"),
            ai_model_fast: get("AI_MODEL_FAST"),
            app_url: get("APP_URL"),
            cloudflare_api_token: get("CLOUDFLARE_API_TOKEN").map(Secret),
            cloudflare_zone_id: get("CLOUDFLARE_ZONE_ID"),
            company_name: get("COMPANY_NAME"),
            competitor_keywords: number(&mut get, "COMPETITOR_KEYWORDS", 400.0, &mut errors),
            competitor_max_run_usd: number(&mut get, "COMPETITOR_MAX_RUN_USD", 15.0, &mut errors),
            credit_usd: number(&mut get, "CREDIT_USD", 0.01, &mut errors),
            database_url: Secret(
                get("DATABASE_URL")
                    .filter(|v| !v.is_empty())
                    .unwrap_or_default(),
            ),
            db_pool_max: number(&mut get, "DB_POOL_MAX", 20.0, &mut errors),
            email_from: get("EMAIL_FROM"),
            gen_keys_secret: get("GEN_KEYS_SECRET").map(Secret),
            google_ads_api_version: get("GOOGLE_ADS_API_VERSION")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "v26".to_owned()),
            google_ads_client_id: get("GOOGLE_ADS_CLIENT_ID"),
            google_ads_client_secret: get("GOOGLE_ADS_CLIENT_SECRET").map(Secret),
            google_ads_developer_token: get("GOOGLE_ADS_DEVELOPER_TOKEN").map(Secret),
            google_ads_redirect_uri: get("GOOGLE_ADS_REDIRECT_URI"),
            inline_concurrency: number(&mut get, "INLINE_CONCURRENCY", 8.0, &mut errors),
            instantly_base_url: get("INSTANTLY_BASE_URL")
                .unwrap_or_else(|| "https://api.instantly.ai/api/v2".to_owned()),
            leadfeeder_base_url: get("LEADFEEDER_BASE_URL")
                .unwrap_or_else(|| "https://api.leadfeeder.com".to_owned()),
            linkedin_api_tier: get("LINKEDIN_API_TIER"),
            linkedin_api_version: get("LINKEDIN_API_VERSION")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "202610".to_owned()),
            linkedin_client_id: get("LINKEDIN_CLIENT_ID"),
            linkedin_client_secret: get("LINKEDIN_CLIENT_SECRET").map(Secret),
            linkedin_matched_audiences: get("LINKEDIN_MATCHED_AUDIENCES"),
            linkedin_redirect_uri: get("LINKEDIN_REDIRECT_URI"),
            linkedin_scopes: get("LINKEDIN_SCOPES")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "r_ads rw_ads r_ads_reporting w_organization_social".to_owned()),
            lp_cname_target: get("LP_CNAME_TARGET"),
            lp_edge: get("LP_EDGE"),
            lp_edge_key: get("LP_EDGE_KEY").map(Secret),
            lp_local_dir: get("LP_LOCAL_DIR"),
            lp_snapshot_ttl_ms: number(&mut get, "LP_SNAPSHOT_TTL_MS", 60000.0, &mut errors),
            lp_views_flush_ms: number(&mut get, "LP_VIEWS_FLUSH_MS", 30000.0, &mut errors),
            meta_graph_url: get("META_GRAPH_URL")
                .unwrap_or_else(|| "https://graph.facebook.com".to_owned()),
            meta_graph_version: get("META_GRAPH_VERSION")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "v26.0".to_owned()),
            nango_host: get("NANGO_HOST")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "https://api.nango.dev".to_owned()),
            nango_secret_key: get("NANGO_SECRET_KEY").map(Secret),
            nango_webhook_secret: get("NANGO_WEBHOOK_SECRET").map(Secret),
            next_public_app_url: get("NEXT_PUBLIC_APP_URL"),
            next_public_auth_google: get("NEXT_PUBLIC_AUTH_GOOGLE"),
            next_public_supabase_anon_key: get("NEXT_PUBLIC_SUPABASE_ANON_KEY").map(Secret),
            next_public_supabase_url: get("NEXT_PUBLIC_SUPABASE_URL"),
            node_env: get("NODE_ENV"),
            openmail_api_key: get("OPENMAIL_API_KEY").map(Secret),
            openmail_base_url: get("OPENMAIL_BASE_URL")
                .unwrap_or_else(|| "https://api.openmail.sh".to_owned()),
            openmail_webhook_secret: get("OPENMAIL_WEBHOOK_SECRET").map(Secret),
            owner_emails: get("OWNER_EMAILS"),
            own_hosts: get("OWN_HOSTS"),
            pipeline_pg_port: number(&mut get, "PIPELINE_PG_PORT", 54341.0, &mut errors),
            pipeline_web_port: get("PIPELINE_WEB_PORT").unwrap_or_else(|| "3300".to_owned()),
            provider_mode: get("PROVIDER_MODE"),
            pr_mail_provider: get("PR_MAIL_PROVIDER").unwrap_or_else(|| "openmail".to_owned()),
            queue_mode: get("QUEUE_MODE").unwrap_or_else(|| "graphile".to_owned()),
            r2_access_key_id: get("R2_ACCESS_KEY_ID").map(Secret),
            r2_account_id: get("R2_ACCOUNT_ID"),
            r2_bucket: get("R2_BUCKET"),
            r2_secret_access_key: get("R2_SECRET_ACCESS_KEY").map(Secret),
            resend_api_key: get("RESEND_API_KEY").map(Secret),
            search_retry_ms: number(&mut get, "SEARCH_RETRY_MS", 3600000.0, &mut errors),
            shared_demo: get("SHARED_DEMO"),
            shared_salt: Secret(
                get("SHARED_SALT")
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "gtme-shared-v1".to_owned()),
            ),
            skip_ask_read: get("SKIP_ASK_READ"),
            skip_structure: get("SKIP_STRUCTURE"),
            smartlead_base_url: get("SMARTLEAD_BASE_URL")
                .unwrap_or_else(|| "https://server.smartlead.ai/api/v1".to_owned()),
            snitcher_base_url: get("SNITCHER_BASE_URL")
                .unwrap_or_else(|| "https://api.snitcher.com/v1".to_owned()),
            structure_max_files: number(&mut get, "STRUCTURE_MAX_FILES", 200.0, &mut errors),
            structure_max_ms: number(&mut get, "STRUCTURE_MAX_MS", 90000.0, &mut errors),
            supabase_service_role_key: get("SUPABASE_SERVICE_ROLE_KEY").map(Secret),
            thread_id: get("THREAD_ID"),
            treg_base_url: get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".to_owned()),
            treg_token: get("TREG_TOKEN").map(Secret),
            weekly_parallel: number(&mut get, "WEEKLY_PARALLEL", 4.0, &mut errors),
            worker_concurrency: number(&mut get, "WORKER_CONCURRENCY", 24.0, &mut errors),
            workspace_id: get("WORKSPACE_ID"),
            writer: get("WRITER"),
            x_client_id: get("X_CLIENT_ID"),
            x_client_secret: get("X_CLIENT_SECRET").map(Secret),
            x_redirect_uri: get("X_REDIRECT_URI"),
            x_token_key: get("X_TOKEN_KEY").map(Secret),
        };
        if config.database_url.expose().is_empty() {
            errors.push("DATABASE_URL is not set".to_owned());
        }
        if errors.is_empty() {
            Ok(config)
        } else {
            Err(ConfigError(errors))
        }
    }
}
fn number(
    get: &mut impl FnMut(&str) -> Option<String>,
    name: &str,
    default: f64,
    errors: &mut Vec<String>,
) -> f64 {
    match get(name) {
        None => default,
        Some(v) => {
            let v = v.trim_matches(crate::js::whitespace);
            if v.is_empty() {
                return 0.0;
            }
            match v.parse::<f64>() {
                Ok(n) if n.is_finite() => n,
                _ => {
                    errors.push(format!("{name} must be a finite number"));
                    default
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_and_invalid_are_collected() {
        let e = Config::from_lookup(|n| {
            if n == "DB_POOL_MAX" {
                Some("oops".into())
            } else {
                None
            }
        })
        .expect_err("invalid");
        assert_eq!(e.0.len(), 2);
        assert!(e.to_string().contains("DATABASE_URL is not set"));
    }
    #[test]
    fn defaults_and_redaction() {
        let c = Config::from_lookup(|n| (n == "DATABASE_URL").then(|| "private-db".into()))
            .expect("config");
        assert_eq!(c.db_pool_max, 20.0);
        assert_eq!(c.worker_concurrency, 24.0);
        assert!(c.ai_api_key.is_none());
        assert!(!format!("{c:?}").contains("private-db"));
        assert_eq!(format!("{:?}", c.database_url), "***");
    }
}
