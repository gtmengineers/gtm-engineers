//! Small routes the chat-first app added: `/health` (for load balancers), `/api/v1/openapi.json` (the REST API
//! described for other tools), `/api/extension/me` (who the Chrome extension is signed in as, and the company's
//! boards) and `/api/b/connections/return` (where a tool's sign-in page sends the person back).

use super::Api;
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::own::Role;
use serde_json::{Value, json};
use std::collections::HashMap;

/// GET /health: the same answer as /api/health. No database, so a database blip doesn't restart the app.
pub async fn health() -> Response {
    Json(json!({ "ok": true })).into_response()
}

/// GET /api/v1/openapi.json: public, like the rest of /api/v1's description; every other v1 route needs a key.
pub async fn openapi() -> Response {
    let app = std::env::var("APP_URL")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|_| "http://localhost:3300".into());
    let base = format!("{}/api/v1", app.strip_suffix('/').unwrap_or(&app));
    let err = json!({ "description": "Error", "content": { "application/json": { "schema": { "type": "object", "properties": { "error": { "type": "string" } } } } } });
    let id = json!({ "name": "id", "in": "path", "required": true, "schema": { "type": "string" }, "description": "A table id, from GET /tables" });
    Json(json!({
        "openapi": "3.1.0",
        "info": { "title": "GTM Engineers API", "version": "1", "description": "Read and add rows in your Outbound tables and run their columns. Make a key in Settings › For developers. For AI assistants, connect the MCP server at /api/mcp instead (guide: /guides/use-with-your-ai)." },
        "servers": [{ "url": base }],
        "components": { "securitySchemes": { "key": { "type": "http", "scheme": "bearer", "description": "An API key starting gtm_" } } },
        "security": [{ "key": [] }],
        "paths": {
            "/tables": { "get": { "summary": "List your tables", "responses": { "200": { "description": "Tables", "content": { "application/json": { "schema": { "type": "object", "properties": { "tables": { "type": "array", "items": { "type": "object", "properties": { "id": { "type": "string" }, "name": { "type": "string" }, "created_at": { "type": "string" }, "rows": { "type": "integer" } } } } } } } } }, "401": err } } },
            "/tables/{id}/rows": {
                "get": { "summary": "Read rows (display values)", "parameters": [id, { "name": "offset", "in": "query", "schema": { "type": "integer", "default": 0 } }, { "name": "limit", "in": "query", "schema": { "type": "integer", "default": 100, "maximum": 500 } }], "responses": { "200": { "description": "Rows and columns" }, "401": err, "404": err } },
                "post": { "summary": "Add rows (a key that can edit)", "parameters": [id], "requestBody": { "required": true, "content": { "application/json": { "schema": { "oneOf": [{ "type": "array", "items": { "type": "object" } }, { "type": "object", "properties": { "rows": { "type": "array", "items": { "type": "object" } } } }] } } } }, "responses": { "200": { "description": "How many were added" }, "400": err, "401": err, "403": err } },
            },
            "/tables/{id}/run": { "post": { "summary": "Run one column (a key that can edit)", "parameters": [id], "requestBody": { "required": true, "content": { "application/json": { "schema": { "type": "object", "required": ["column"], "properties": { "column": { "type": "string", "description": "The column's key" }, "which": { "type": "string", "enum": ["empty", "all"], "default": "empty", "description": "Only rows without a value, or every row" } } } } } }, "responses": { "200": { "description": "The run" }, "400": err, "401": err, "403": err } } },
        },
    }))
    .into_response()
}

/// The demo's boards, shown when the company has none and the app isn't live.
const DEMO_BOARDS: [(&str, &str); 5] = [
    ("f-hooks", "Post hooks"),
    ("f-ads", "Ads we like"),
    ("f-pages", "Landing pages"),
    ("f-emails", "Emails and newsletters"),
    ("f-cold", "Cold emails"),
];

/// GET /api/extension/me: who is signed in and the company's boards; 401 means the extension shows "Sign in".
pub async fn extension_me(State(api): State<Api>, headers: HeaderMap) -> Response {
    if !super::origin::allowed_origin(&axum::http::Method::GET, &headers) {
        return super::error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'swipe'")
            .bind(&m.company_id)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    let mut boards: Vec<Value> = doc
        .as_ref()
        .and_then(|d| d["folders"].as_array())
        .map(|f| {
            f.iter()
                .take(100)
                .map(|f| {
                    let name = gtm_areas::toolkit::js::string(&f["name"]);
                    json!({ "id": gtm_areas::toolkit::js::string(&f["id"]), "name": gtm_areas::toolkit::js::slice(&name, 80) })
                })
                .collect()
        })
        .unwrap_or_default();
    let live = std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .is_ok_and(|v| v == "live");
    if boards.is_empty() && !live {
        boards = DEMO_BOARDS
            .iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect();
    }
    // A real name only (what they typed when joining, or their sign-in account's), never the start of the email.
    let local = m.user.email.split('@').next().unwrap_or("").to_owned();
    let mut name = if !m.user.name.is_empty() && m.user.name.to_lowercase() != local {
        m.user.name.clone()
    } else {
        String::new()
    };
    let saved: Option<Option<String>> =
        sqlx::query_scalar("select name from members where workspace_id::text = $1 and email = $2")
            .bind(&m.company_id)
            .bind(&m.user.email)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    if let Some(n) = saved.flatten().filter(|n| !n.is_empty()) {
        name = n;
    }
    let company = if m.company_name.is_empty() {
        "Your workspace".to_owned()
    } else {
        m.company_name.clone()
    };
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "name": name, "email": m.user.email, "company": company, "boards": boards, "pictures": api.ads.files.ready() })),
    )
        .into_response()
}

/// The one-time pass a Connect button's sign-in carries back (`frame.CONNECT_PASS`, kept by its hash): the company,
/// the person and the tool it was started for, good for 30 minutes and used once.
const PASS_KIND: &str = "frame.CONNECT_PASS";
const PASS_MS: i64 = 30 * 60_000;
fn pass_key(pass: &str) -> String {
    use sha2::{Digest, Sha256};
    gtm_auth::compat::hex(&Sha256::digest(pass.as_bytes()))
}
/// A new pass for a sign-in started now.
pub async fn new_connect_pass(
    db: &gtm_db::PgPool,
    company: &str,
    tool: &str,
    who: &str,
) -> Result<String, sqlx::Error> {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("the system random number source failed");
    let pass = gtm_auth::compat::hex(&b);
    let now = chrono::Utc::now().timestamp_millis();
    // Old passes go as new ones are made.
    sqlx::query("delete from wh.records where company_id::text = $1 and kind = $2 and (doc->'value'->>'at')::bigint < $3")
        .bind(company)
        .bind(PASS_KIND)
        .bind(now - PASS_MS)
        .execute(db)
        .await?;
    let rec = gtm_areas::b::records::Rec {
        key: pass_key(&pass),
        doc: json!({ "value": { "tool": tool, "who": who, "at": now } }),
        sort: 0,
    };
    gtm_areas::b::records::put(db, company, "frame", PASS_KIND, &[rec], false).await?;
    Ok(pass)
}
/// Use a pass: who started the sign-in, if the pass is this company's, for this tool, unused and fresh.
async fn take_connect_pass(
    db: &gtm_db::PgPool,
    company: &str,
    tool: &str,
    pass: &str,
) -> Option<String> {
    if pass.len() != 48 || uuid::Uuid::parse_str(company).is_err() {
        return None;
    }
    let key = pass_key(pass);
    let gone: Option<Value> = sqlx::query_scalar(
        "delete from wh.records where company_id::text = $1 and kind = $2 and key = $3 returning doc->'value'",
    )
    .bind(company)
    .bind(PASS_KIND)
    .bind(&key)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let v = gone?;
    let fresh = v["at"]
        .as_i64()
        .is_some_and(|at| chrono::Utc::now().timestamp_millis() - at <= PASS_MS);
    (fresh && v["tool"].as_str() == Some(tool)).then(|| v["who"].as_str().unwrap_or("").to_owned())
}

/// Tools connected through Composio, by the key its accounts are kept under (`connections.tool_key`).
pub fn composio_key(tool: &str) -> Option<&'static str> {
    match tool {
        "gsc" => Some("search-console"),
        "linkedin" => Some("linkedin"),
        "github" => Some("github"),
        "slack" => Some("slack"),
        "mailchimp" => Some("mailchimp"),
        "instagram-business" => Some("instagram-business"),
        "analytics" => Some("analytics"),
        "calendly" => Some("calendly"),
        "cal-com" => Some("cal-com"),
        "hubspot" => Some("hubspot"),
        "salesforce" => Some("salesforce"),
        "webflow" => Some("webflow"),
        "kit" => Some("kit"),
        "gads" => Some("google-ads"),
        "meta-ads" => Some("meta-ads"),
        _ => None,
    }
}

/// GET /api/b/connections/return?tool=<id>&co=&pass=&status=…: back from a tool's sign-in page. The badge says what
/// the tool itself says: a Composio account is looked up and counts as on only when it's active (a page that closed
/// with no status, or a sign-in left half done, isn't "connected"). Signed in to the app, the person lands on
/// Connections; from a browser without our session (the Mac app opens sign-ins in the person's own browser), the
/// sign-in's one-time pass stands in for it and the page says to go back to the app, which picks the change up.
pub async fn connections_return(
    State(api): State<Api>,
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<HashMap<String, String>>,
) -> Response {
    let tool_id = q.get("tool").cloned().unwrap_or_default();
    let co = q.get("co").cloned().unwrap_or_default();
    let pass = match q.get("pass") {
        Some(p) => take_connect_pass(&api.db, &co, &tool_id, p).await,
        None => None,
    };
    let session = super::data::company_session(&api, &headers, Role::Editor).await;
    let (company, who, signed_in) = match (session, pass) {
        (Ok(s), _) => (s.company_id, s.user.email, true),
        (Err(_), Some(who)) => (co, who, false),
        (Err(r), None) => return r,
    };
    let back = format!(
        "{}/agent?open=connections",
        super::public::origin_of(&headers)
    );
    // A tool from the directory (1,500+): kept with the added tools once its account works.
    if let Some(slug) = tool_id.strip_prefix(super::actions::added_tools::APP) {
        let key = gtm_connections::keys::for_company(&api.db, &company)
            .await
            .ok()
            .flatten();
        let out = match key {
            Some(k) => {
                let c = gtm_connections::composio::Client::new(&api.composio_base, &k.value);
                super::actions::added_tools::app_on(&api.db, &company, &c, slug, false).await
            }
            None => Err("no key".into()),
        };
        if let Err(e) = &out {
            eprintln!("[connections return] {tool_id}: {e}");
        }
        return if signed_in {
            (StatusCode::FOUND, [(header::LOCATION, back)]).into_response()
        } else {
            done_page(out.is_ok(), out.as_deref().unwrap_or(""))
        };
    }
    let tool = gtm_areas::b::frame_company::TOOL_CATALOG
        .iter()
        .find(|c| c["id"].as_str() == Some(tool_id.as_str()))
        .cloned();
    let Some(mut tool) = tool else {
        return if signed_in {
            (StatusCode::FOUND, [(header::LOCATION, back)]).into_response()
        } else {
            done_page(false, "")
        };
    };
    // Composio says status=success|failed; Nango sends none.
    let status = q
        .get("status")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let said_failed = ["fail", "error", "denied", "cancel"]
        .iter()
        .any(|w| status.contains(w));
    // What the tool itself says, where we can ask it.
    let mut on = !said_failed;
    if let Some(key) = composio_key(&tool_id)
        && !said_failed
    {
        let svc = super::connections::service(&api);
        if svc.refresh(&company).await.is_ok() {
            let st: Option<String> = sqlx::query_scalar(
                "select status from connections where company_id::text = $1 and tool_key = $2",
            )
            .bind(&company)
            .bind(key)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
            // HubSpot may have gone through the CRM sign-in instead (no Composio account): then the page's word stands.
            on = match st.as_deref() {
                Some(s) => s == "active",
                None => tool_id == "hubspot",
            };
        }
    }
    // Meta: the ad account and Page are picked next, on the same row.
    if on
        && tool_id == "meta-ads"
        && let Err(e) = api.meta.connect_signed_in(&company).await
    {
        eprintln!("[connections return] meta: {e}");
    }
    // A booking calendar just signed in: the playbook that asked for it has its number at once.
    if on && matches!(tool_id.as_str(), "calendly" | "cal-com") {
        let (api, co) = (api.clone(), company.clone());
        tokio::spawn(async move {
            super::actions::posts::calendars(&api, &co, chrono::Duration::zero()).await;
        });
    }
    let when = ny_day();
    tool["state"] = json!(if on { "on" } else { "failing" });
    tool["who"] = json!(who);
    tool["sync"] = json!(if on {
        format!("Signed in {when}")
    } else {
        format!("Sign-in didn't finish · {when}")
    });
    let name = gtm_areas::toolkit::js::string(&tool["tool"]);
    let key = gtm_areas::toolkit::js::string(&tool["id"]);
    let rec = gtm_areas::b::records::Rec {
        key,
        doc: json!({ "value": tool }),
        sort: 0,
    };
    if let Err(e) = gtm_areas::b::records::put(
        &api.db,
        &company,
        "frame",
        "frame.CONNECTIONS",
        &[rec],
        false,
    )
    .await
    {
        eprintln!("[connections return] {e}");
    }
    if signed_in {
        (StatusCode::FOUND, [(header::LOCATION, back)]).into_response()
    } else {
        done_page(on, &name)
    }
}

/// The page a sign-in in the person's own browser ends on.
fn done_page(on: bool, name: &str) -> Response {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let (title, line) = if on {
        (
            format!(
                "{} is connected",
                esc(if name.is_empty() { "It" } else { name })
            ),
            "Go back to GTM Engineers: it carries on by itself. You can close this tab.",
        )
    } else {
        (
            "The sign-in didn't finish".to_owned(),
            "Go back to GTM Engineers and press Connect again.",
        )
    };
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title></head>\
         <body style=\"font:16px/1.5 system-ui,sans-serif;max-width:520px;margin:15vh auto;padding:0 24px;color:#1a1a1a\"><h1 style=\"font-size:22px\">{title}</h1><p>{line}</p></body></html>"
    );
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response()
}

/// Today as "Dec 21" in New York.
fn ny_day() -> String {
    let off = jiff::tz::TimeZone::get("America/New_York")
        .map(|tz| tz.to_offset(jiff::Timestamp::now()).seconds())
        .unwrap_or(-5 * 3600);
    let tz = chrono::FixedOffset::east_opt(off)
        .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).expect("utc"));
    chrono::Utc::now()
        .with_timezone(&tz)
        .format("%b %-d")
        .to_string()
}
