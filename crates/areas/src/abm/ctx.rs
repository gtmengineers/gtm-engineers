//! What ABM's plays, programs, assets, providers and signal plays need from outside, made once from the environment
//! (`from_env`) or by tests: the database, the company's AI (`Writer`, Node `writeFor`), Slack through the company's
//! Composio connection, the data gateway, LinkedIn (a program's ads touch), the page-version hook, and where the
//! visitor-ID products and G2 are (env overrides so tests point them at fakes).
use crate::pr::Writer;
use futures::future::BoxFuture;
use sqlx::PgPool;
use std::sync::Arc;

/// A program's "1:1 page" touch (Node `pages.versionForAccount(company, userId, account)` → its note).
/// Err: the words to show on the blocked touch.
pub type PageHook =
    Arc<dyn Fn(String, String, String) -> BoxFuture<'static, Result<String, String>> + Send + Sync>;

#[derive(Clone)]
pub struct Ctx {
    pub db: PgPool,
    pub writer: Arc<dyn Writer>,
    /// The Composio API (COMPOSIO_BASE_URL), for Slack alerts on the company's own connection.
    pub composio: String,
    /// The data gateway; None on mock data or when it isn't connected (the paid reads then miss).
    pub providers: Option<gtm_providers::Providers>,
    /// LinkedIn, for a program's ads touch.
    pub li: Option<crate::abm_linkedin::Li>,
    pub page: Option<PageHook>,
    pub http: reqwest::Client,
    /// Our own address (APP_URL), for webhook links.
    pub app_url: String,
    /// The ABM sealing key (`ABM_SECRET_KEY`, else derived as Node does).
    pub key: gtm_auth::sealed::Keys,
    pub snitcher: String,
    pub leadfeeder: String,
    pub g2: String,
    /// CREDIT_USD.
    pub credits: gtm_engine::ledger::Credits,
}

impl Ctx {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Self {
            db: db.clone(),
            writer: Arc::new(crate::pr::LiveWriter::from_env()),
            composio: gtm_connections::composio::Client::base_from_env(),
            providers: crate::outbound::providers_from_env(),
            li: Some(crate::abm_linkedin::Li::from_env(db.clone())),
            page: Some({
                let io = super::tag::TagIo::from_env(db.clone());
                Arc::new(move |company: String, user: String, account: String| {
                    let io = io.clone();
                    Box::pin(async move {
                        super::pages::version_for_account(&io, &company, &user, &account)
                            .await
                            .map(|v| v["note"].as_str().unwrap_or("").to_owned())
                            .map_err(|e| crate::toolkit::js::slice(&e.to_string(), 200))
                    }) as BoxFuture<'static, Result<String, String>>
                }) as PageHook
            }),
            http: gtm_providers::http_builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            app_url: get("APP_URL")
                .or_else(|| get("NEXT_PUBLIC_APP_URL"))
                .unwrap_or_else(|| "http://localhost:3300".into())
                .trim_end_matches('/')
                .to_owned(),
            key: crate::abm_linkedin::util::abm_key_from_env(),
            snitcher: get("SNITCHER_BASE_URL")
                .unwrap_or_else(|| "https://api.snitcher.com/v1".into()),
            leadfeeder: get("LEADFEEDER_BASE_URL")
                .unwrap_or_else(|| "https://api.leadfeeder.com".into()),
            g2: get("G2_BASE_URL").unwrap_or_else(|| "https://data.g2.com".into()),
            credits: super::credits(),
        }
    }
}
