//! ABM on the customer's own LinkedIn ad account (Node `pipeline/abm/linkedin/`).
//! - `connection`: 3-legged OAuth sign-in (state in a sealed cookie), sealed tokens, refresh, the ad account pick.
//! - `resolve`: target accounts → LinkedIn organizations; LinkedIn's typeahead.
//! - `campaigns`: one campaign per tier as a DRAFT on LinkedIn; launched only by someone who can approve.
//! - `per_account`: reach, 1:1 and 1:few cluster drafts, the account's Ads tab, Matched Audiences (gated).
//! - `sync`: the daily results job and the ad signals it writes.
//!
//! Every LinkedIn call goes to `Li::rest` / `Li::oauth` (LINKEDIN_REST_URL / LINKEDIN_OAUTH_URL override them, so
//! tests point them at a fake). Tokens are never logged or echoed in errors.
// JS comparisons on numbers that may be NaN (`!(n >= min)` is true for NaN), kept on purpose.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod campaigns;
pub mod connection;
pub mod per_account;
pub mod resolve;
pub mod sync;
pub mod util;

use futures::future::BoxFuture;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
pub use util::{Fail, R};

/// The landing link a new 1:1 or cluster draft starts on (Node `abm-lp/ads-link.ts` defaultLanding): (company,
/// campaign name, campaign id, account id, industry) → a link, or "" to keep the site link.
pub type LandingHook = Arc<
    dyn Fn(String, String, String, Option<String>, Option<String>) -> BoxFuture<'static, String>
        + Send
        + Sync,
>;
/// After new ad signals (Node `afterSignals`: rescore, then let the plays look). Default: queue `abm_plays`.
pub type SignalsHook = Arc<dyn Fn(String) -> BoxFuture<'static, ()> + Send + Sync>;

/// Where LinkedIn is, our app on it, and the company's sealing key. Read from the environment once.
#[derive(Clone)]
pub struct Li {
    pub db: PgPool,
    pub http: reqwest::Client,
    /// `https://api.linkedin.com/rest`
    pub rest: String,
    /// `https://www.linkedin.com/oauth/v2`
    pub oauth: String,
    pub version: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    /// LINKEDIN_REDIRECT_URI, else this server's own callback.
    pub redirect: String,
    pub scopes: Vec<String>,
    /// LINKEDIN_API_TIER=standard lifts the 5 ad account cap.
    pub standard: bool,
    /// ABM_LINKEDIN_READONLY_ACCOUNTS: shown, never written to.
    pub readonly: Vec<String>,
    /// LINKEDIN_MATCHED_AUDIENCES=approved.
    pub matched: bool,
    pub key: gtm_auth::sealed::Keys,
    /// Our own address (APP_URL).
    pub app_url: String,
    /// The data gateway, for finding accounts' LinkedIn pages (None: not connected; a miss).
    pub providers: Option<gtm_providers::Providers>,
    pub credits: gtm_engine::ledger::Credits,
    /// The ABM tag's signing secret (link tokens on 1:1 landing pages).
    pub tag_secret: String,
    pub landing: Option<LandingHook>,
    pub after_signals: Option<SignalsHook>,
}

impl Li {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let app_url = get("APP_URL")
            .or_else(|| get("NEXT_PUBLIC_APP_URL"))
            .unwrap_or_else(|| "http://localhost:3300".into())
            .trim_end_matches('/')
            .to_owned();
        let providers =
            if get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live() {
                None
            } else {
                gtm_providers::Providers::new(
                    gtm_providers::Mode::Live,
                    get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                    get("TREG_TOKEN"),
                    Default::default(),
                )
                .ok()
            };
        Li {
            db,
            http: gtm_providers::http_builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            rest: get("LINKEDIN_REST_URL")
                .unwrap_or_else(|| "https://api.linkedin.com/rest".into())
                .trim_end_matches('/')
                .to_owned(),
            oauth: get("LINKEDIN_OAUTH_URL")
                .unwrap_or_else(|| "https://www.linkedin.com/oauth/v2".into())
                .trim_end_matches('/')
                .to_owned(),
            version: get("LINKEDIN_API_VERSION").unwrap_or_else(|| "202610".into()),
            client_id: get("LINKEDIN_CLIENT_ID"),
            client_secret: get("LINKEDIN_CLIENT_SECRET"),
            redirect: get("LINKEDIN_REDIRECT_URI")
                .unwrap_or_else(|| format!("{app_url}/api/abm/linkedin/callback")),
            scopes: std::env::var("LINKEDIN_SCOPES")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "r_ads rw_ads r_ads_reporting w_organization_social".into())
                .split([' ', '\t', '\n', ','])
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            standard: std::env::var("LINKEDIN_API_TIER").as_deref() == Ok("standard"),
            readonly: std::env::var("ABM_LINKEDIN_READONLY_ACCOUNTS")
                .unwrap_or_default()
                .split(',')
                .map(|x| x.trim().to_owned())
                .filter(|x| !x.is_empty())
                .collect(),
            matched: std::env::var("LINKEDIN_MATCHED_AUDIENCES").as_deref() == Ok("approved"),
            key: util::abm_key_from_env(),
            app_url,
            providers,
            credits: std::env::var("CREDIT_USD")
                .ok()
                .and_then(|v| v.parse().ok())
                .and_then(|v| gtm_engine::ledger::Credits::new(v).ok())
                .unwrap_or_default(),
            tag_secret: gtm_auth::compat::tag_secret(
                get("ABM_TAG_SECRET").as_deref(),
                std::env::var("DATABASE_URL").ok().as_deref(),
            ),
            landing: None,
            after_signals: None,
        }
    }

    pub fn configured(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }
    pub fn read_only(&self, id: &str) -> bool {
        self.readonly.iter().any(|x| x == id)
    }
}

/// One LinkedIn answer: status, the JSON body (null when none) and the new entity's id header.
#[derive(Debug, Clone)]
pub struct LiResponse {
    pub status: u16,
    pub body: Value,
    pub id: Option<String>,
}
