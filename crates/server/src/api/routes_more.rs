//! Small routes the chat-first app added since the open-source copy: the public address (`/api/public-url`), ABM's
//! demo records (`/api/abm/demo`, demo mode only), asking to unlock a module (`/api/modules/request`), and the hosted
//! product's access gate (`/api/access/code`, `/api/access/request`, `/api/access/session`).

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::toolkit::js;
use gtm_auth::member::Access;
use gtm_auth::own::Role;
use serde_json::{Value, json};

fn body_of(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}
fn live() -> bool {
    std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .is_ok_and(|v| v == "live")
}
fn hv<'a>(h: &'a HeaderMap, k: &str) -> Option<&'a str> {
    h.get(k).and_then(|v| v.to_str().ok())
}

/// The client's address for rate limits (the app's lib/client-ip.ts): TRUST_PROXY names the header to believe.
pub fn client_ip(h: &HeaderMap) -> String {
    let trust = std::env::var("TRUST_PROXY")
        .ok()
        .or_else(|| std::env::var("FLY_APP_NAME").ok().map(|_| "fly".into()))
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if trust == "fly" {
        return hv(h, "fly-client-ip")
            .unwrap_or("unknown")
            .trim()
            .to_owned();
    }
    if trust == "cloudflare" {
        return hv(h, "cf-connecting-ip")
            .unwrap_or("unknown")
            .trim()
            .to_owned();
    }
    let hops: Vec<&str> = hv(h, "x-forwarded-for")
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect();
    let n = trust.parse::<usize>().map_or(1, |n| n.max(1));
    hops.len()
        .checked_sub(n)
        .and_then(|i| hops.get(i))
        .or(hops.first())
        .map(|s| (*s).to_owned())
        .or_else(|| hv(h, "x-real-ip").map(|s| s.trim().to_owned()))
        .unwrap_or_else(|| "unknown".into())
}

/// GET /api/public-url: the address the outside world uses (PUBLIC_URL on the desktop app), or null when this copy has
/// none. Signed-in people only.
pub async fn public_url(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = super::data::company_session(&api, &headers, Role::Viewer).await {
        return r;
    }
    let url = if gtm_areas::b::urls::public_url_set() {
        json!(gtm_areas::b::urls::public_url())
    } else {
        Value::Null
    };
    Json(json!({ "url": url })).into_response()
}

/// GET /api/abm/demo: ABM's demo reads Outbound's own records. Demo mode only (live: 404). This build has no demo
/// records, so the demo answers "offline" as the app does without Outbound's database.
pub async fn abm_demo_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = super::outbound::guard(&api, &headers, Access::View).await {
        return r;
    }
    if live() {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    Json(json!({ "offline": true })).into_response()
}
/// POST /api/abm/demo { action: person | patch }: demo mode only (live: 404).
pub async fn abm_demo_post(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = super::outbound::guard(&api, &headers, Access::Edit).await {
        return r;
    }
    if live() {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    error(StatusCode::BAD_REQUEST, "That didn't work")
}

/// The modules a company can ask to unlock (the app's AGENT_KEYS).
const AGENT_KEYS: [&str; 8] = [
    "search",
    "social",
    "newsletter",
    "outbound",
    "creatives",
    "webinars",
    "pr",
    "abm",
];

/// POST /api/modules/request { module }: a customer asks to unlock a locked module; it lands in Admin › Requests.
pub async fn modules_request(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let module = if b["module"].is_null() {
        String::new()
    } else {
        js::string(&b["module"])
    };
    let r = async {
        if !AGENT_KEYS.contains(&module.as_str()) {
            return Ok::<_, sqlx::Error>("unknown");
        }
        let w: Option<(String, Vec<String>)> =
            sqlx::query_as("select name, agents from workspaces where id = $1::uuid")
                .bind(&m.company_id)
                .fetch_optional(&api.db)
                .await?;
        let Some((name, agents)) = w else {
            return Ok("unknown");
        };
        if agents.contains(&module) {
            return Ok("unlocked");
        }
        let open: Option<String> = sqlx::query_scalar("select id::text from access_requests where kind = 'module' and workspace_id = $1::uuid and module = $2 and status = 'pending'")
            .bind(&m.company_id)
            .bind(&module)
            .fetch_optional(&api.db)
            .await?;
        if open.is_none() {
            sqlx::query("insert into access_requests (kind, module, company, email, workspace_id) values ('module', $1, $2, $3, $4::uuid)")
                .bind(&module)
                .bind(&name)
                .bind(m.user.email.to_lowercase())
                .bind(&m.company_id)
                .execute(&api.db)
                .await?;
        }
        Ok("asked")
    }
    .await;
    match r {
        Ok("unknown") => error(StatusCode::BAD_REQUEST, "Unknown module"),
        Ok(s) => Json(json!({ "ok": true, "status": s })).into_response(),
        Err(e) => {
            eprintln!("[modules/request] {e}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                super::public::PLAIN_ERROR,
            )
        }
    }
}

/// The site access cookie's value: an HMAC of the password (never the password), so changing SITE_PASSWORD signs
/// everyone out of the gate.
fn access_token(pass: &str) -> String {
    use hmac::{Hmac, Mac};
    let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(pass.as_bytes()) else {
        return String::new();
    };
    mac.update(b"gtm-engineers-site-access");
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// POST /api/access/code { code, next }: check the site access code (SITE_PASSWORD) and set the gate cookie for 30
/// days. No code set: open. Rate-limited per address.
pub async fn access_code(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let b = body_of(&body);
    let next = gtm_auth::own::safe_next(b["next"].as_str(), "/home");
    let pass = std::env::var("SITE_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    let Some(pass) = pass else {
        return Json(json!({ "ok": true, "next": next })).into_response();
    };
    let ip = client_ip(&headers);
    if gtm_areas::site::store::over_limit(&api.db, &format!("access-code:{ip}"), 15 * 60_000, 10)
        .await
    {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many tries. Wait 15 minutes and try again.",
        );
    }
    let code = b["code"].as_str().map(js::trim).unwrap_or("");
    if code.is_empty() || code != pass {
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        return error(StatusCode::FORBIDDEN, "That code isn't right.");
    }
    let secure = api.app_url.starts_with("https:") || std::env::var("FLY_APP_NAME").is_ok();
    let cookie = format!(
        "gtm_access={}; Path=/; Max-Age={}; HttpOnly; SameSite=Lax{}",
        access_token(&pass),
        30 * 24 * 3600,
        if secure { "; Secure" } else { "" }
    );
    let mut r = Json(json!({ "ok": true, "next": next })).into_response();
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        r.headers_mut().append(header::SET_COOKIE, v);
    }
    r
}

/// CORS for the marketing site (MARKETING_ORIGIN) posting "Request access" from the browser.
fn cors(h: &HeaderMap) -> Vec<(&'static str, String)> {
    let Some(o) = hv(h, "origin") else {
        return vec![];
    };
    let allow = std::env::var("MARKETING_ORIGIN").unwrap_or_default();
    if !allow
        .split(',')
        .map(str::trim)
        .any(|x| !x.is_empty() && x == o)
    {
        return vec![];
    }
    vec![
        ("access-control-allow-origin", o.to_owned()),
        ("access-control-allow-methods", "POST, OPTIONS".into()),
        ("access-control-allow-headers", "content-type".into()),
        ("vary", "Origin".into()),
    ]
}
fn with(mut r: Response, h: &[(&'static str, String)]) -> Response {
    for (k, v) in h {
        if let Ok(v) = HeaderValue::from_str(v) {
            r.headers_mut().insert(*k, v);
        }
    }
    r
}
/// OPTIONS /api/access/request
pub async fn access_request_options(headers: HeaderMap) -> Response {
    with(StatusCode::NO_CONTENT.into_response(), &cors(&headers))
}
fn valid_email(e: &str) -> bool {
    let Some((user, host)) = e.split_once('@') else {
        return false;
    };
    let ok_part =
        |s: &str| !s.is_empty() && !s.contains(['@']) && !s.chars().any(char::is_whitespace);
    let Some((name, tld)) = host.rsplit_once('.') else {
        return false;
    };
    ok_part(user)
        && user.chars().count() <= 64
        && ok_part(name)
        && tld.chars().count() >= 2
        && ok_part(tld)
        && e.chars().count() <= 254
}
fn website_ok(w: &str) -> bool {
    let w = w
        .strip_prefix("https://")
        .or_else(|| w.strip_prefix("http://"))
        .or_else(|| {
            let l = w.to_lowercase();
            (l.starts_with("http://") || l.starts_with("https://"))
                .then(|| &w[w.find("//").map_or(0, |i| i + 2)..])
        })
        .unwrap_or(w);
    let host = w.split('/').next().unwrap_or("");
    let labels: Vec<&str> = host.split('.').collect();
    labels.len() >= 2
        && labels
            .iter()
            .all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}
/// POST /api/access/request: "Request access" from the request page and the marketing site. Validated, capped,
/// rate-limited per address and email, with a honeypot field. Only creates a request to approve in Admin.
pub async fn access_request(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let h = cors(&headers);
    let say = |s: StatusCode, m: &str| with(error(s, m), &h);
    let b: Value = match serde_json::from_slice::<Value>(&body) {
        Ok(v) if v.is_object() || v.is_array() => v,
        _ => return say(StatusCode::BAD_REQUEST, "Send the form as JSON"),
    };
    if js::truthy(&b["website_url"]) {
        return with(Json(json!({ "ok": true })).into_response(), &h);
    }
    let text = |k: &str| {
        if b[k].is_null() {
            String::new()
        } else {
            js::trim(&js::string(&b[k])).to_owned()
        }
    };
    let (company, website, need) = (text("company"), text("website"), text("need"));
    let email = text("email").to_lowercase();
    let n = company.encode_utf16().count();
    if !(2..=120).contains(&n) {
        return say(StatusCode::BAD_REQUEST, "Add your company name");
    }
    if !valid_email(&email) {
        return say(StatusCode::BAD_REQUEST, "Use your work email");
    }
    if !website.is_empty() && !website_ok(&website) {
        return say(StatusCode::BAD_REQUEST, "That website doesn't look right");
    }
    if need.encode_utf16().count() > 2000 {
        return say(StatusCode::BAD_REQUEST, "Keep it under 2,000 characters");
    }
    let ip = client_ip(&headers);
    let store = gtm_areas::site::store::over_limit;
    if store(&api.db, &format!("access-ip:{ip}"), 3_600_000, 5).await
        || store(&api.db, &format!("access-email:{email}"), 86_400_000, 3).await
    {
        return say(
            StatusCode::TOO_MANY_REQUESTS,
            "We've got your request. We'll be in touch.",
        );
    }
    let site = website.to_lowercase();
    let site = site
        .strip_prefix("https://")
        .or_else(|| site.strip_prefix("http://"))
        .unwrap_or(&site);
    let site = site.split('/').next().unwrap_or("").to_owned();
    let domain = if site.is_empty() {
        email.split('@').nth(1).unwrap_or("").to_owned()
    } else {
        site.clone()
    };
    let name = if b["name"].is_null() {
        String::new()
    } else {
        js::trim(&js::string(&b["name"])).to_owned()
    };
    let r = sqlx::query("insert into access_requests (company, domain, name, email, note, website, ip) values ($1, $2, $3, $4, $5, $6, $7)")
        .bind(js::slice(&company, 120))
        .bind(js::slice(&domain, 120))
        .bind(js::slice(&name, 120))
        .bind(&email)
        .bind(js::slice(&need, 2000))
        .bind(js::slice(&site, 200))
        .bind(js::slice(&ip, 64))
        .execute(&api.db)
        .await;
    if let Err(e) = r {
        eprintln!("[access/request] {e}");
        return say(
            StatusCode::INTERNAL_SERVER_ERROR,
            super::public::PLAIN_ERROR,
        );
    }
    with(Json(json!({ "ok": true })).into_response(), &h)
}

/// POST /api/access/session: hosted sign-in (Supabase) only; with this server's own sign-in there is no session to
/// set from a link's tokens.
pub async fn access_session(State(api): State<Api>) -> Response {
    if api.gotrue.is_none() {
        return error(StatusCode::BAD_REQUEST, "Sign-in isn't switched on here");
    }
    error(StatusCode::FORBIDDEN, "Open the link from your email")
}
