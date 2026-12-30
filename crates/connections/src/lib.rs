//! Customer tool connections: one module every agent uses. Today every
//! sign-in goes through Composio on the company's own Composio key (or the server's); our own sign-ins (Google Ads,
//! LinkedIn Ads, X now; more later) and pasted keys sit beside it. Nango is gone. Ported from the live app's
//! `pipeline/connections/composio.ts`, `composio-proxy.ts`, `tools.ts`. Customers never see Composio's name except
//! where they paste the key.

pub mod actions;
pub mod apps;
pub mod clarity;
pub mod composio;
pub mod google_ads;
pub mod hubspot_key;
pub mod keys;
pub mod mcp;
pub mod mcp_store;
pub mod own_apps;
pub mod proxy;
pub mod service;
pub mod tools;
pub mod usage;
pub mod webhook;

/// Our status words. Unknown provider words count as failed, so the screen shows "Reconnect".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Active,
    Initiated,
    Expired,
    Failed,
    Revoked,
    Inactive,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Active => "active",
            Status::Initiated => "initiated",
            Status::Expired => "expired",
            Status::Failed => "failed",
            Status::Revoked => "revoked",
            Status::Inactive => "inactive",
        }
    }
    /// Composio's status words → ours (live app `mapStatus`).
    pub fn from_composio(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "ACTIVE" => Status::Active,
            "INITIATED" | "INITIALIZING" => Status::Initiated,
            "EXPIRED" => Status::Expired,
            "INACTIVE" | "DISABLED" => Status::Inactive,
            "REVOKED" | "DELETED" => Status::Revoked,
            _ => Status::Failed,
        }
    }
}

/// Errors with the words the screen shows (never the service's own message or name).
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("Connections aren't set up yet")]
    NotConfigured,
    #[error("This tool isn't ready to connect yet")]
    NoAuthConfig,
    #[error("This one connects somewhere else")]
    NotComposio,
    /// The detail is for logs and admin only.
    #[error("Couldn't connect right now")]
    Refused(String),
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
}

/// What else changes when a company's connections change (Outbound's flags, the warehouse's sources, LinkedIn's
/// account details, who each tool is connected as). Wired by the areas that own them; tests use the default.
pub trait AfterChange: Send + Sync {
    fn changed<'a>(
        &'a self,
        _company: &'a str,
        _tools: &'a [String],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async {})
    }
}

/// Nothing else to update (tests, and until the areas are wired).
pub struct Nothing;
impl AfterChange for Nothing {}
