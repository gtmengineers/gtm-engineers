//! Social (Node `pipeline/social/`): the trending feed behind Viral posts (LinkedIn and X per topic, at real data
//! cost), talking points and posts to comment on (written by the server's AI from posts already read, no data cost),
//! and LinkedIn posting from the workspace document every minute through the company's connections.

pub mod comments;
pub mod publish;
pub mod talking;
pub mod trending;

use crate::write::{Ai, BoxFut, ServerAi};
use gtm_engine::ledger::Credits;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;

/// One trending search: (ok, posts, what it cost).
pub type Found = (bool, Vec<Value>, f64);
/// The paid searches (Node `TrendIo`). `Live` goes through the data gateway; tests pass a fake.
pub trait TrendIo: Send + Sync {
    fn search<'a>(
        &'a self,
        company: &'a str,
        network: &'a str,
        topic: &'a str,
        lang: &'a str,
        key: &'a str,
    ) -> BoxFut<'a, Found>;
}

/// The data gateway (`TREG_TOKEN`); without it nothing answers (as Node with no token).
pub struct LiveTrends {
    pub providers: Option<gtm_providers::Providers>,
}
impl LiveTrends {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let providers = (get("PROVIDER_MODE").as_deref() != Some("mock")
            || gtm_providers::app_live())
        .then(|| {
            gtm_providers::Providers::new(
                gtm_providers::Mode::Live,
                get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                get("TREG_TOKEN"),
                Default::default(),
            )
            .ok()
        })
        .flatten();
        Self { providers }
    }
}
/// X's language filter for a "Write in" language; none (every language) for one X has no code for.
pub fn x_lang(lang: &str) -> String {
    let base = lang.split('-').next().unwrap_or("");
    let code = match base {
        "id" => "in",
        "he" => "iw",
        b if b.len() == 2 && b.bytes().all(|c| c.is_ascii_lowercase()) => b,
        _ => return String::new(),
    };
    format!(" lang:{code}")
}
impl TrendIo for LiveTrends {
    fn search<'a>(
        &'a self,
        company: &'a str,
        network: &'a str,
        topic: &'a str,
        lang: &'a str,
        key: &'a str,
    ) -> BoxFut<'a, Found> {
        Box::pin(async move {
            let Some(p) = self
                .providers
                .as_ref()
                .filter(|p| p.data_connected_for(company))
            else {
                return (false, vec![], 0.);
            };
            let mut attempts = gtm_providers::Attempts::default();
            let now = chrono::Utc::now().timestamp_millis();
            let r = if network == "x" {
                let q = if topic.chars().any(char::is_whitespace) {
                    format!("\"{topic}\"")
                } else {
                    topic.to_owned()
                };
                let since = (chrono::Utc::now() - chrono::Duration::days(2)).format("%Y-%m-%d");
                let body = serde_json::json!({ "q": format!("{q} min_faves:20{} -filter:replies since:{since}", x_lang(lang)) });
                let mut o = gtm_providers::CallOptions::new(company, format!("trend:x:{key}"));
                o.max_cost_usd = Some(0.02);
                p.call("treg.x.search.posts", &body, &o, &mut attempts, now)
                    .await
            } else {
                let mut o = gtm_providers::CallOptions::new(company, format!("trend:li:{key}"));
                o.method = reqwest::Method::GET;
                o.max_cost_usd = Some(0.02);
                o.query = [
                    ("search", topic),
                    ("postedLimit", "week"),
                    ("sortBy", "relevance"),
                    ("page", "1"),
                ]
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
                p.call(
                    "harvestapi.linkedin.post.search",
                    &serde_json::json!({}),
                    &o,
                    &mut attempts,
                    now,
                )
                .await
            };
            match r {
                Ok(r) => {
                    let ok = (200..300).contains(&r.status) && !r.treg_error;
                    let posts = match (ok, network) {
                        (false, _) => vec![],
                        (true, "x") => trending::from_x(&r.body, topic),
                        _ => trending::from_linkedin(&r.body, topic),
                    };
                    (ok, posts, r.cost_usd)
                }
                Err(_) => (false, vec![], 0.),
            }
        })
    }
}

#[derive(Clone)]
pub struct Social {
    pub db: PgPool,
    pub ai: Arc<dyn Ai>,
    pub trends: Arc<dyn TrendIo>,
    pub credits: Credits,
    pub linkedin: Arc<dyn publish::LinkedInFor>,
    pub files: gtm_files::Store,
}
impl Social {
    pub fn from_env(db: PgPool) -> Self {
        let credits = std::env::var("CREDIT_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Self {
            linkedin: Arc::new(publish::Composio {
                db: db.clone(),
                base: gtm_connections::composio::Client::base_from_env(),
            }),
            db,
            ai: Arc::new(ServerAi::from_env()),
            trends: Arc::new(LiveTrends::from_env()),
            credits,
            files: gtm_files::Store::from_env(),
        }
    }
}

/// A timestamp column as JavaScript's `toISOString()` (what Node's JSON shows for a Date).
pub(crate) fn iso(col: &str) -> String {
    format!(r#"to_char({col} at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')"#)
}
