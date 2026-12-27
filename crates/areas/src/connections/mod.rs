//! The Connections screens (Node `app/api/connections/*` and the teammate LinkedIn invite `app/api/connect/linkedin/*`)
//! on the one connections module (`gtm_connections`): Composio on the company's own key, Nango gone,
//! customers never see Composio's name. Ported from the open-source copy's behaviour (screens, JSON, messages) with
//! the live app's Composio mechanics (`pipeline/connections/linkedin-people.ts`, `whoami.ts`).
//!   linkedin  everyone's LinkedIn: who each person is, their pages, Post as, the 7-day connect links
//!   who       "Connected as …" for the other tools
//!   crm       CRM history into the warehouse (HubSpot, Zoho CRM)
//!   pasted    Bing's pasted key and the Search Console / Bing site choice
//!   wh        warehouse sources on and off (Node `wh/sync.ts` enable/disable, `wh/link.ts` syncWarehouse)

pub mod crm;
pub mod linkedin;
pub mod linkedin_health;
pub mod own_apps;
pub mod pasted;
pub mod wh;
pub mod who;

use gtm_connections::{ConnectError, composio::Client, keys, service::Service};
use sqlx::PgPool;

/// What the Connections screens need: the database, Composio's address and our own.
#[derive(Clone)]
pub struct Conns {
    pub db: PgPool,
    /// Composio's address (`COMPOSIO_BASE_URL`; tests point it at a fake).
    pub base: String,
    /// Our own address (`APP_URL`), for sign-in returns and connect links.
    pub app_url: String,
    /// Connect / disconnect turns warehouse syncs on or off at once.
    pub link: crate::wh::link::Link,
}

/// An error the screens show: `code` is not_configured | no_auth_config | refused (Node `ConnectError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}
impl Fail {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Fail {
            code,
            message: message.into(),
        }
    }
}
impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        eprintln!("connections: {e}");
        Fail::new("refused", "Couldn't do that · try again")
    }
}
impl From<ConnectError> for Fail {
    fn from(e: ConnectError) -> Self {
        match e {
            ConnectError::NotConfigured => Fail::new("not_configured", e.to_string()),
            ConnectError::NoAuthConfig => Fail::new("no_auth_config", e.to_string()),
            ConnectError::NotComposio => Fail::new("not_composio", e.to_string()),
            ConnectError::Refused(why) => {
                eprintln!("connections: {why}");
                Fail::new("refused", "Couldn't start connecting · try again")
            }
            ConnectError::Db(e) => e.into(),
        }
    }
}

impl Conns {
    pub fn new(db: PgPool, base: &str, app_url: &str) -> Self {
        Conns {
            link: crate::wh::link::Link { db: db.clone() },
            db,
            base: base.trim_end_matches('/').to_owned(),
            app_url: app_url.trim_end_matches('/').to_owned(),
        }
    }

    /// The company-wide statuses (connect, refresh, disconnect) from the connections module.
    pub fn service(&self) -> Service<'_> {
        Service {
            db: &self.db,
            base: self.base.clone(),
            app_url: self.app_url.clone(),
            after: &self.link,
        }
    }

    /// Connections can be made: the company has a Composio key (its own, or the server's). Node `configured()`.
    pub async fn ready(&self, company: &str) -> bool {
        matches!(keys::for_company(&self.db, company).await, Ok(Some(_)))
    }

    pub(crate) async fn client(&self, company: &str) -> Result<Client, Fail> {
        let key = keys::for_company(&self.db, company)
            .await?
            .ok_or_else(|| Fail::new("not_configured", "Connections aren't set up yet"))?;
        Ok(Client::new(&self.base, &key.value))
    }
}

/// `typeof v === "string" && v.trim()` → the trimmed text (Node `str` / `s` helpers).
pub(crate) fn text(v: Option<&serde_json::Value>) -> Option<String> {
    let s = v?.as_str()?;
    let t = crate::toolkit::js::trim(s);
    (!t.is_empty()).then(|| t.to_owned())
}
