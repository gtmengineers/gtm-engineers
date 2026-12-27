//! Every setting a server install reads, in one list (the app's `pipeline/ops/setup.ts`): what it unlocks, whether the
//! install needs it, and `gtm-server setup-check`'s plain report of what's set and what's missing. Values are never
//! printed. For whoever runs a server install, never shown to customers in the app.
use serde_json::{Value, json};

pub struct Setting {
    pub key: &'static str,
    pub group: &'static str,
    pub required: bool,
    pub unlocks: &'static str,
    pub example: Option<&'static str>,
    pub secret: bool,
}

/// The app's SETTINGS, in its order (generated from `.pa-ref`, checked by `tests/setup_vectors.rs`).
#[rustfmt::skip]
pub const SETTINGS: &[Setting] = &[
    Setting { key: "APP_URL", group: "Server", required: true, unlocks: "Links in emails and sign-in (your address, https://app.your-domain.com)", example: Some("https://app.example.com"), secret: false },
    Setting { key: "POSTGRES_PASSWORD", group: "Server", required: true, unlocks: "The database password (Docker Compose builds DATABASE_URL from it)", example: Some("change-me-long-random"), secret: true },
    Setting { key: "DATABASE_URL", group: "Server", required: false, unlocks: "Only to use your own Postgres instead of the bundled one", example: None, secret: true },
    Setting { key: "ADMIN_EMAILS", group: "Server", required: true, unlocks: "Who can open Admin and gets health alerts (comma-separated)", example: Some("you@example.com"), secret: false },
    Setting { key: "COMPANY_NAME", group: "Server", required: false, unlocks: "Your first company's name (ADMIN_EMAILS become its owners)", example: Some("My company"), secret: false },
    Setting { key: "PAIR_CODE", group: "Server", required: false, unlocks: "Always on: a code (8+ characters) that signs your Mac app or browser in as the first owner, no email needed", example: None, secret: true },
    Setting { key: "COMPANY_DOMAIN", group: "Server", required: false, unlocks: "Your first company's website", example: Some("example.com"), secret: false },
    Setting { key: "WORKER_CONCURRENCY", group: "Server", required: false, unlocks: "Background jobs at once (default 4)", example: Some("4"), secret: false },
    Setting { key: "GOOGLE_CLIENT_ID", group: "Sign-in", required: false, unlocks: "Sign in with Google (email links work without it)", example: None, secret: false },
    Setting { key: "GOOGLE_CLIENT_SECRET", group: "Sign-in", required: false, unlocks: "Sign in with Google", example: None, secret: true },
    Setting { key: "MAIL_MODE", group: "Email", required: true, unlocks: "live sends sign-in links, invites and alerts; anything else prints links to the server log", example: Some("live"), secret: false },
    Setting { key: "RESEND_API_KEY", group: "Email", required: false, unlocks: "Email through Resend (the default; or SMTP_URL)", example: None, secret: true },
    Setting { key: "SMTP_URL", group: "Email", required: false, unlocks: "Email through any SMTP server instead of Resend (smtp://user:pass@host:587)", example: None, secret: true },
    Setting { key: "MAIL_FROM", group: "Email", required: false, unlocks: "Who emails come from (a domain verified with your email provider)", example: Some("GTM Engineers <hello@example.com>"), secret: false },
    Setting { key: "ANTHROPIC_API_KEY", group: "Company AI", required: false, unlocks: "Background and scheduled work (digests, drafts on a schedule); people's own asks use their Mac app", example: None, secret: true },
    Setting { key: "AI_MODEL", group: "Company AI", required: false, unlocks: "Which model background work uses (default set in the app)", example: None, secret: false },
    Setting { key: "TREG_TOKEN", group: "Data", required: false, unlocks: "Keyword, SERP, AI answer, people and company data (paid per call)", example: None, secret: true },
    Setting { key: "TREG_BASE_URL", group: "Data", required: false, unlocks: "Only for a different data gateway address", example: None, secret: false },
    Setting { key: "COMPOSIO_API_KEY", group: "Connections", required: false, unlocks: "Search Console, LinkedIn, Mailchimp, GitHub, Gmail and other tools the company connects", example: None, secret: true },
    Setting { key: "COMPOSIO_AUTH_CONFIG_SEARCH_CONSOLE", group: "Connections", required: false, unlocks: "Signing in to Search Console from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_AUTH_CONFIG_LINKEDIN", group: "Connections", required: false, unlocks: "Signing in to LinkedIn from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_AUTH_CONFIG_GOOGLE_ADS", group: "Connections", required: false, unlocks: "Signing in to Google Ads from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_AUTH_CONFIG_LINKEDIN_ADS", group: "Connections", required: false, unlocks: "Signing in to LinkedIn Ads from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_AUTH_CONFIG_GITHUB", group: "Connections", required: false, unlocks: "Signing in to GitHub from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_AUTH_CONFIG_SLACK", group: "Connections", required: false, unlocks: "Signing in to Slack from Connections (its Composio auth config id)", example: None, secret: false },
    Setting { key: "COMPOSIO_WEBHOOK_SECRET", group: "Connections", required: false, unlocks: "Composio's events (a connection signed out)", example: None, secret: true },
    Setting { key: "NANGO_SECRET_KEY", group: "Connections", required: false, unlocks: "HubSpot and Zoho CRM", example: None, secret: true },
    Setting { key: "NANGO_HOST", group: "Connections", required: false, unlocks: "Only for a self-hosted Nango", example: None, secret: false },
    Setting { key: "NANGO_WEBHOOK_SECRET", group: "Connections", required: false, unlocks: "Nango's sync events", example: None, secret: true },
    Setting { key: "NANGO_HUBSPOT_KEY", group: "Connections", required: false, unlocks: "Nango's HubSpot integration id", example: Some("hubspot"), secret: false },
    Setting { key: "NANGO_ZOHO_KEY", group: "Connections", required: false, unlocks: "Nango's Zoho CRM integration id", example: Some("zoho-crm"), secret: false },
    Setting { key: "COMPUTERS", group: "Computers", required: false, unlocks: "Where agents' computers run: daytona (default) or docker", example: Some("daytona"), secret: false },
    Setting { key: "DAYTONA_API_KEY", group: "Computers", required: false, unlocks: "Agents' computers on Daytona (browser, terminal, files)", example: None, secret: true },
    Setting { key: "DAYTONA_API_URL", group: "Computers", required: false, unlocks: "Only for a different Daytona address", example: None, secret: false },
    Setting { key: "DAYTONA_ORG_ID", group: "Computers", required: false, unlocks: "Your Daytona organisation", example: None, secret: false },
    Setting { key: "DAYTONA_SNAPSHOT", group: "Computers", required: false, unlocks: "The computer image on Daytona", example: None, secret: false },
    Setting { key: "COMPUTER_IMAGE", group: "Computers", required: false, unlocks: "The computer image with COMPUTERS=docker", example: None, secret: false },
    Setting { key: "DOCKER_SOCKET", group: "Computers", required: false, unlocks: "The Docker socket with COMPUTERS=docker", example: None, secret: false },
    Setting { key: "GOOGLE_ADS_DEVELOPER_TOKEN", group: "Ads", required: false, unlocks: "Google Ads keyword plans and drafts", example: None, secret: true },
    Setting { key: "GOOGLE_ADS_CLIENT_ID", group: "Ads", required: false, unlocks: "Google Ads sign-in", example: None, secret: false },
    Setting { key: "GOOGLE_ADS_CLIENT_SECRET", group: "Ads", required: false, unlocks: "Google Ads sign-in", example: None, secret: true },
    Setting { key: "GOOGLE_ADS_REDIRECT_URI", group: "Ads", required: false, unlocks: "Google Ads sign-in return address", example: None, secret: false },
    Setting { key: "PROVIDERS_LIVE", group: "Switches", required: false, unlocks: "Which tools may call out for real: data,connections,sending,ai,computers (empty = samples and dry runs)", example: Some(""), secret: false },
    Setting { key: "PAID_CALLS_APPROVED", group: "Switches", required: false, unlocks: "yes = paid calls allowed (with PROVIDERS_LIVE); anything else keeps them off", example: Some(""), secret: false },
    Setting { key: "SIGNIN_LINK_ON_SCREEN", group: "Switches", required: false, unlocks: "1 = show the sign-in link on screen (a one-person install on your own computer with no mail). Never on a server others can reach", example: Some(""), secret: false },
    Setting { key: "ABM_MAIL_OFF", group: "Switches", required: false, unlocks: "1 = never send ABM gifts or letters from this copy (its approved mail stays unsent)", example: Some(""), secret: false },
    Setting { key: "TREG_SHARED", group: "Switches", required: false, unlocks: "yes = companies without their own data key use the server's TREG_TOKEN (your own workspace only)", example: Some(""), secret: false },
    Setting { key: "COMPOSIO_SHARED", group: "Switches", required: false, unlocks: "yes = companies without their own Composio key use the server's COMPOSIO_API_KEY (your own workspace only)", example: Some(""), secret: false },
    Setting { key: "AI_SHARED", group: "Switches", required: false, unlocks: "yes = companies without their own AI use the server's ANTHROPIC_API_KEY (your own workspace only)", example: Some(""), secret: false },
];

/// What's set and what's missing, in plain words (values never shown): `{ lines, missingRequired, summary }`.
pub fn setup_report(env: &dyn Fn(&str) -> Option<String>) -> Value {
    let has = |k: &str| env(k).is_some_and(|v| !v.trim().is_empty());
    let lines: Vec<Value> = SETTINGS
        .iter()
        .map(|s| {
            let state = if has(s.key) {
                "set"
            } else if s.required {
                "missing"
            } else {
                "off"
            };
            json!({ "key": s.key, "group": s.group, "state": state, "say": s.unlocks })
        })
        .collect();
    let missing: Vec<&str> = SETTINGS
        .iter()
        .filter(|s| {
            s.required && !has(s.key) && !(s.key == "POSTGRES_PASSWORD" && has("DATABASE_URL"))
        })
        .map(|s| s.key)
        .collect();
    let live_env = env("PROVIDERS_LIVE").unwrap_or_default();
    let live: Vec<&str> = live_env
        .split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect();
    let paid = env("PAID_CALLS_APPROVED").as_deref() == Some("yes");
    let on = |kind: &str| {
        if live.contains(&kind) && paid {
            "on".to_owned()
        } else {
            "key set, switched off (PROVIDERS_LIVE / PAID_CALLS_APPROVED)".to_owned()
        }
    };
    let mail_live = env("MAIL_MODE").as_deref() == Some("live");
    let mail = if !mail_live {
        "off: sign-in links print to the server log (docker compose logs app)"
    } else if has("RESEND_API_KEY") {
        "on (Resend)"
    } else if has("SMTP_URL") {
        "on (SMTP)"
    } else {
        "missing: MAIL_MODE=live needs RESEND_API_KEY or SMTP_URL"
    };
    let pick = |k: &str, yes: String, no: &str| if has(k) { yes } else { no.to_owned() };
    let computers = if env("COMPUTERS").unwrap_or_else(|| "daytona".into()) == "docker" {
        if has("DOCKER_SOCKET") {
            "Docker".to_owned()
        } else {
            "missing: COMPUTERS=docker needs DOCKER_SOCKET".to_owned()
        }
    } else {
        pick("DAYTONA_API_KEY", on("computers"), "missing (Daytona)")
    };
    let summary = vec![
        format!("Email (sign-in, invites, alerts): {mail}"),
        format!(
            "Google sign-in: {}",
            if has("GOOGLE_CLIENT_ID") && has("GOOGLE_CLIENT_SECRET") {
                "on"
            } else {
                "missing (email links still work)"
            }
        ),
        format!(
            "Company AI (background work): {}",
            pick(
                "ANTHROPIC_API_KEY",
                on("ai"),
                "missing: scheduled writing waits; people's own asks still work in the Mac app"
            )
        ),
        format!(
            "Data (keywords, SERPs, people): {}",
            pick(
                "TREG_TOKEN",
                on("data"),
                "missing: screens show sample answers"
            )
        ),
        format!(
            "Company tools (Search Console, LinkedIn, Mailchimp, GitHub): {}",
            pick(
                "COMPOSIO_API_KEY",
                on("connections"),
                "missing: connecting a tool is a dry run"
            )
        ),
        format!(
            "CRM (HubSpot, Zoho): {}",
            pick("NANGO_SECRET_KEY", "on".into(), "missing")
        ),
        format!("Agents' computers: {computers}"),
        format!(
            "Google Ads: {}",
            pick("GOOGLE_ADS_DEVELOPER_TOKEN", "on".into(), "missing")
        ),
        format!(
            "Health alerts by email: {}",
            if has("ADMIN_EMAILS") && mail_live && (has("RESEND_API_KEY") || has("SMTP_URL")) {
                "on"
            } else {
                "off (Admin still shows them)"
            }
        ),
    ];
    json!({ "lines": lines, "missingRequired": missing, "summary": summary })
}

/// The install's .env.example, made from SETTINGS.
pub fn env_example() -> String {
    let mut out: Vec<String> = vec![
        "# GTM Engineers: copy to .env (next to compose.yaml), fill in what you have, then: docker compose up -d".into(),
        "# Only the REQUIRED ones are needed to start. Each other key turns one thing on; `docker compose logs migrate` lists".into(),
        "# what's set and what's missing. Never commit a filled-in .env.".into(),
        String::new(),
    ];
    let mut group = "";
    for s in SETTINGS {
        if s.group != group {
            out.push(format!(
                "{}# ---- {}",
                if group.is_empty() { "" } else { "\n" },
                s.group
            ));
            group = s.group;
        }
        out.push(format!(
            "# {}{}",
            if s.required { "REQUIRED · " } else { "" },
            s.unlocks
        ));
        out.push(format!(
            "{}={}",
            s.key,
            if s.secret {
                ""
            } else {
                s.example.unwrap_or("")
            }
        ));
    }
    out.join("\n") + "\n"
}

/// `gtm-server setup-check`: the report as the app's scripts/setup-check.ts prints it, and whether everything needed
/// is set.
pub fn setup_check_text(env: &dyn Fn(&str) -> Option<String>) -> (String, bool) {
    let r = setup_report(env);
    let mut t = String::from("\nGTM Engineers setup\n\n");
    for s in r["summary"].as_array().into_iter().flatten() {
        t.push_str(&format!("  {}\n", s.as_str().unwrap_or("")));
    }
    let missing: Vec<&str> = r["missingRequired"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !missing.is_empty() {
        t.push_str(&format!(
            "\nMissing and needed: {} (see .env.example)\n",
            missing.join(", ")
        ));
        return (t, false);
    }
    t.push_str("\nEverything needed is set. Anything marked missing above is optional: add its key to .env and restart.\n");
    (t, true)
}
