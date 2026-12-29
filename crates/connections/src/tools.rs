//! Which way each tool connects (live app `pipeline/connections/tools.ts`).

/// How a tool connects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// Composio, with this toolkit slug.
    Composio(&'static str),
    /// Our own app (Google Ads, LinkedIn Ads, X).
    Native,
    /// The customer pastes a key.
    UserKey,
    /// The customer's own AI sign-in.
    Ai,
    /// A file the customer uploads.
    Import,
}

pub const ROUTES: &[(&str, Via)] = &[
    ("search-console", Via::Composio("google_search_console")),
    ("analytics", Via::Composio("google_analytics")),
    ("meta-ads", Via::Composio("metaads")),
    ("linkedin", Via::Composio("linkedin")),
    ("wordpress", Via::Composio("wordpress")),
    ("webflow", Via::Composio("webflow")),
    ("github", Via::Composio("github")),
    ("mailchimp", Via::Composio("mailchimp")),
    ("kit", Via::Composio("kit")),
    // Their own Instagram (Business or Creator) for its posts and their numbers. "instagram" stays the saved-posts import.
    ("instagram-business", Via::Composio("instagram")),
    // Booking calendars: how many calls were booked (areas b/measure.rs).
    ("calendly", Via::Composio("calendly")),
    ("cal-com", Via::Composio("cal")),
    ("hubspot", Via::Composio("hubspot")),
    // Zoho CRM (was Nango in the open-source copy): Composio's Zoho toolkit, which keeps the account's region.
    ("zoho-crm", Via::Composio("zoho")),
    ("salesforce", Via::Composio("salesforce")),
    ("smartlead", Via::Composio("smartlead")),
    ("instantly", Via::Composio("instantly")),
    ("slack", Via::Composio("slack")),
    ("gdrive", Via::Composio("googledrive")),
    ("onedrive", Via::Composio("one_drive")),
    ("google-ads", Via::Native),
    ("linkedin-ads", Via::Native),
    ("x", Via::Native),
    ("claude", Via::Ai),
    ("bing-webmaster", Via::UserKey),
    ("image-gen", Via::UserKey),
    ("instagram", Via::Import),
];

pub fn via(tool: &str) -> Option<Via> {
    ROUTES.iter().find(|(k, _)| *k == tool).map(|(_, v)| *v)
}

fn env_name(prefix: &str, tool: &str) -> String {
    format!("{prefix}{}", tool.to_uppercase().replace('-', "_"))
}

/// The Composio toolkit for one of our tools (a `COMPOSIO_TOOLKIT_<TOOL>` setting wins).
pub fn toolkit_for(tool: &str) -> Option<String> {
    let slug = match via(tool) {
        Some(Via::Composio(slug)) => slug,
        // Our own Google app, or one click on the company's sign-ins account (the same tool, `google_ads.rs`).
        Some(Via::Native) if tool == "google-ads" => "googleads",
        _ => return None,
    };
    Some(
        std::env::var(env_name("COMPOSIO_TOOLKIT_", tool))
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| slug.to_owned()),
    )
}

/// A white-label sign-in setting for a tool (`COMPOSIO_AUTH_CONFIG_<TOOL>`), when the server has one.
pub fn auth_config_for(tool: &str) -> Option<String> {
    matches!(via(tool), Some(Via::Composio(_)))
        .then(|| std::env::var(env_name("COMPOSIO_AUTH_CONFIG_", tool)).ok())
        .flatten()
        .filter(|v| !v.is_empty())
}

/// Our tool key for a Composio toolkit slug.
pub fn key_for_toolkit(slug: &str) -> Option<&'static str> {
    let s = slug.to_lowercase();
    ROUTES
        .iter()
        .find(|(k, _)| toolkit_for(k).is_some_and(|t| t.to_lowercase() == s))
        .map(|(k, _)| *k)
}
