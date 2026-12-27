//! Who may talk to the app at all (security hole 4: DNS rebinding and cross-site calls). One layer over every route:
//!
//! * **Host.** The app answers only on its own addresses: this computer's (127.0.0.1, localhost, ::1, any port), any
//!   IP address typed directly, APP_URL's host (the tunnel's public host on the desktop), OWN_HOSTS, and `*.internal`.
//!   A page on another site that points its own name at 127.0.0.1 (DNS rebinding) arrives with that name as Host and
//!   is refused. An IP typed directly can't be rebinding: the browser then treats it as its own site, not the attacker's.
//!   What people outside are meant to reach (`access::outside`: the website tag, landing pages and their forms,
//!   webhooks) answers on any host, as before: customers' own domains serve landing pages that way.
//! * **Origin.** Every request that can change something (anything but GET, HEAD, OPTIONS) from a browser must come
//!   from the app's own pages: the Origin must be the address it was sent to, APP_URL, or our Chrome extension; with no
//!   Origin, `Sec-Fetch-Site` must not say another site. Programs (the CLI, MCP clients, webhooks) send neither header
//!   and pass; they carry their own keys or signatures. The same public paths as above are exempt (other sites post
//!   to them on purpose), as are the token APIs (MCP, OAuth token exchange, v1) when they carry a bearer key.
//! * **Desktop.** In the Mac/Windows app (`GTM_DESKTOP=1` with `DESKTOP_LAUNCH_TOKEN`), the Host must be exactly this
//!   launch's address (127.0.0.1 or localhost on PORT) or APP_URL's own host (the tunnel), and every request that can
//!   change something must also carry this launch's random token (cookie `gtm_launch`, set by the app's own window, or
//!   header `x-gtm-launch`), compared in constant time. The public paths keep working as above. Without the token,
//!   only these routes, which check their own credentials, are let through, and only once those credentials have
//!   been checked here (`Exempt`): `/api/mcp` (an OAuth access token or `gtm_` key), `/api/v1/*` (a `gtm_` key),
//!   `/api/b/mcp` (a desktop token), `/api/b/chat-mcp` (a run's token) and `/api/swipe/save` (our Chrome extension,
//!   with a signed-in session). A made-up bearer header or a forged extension Origin gets nothing. Another program
//!   or browser tab on this computer can't drive the app.
//! * **Cookies.** On a request that came over https (`X-Forwarded-Proto: https` from the proxy or the tunnel), every
//!   cookie set gets `Secure`.

use crate::access::{Outside, outside};
use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::{future::Future, pin::Pin, sync::Arc};

/// The routes that may skip the desktop launch token, because they check their own credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exempt {
    /// `/api/mcp`: an OAuth access token (`gtmo_`) or a `gtm_` key.
    Mcp,
    /// `/api/v1/*`: a `gtm_` key.
    V1,
    /// `/api/b/mcp`: a desktop token (POST /api/desktop/token).
    BMcp,
    /// `/api/b/chat-mcp`: the token one chat run was given.
    ChatMcp,
    /// `/api/swipe/save` from our Chrome extension: the person's signed-in session.
    Extension,
}

/// Checks an exempt route's credentials (true: valid). Only the headers the route reads are passed.
pub type Verify =
    Arc<dyn Fn(Exempt, HeaderMap) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

#[derive(Clone)]
pub struct Guard {
    /// APP_URL's origin, lowercase, no trailing slash ("" when unset).
    app_origin: String,
    /// The host names that serve the app (APP_URL's, OWN_HOSTS), lowercase, no port.
    hosts: Vec<String>,
    /// The desktop app's stricter rules: this launch's port and token.
    desk: Option<Desk>,
    /// Checks the credentials of a route that skips the launch token (none: nothing skips it).
    verify: Option<Verify>,
}

impl std::fmt::Debug for Guard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guard")
            .field("app_origin", &self.app_origin)
            .field("hosts", &self.hosts)
            .field("desk", &self.desk.as_ref().map(|d| d.port))
            .field("verify", &self.verify.is_some())
            .finish()
    }
}

#[derive(Clone)]
struct Desk {
    port: u16,
    token: String,
}

/// The cookie and header that carry the desktop launch token.
pub const LAUNCH_COOKIE: &str = "gtm_launch";
pub const LAUNCH_HEADER: &str = "x-gtm-launch";

/// Equal, in time that doesn't depend on where they differ.
pub fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Guard {
    pub fn new(app_url: &str, own_hosts: &str) -> Guard {
        let app = app_url.trim().trim_end_matches('/').to_lowercase();
        let parsed = url::Url::parse(&app).ok();
        let app_origin = parsed
            .as_ref()
            .map(|u| u.origin().ascii_serialization())
            .filter(|o| o != "null")
            .unwrap_or_default();
        let mut hosts: Vec<String> = parsed
            .and_then(|u| u.host_str().map(str::to_owned))
            .into_iter()
            .collect();
        for h in own_hosts.split(',') {
            let (name, _) = split_host(h.trim());
            if !name.is_empty() {
                hosts.push(name);
            }
        }
        Guard {
            app_origin,
            hosts,
            desk: None,
            verify: None,
        }
    }

    /// How the exempt routes' credentials are checked (see `Exempt`).
    pub fn verifier(mut self, v: Verify) -> Guard {
        self.verify = Some(v);
        self
    }

    /// The desktop app's rules on top: Host exactly 127.0.0.1/localhost on `port` (or APP_URL's own host), writes
    /// only with `token`. A token shorter than 32 characters leaves them off (never a guessable one).
    pub fn desktop(mut self, port: u16, token: &str) -> Guard {
        if token.len() >= 32 && port > 0 {
            self.desk = Some(Desk {
                port,
                token: token.to_owned(),
            });
        }
        self
    }

    /// APP_URL (or NEXT_PUBLIC_APP_URL) and OWN_HOSTS from the environment.
    pub fn from_env() -> Guard {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let g = Guard::new(
            &get("APP_URL")
                .or_else(|| get("NEXT_PUBLIC_APP_URL"))
                .unwrap_or_default(),
            &get("OWN_HOSTS").unwrap_or_default(),
        );
        match (
            get("GTM_DESKTOP").as_deref(),
            get("DESKTOP_LAUNCH_TOKEN"),
            get("PORT").and_then(|p| p.trim().parse::<u16>().ok()),
        ) {
            (Some("1"), Some(t), Some(port)) => g.desktop(port, &t),
            _ => g,
        }
    }

    /// `router` with this guard in front of every route (fallback included).
    pub fn layer(self, router: Router) -> Router {
        router.layer(axum::middleware::from_fn_with_state(Arc::new(self), check))
    }

    /// Is `host` (a Host header: name, optional port) one of the app's own addresses?
    pub fn own_host(&self, host: &str) -> bool {
        let (name, port) = split_host(host);
        if name.is_empty() {
            return false;
        }
        if let Some(d) = &self.desk {
            let local = matches!(name.as_str(), "127.0.0.1" | "localhost");
            return if local {
                port == Some(d.port)
            } else {
                self.hosts.contains(&name)
            };
        }
        name == "localhost"
            || name.parse::<std::net::IpAddr>().is_ok()
            || name.ends_with(".internal")
            || self.hosts.contains(&name)
    }

    /// The desktop app: does this write carry this launch's token? Always true outside the desktop app.
    pub fn launch_ok(&self, headers: &HeaderMap) -> bool {
        let Some(d) = &self.desk else { return true };
        let want = d.token.as_bytes();
        if headers
            .get(LAUNCH_HEADER)
            .is_some_and(|v| same_secret(v.as_bytes(), want))
        {
            return true;
        }
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|c| c.trim().split_once('='))
            .any(|(k, v)| k == LAUNCH_COOKIE && same_secret(v.as_bytes(), want))
    }

    /// The desktop app, a write without the launch token: is it one of the exempt routes, with credentials that
    /// check out? Only the headers that route's credentials live in are handed to the check.
    pub async fn exempt_ok(&self, method: &Method, path: &str, headers: &HeaderMap) -> bool {
        let (Some(kind), Some(verify)) = (exempt(method, path, headers), &self.verify) else {
            return false;
        };
        let mut only = HeaderMap::new();
        let keep: &[header::HeaderName] = match kind {
            Exempt::Extension => &[header::COOKIE, header::ORIGIN],
            _ => &[header::AUTHORIZATION],
        };
        for k in keep {
            for v in headers.get_all(k) {
                only.append(k.clone(), v.clone());
            }
        }
        verify(kind, only).await
    }

    /// A state-changing request from a browser: does it come from the app's own pages? `host` is the address the
    /// request was sent to.
    pub fn same_origin(&self, headers: &HeaderMap, host: Option<&str>) -> bool {
        let hv = |k: header::HeaderName| headers.get(k).and_then(|v| v.to_str().ok());
        match hv(header::ORIGIN).map(str::trim).filter(|o| !o.is_empty()) {
            Some(o) => {
                let o = o.trim_end_matches('/').to_lowercase();
                if o == "null" {
                    return false;
                }
                if !self.app_origin.is_empty() && o == self.app_origin {
                    return true;
                }
                if let Some(rest) = o
                    .strip_prefix("http://")
                    .or_else(|| o.strip_prefix("https://"))
                    && let Some(h) = host
                {
                    return norm_authority(rest) == norm_authority(&h.to_lowercase());
                }
                crate::api::origin::extension_origin(&o)
            }
            // No Origin: a program, or an old browser. A browser that says "another site" is refused.
            None => !matches!(
                headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()),
                Some(s) if !matches!(s.trim(), "same-origin" | "none")
            ),
        }
    }
}

/// "Host:port" → (lowercase host name without brackets, port).
fn split_host(h: &str) -> (String, Option<u16>) {
    let h = h.trim().to_lowercase();
    if let Some(rest) = h.strip_prefix('[') {
        let Some((name, after)) = rest.split_once(']') else {
            return (String::new(), None);
        };
        return (
            name.to_owned(),
            after.strip_prefix(':').and_then(|p| p.parse().ok()),
        );
    }
    match h.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') => (name.to_owned(), port.parse().ok()),
        // A bare IPv6 address (no brackets) or no port.
        _ => (h.clone(), None),
    }
}

/// An authority without its default port, so "app.example.com" and "app.example.com:443" compare equal.
fn norm_authority(a: &str) -> String {
    let a = a.trim_end_matches('/');
    a.strip_suffix(":443")
        .or_else(|| a.strip_suffix(":80"))
        .unwrap_or(a)
        .to_owned()
}

/// Token APIs: a bearer key is the whole sign-in, nothing ambient a cross-site page could ride on.
fn token_api(path: &str, headers: &HeaderMap) -> bool {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.len() > 7 && v[..7].eq_ignore_ascii_case("bearer "));
    let oauth = matches!(path, "/api/oauth/token" | "/api/oauth/register");
    oauth || bearer && (matches!(path, "/api/mcp" | "/api/b/mcp") || path.starts_with("/api/v1/"))
}

fn has_bearer(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.len() > 7 && v[..7].eq_ignore_ascii_case("bearer "))
}

/// Which exempt route a request is, by its exact path and the credential it must carry; None for every other route.
pub fn exempt(method: &Method, path: &str, headers: &HeaderMap) -> Option<Exempt> {
    let bearer = has_bearer(headers);
    match path {
        "/api/mcp" if bearer => Some(Exempt::Mcp),
        "/api/b/mcp" if bearer => Some(Exempt::BMcp),
        "/api/b/chat-mcp" if bearer => Some(Exempt::ChatMcp),
        "/api/swipe/save"
            if *method == Method::POST
                && headers
                    .get(header::ORIGIN)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|o| {
                        crate::api::origin::extension_origin(&o.trim().to_lowercase())
                    }) =>
        {
            Some(Exempt::Extension)
        }
        p if bearer && p.starts_with("/api/v1/") && !p.contains("/../") => Some(Exempt::V1),
        _ => None,
    }
}

fn changes_state(m: &Method) -> bool {
    !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS)
}

async fn check(State(g): State<Arc<Guard>>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let public = outside(&path) == Outside::Pass;
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .or_else(|| req.uri().authority().map(|a| a.as_str().to_owned()));
    if let Some(h) = host.as_deref()
        && !public
        && !g.own_host(h)
    {
        return (
            StatusCode::MISDIRECTED_REQUEST,
            axum::Json(serde_json::json!({
                "error": "This isn't one of the app's addresses: open it at APP_URL, or add this host name to OWN_HOSTS"
            })),
        )
            .into_response();
    }
    if changes_state(req.method())
        && !public
        && !token_api(&path, req.headers())
        && !g.same_origin(req.headers(), host.as_deref())
    {
        return crate::api::origin::refuse();
    }
    if changes_state(req.method())
        && !public
        && !g.launch_ok(req.headers())
        && !g.exempt_ok(req.method(), &path, req.headers()).await
    {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({
                "error": "Only the GTM Engineers window can make changes here. Open the app and try again."
            })),
        )
            .into_response();
    }
    let https = req
        .headers()
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|p| p.split(',').next().unwrap_or("").trim() == "https")
        || req.uri().scheme_str() == Some("https");
    let mut res = next.run(req).await;
    if https {
        secure_cookies(res.headers_mut());
    }
    res
}

/// Adds `Secure` to every `Set-Cookie` that lacks it.
fn secure_cookies(h: &mut HeaderMap) {
    let all: Vec<HeaderValue> = h.get_all(header::SET_COOKIE).iter().cloned().collect();
    if all.is_empty() {
        return;
    }
    h.remove(header::SET_COOKIE);
    for v in all {
        let s = v.to_str().unwrap_or("");
        let has = s
            .split(';')
            .skip(1)
            .any(|a| a.trim().eq_ignore_ascii_case("secure"));
        let v = if has || s.is_empty() {
            v
        } else {
            HeaderValue::from_str(&format!("{s}; Secure")).unwrap_or(v)
        };
        h.append(header::SET_COOKIE, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, routing::any};
    use tower::ServiceExt;

    fn app() -> Router {
        let r = Router::new()
            .route(
                "/api/things",
                any(|| async {
                    (
                        [(header::SET_COOKIE, "sid=1; Path=/; HttpOnly; SameSite=Lax")],
                        "ok",
                    )
                }),
            )
            .route("/api/abm/hooks/mail/lob/tok", any(|| async { "hook" }))
            .route("/api/abm/collect", any(|| async { "tag" }))
            .route("/api/mcp", any(|| async { "mcp" }))
            .route("/api/health", any(|| async { "up" }));
        Guard::new("https://app.example.com", "gtm.lan,box:3300").layer(r)
    }

    async fn status(m: &str, path: &str, h: &[(&str, &str)]) -> (StatusCode, Option<String>) {
        let mut b = Request::builder().method(m).uri(path);
        for (k, v) in h {
            b = b.header(*k, *v);
        }
        let res = app()
            .oneshot(b.body(Body::empty()).expect("req"))
            .await
            .expect("res");
        let c = res
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        (res.status(), c)
    }

    #[tokio::test]
    async fn foreign_host_refused() {
        // DNS rebinding: another site's name pointed at this computer.
        for h in ["evil.example:3471", "attacker.test", "127.0.0.1.evil.io:80"] {
            let (s, _) = status("GET", "/api/things", &[("host", h)]).await;
            assert_eq!(s, StatusCode::MISDIRECTED_REQUEST, "{h}");
        }
        let (s, _) = status("GET", "/", &[("host", "evil.example")]).await;
        assert_eq!(s, StatusCode::MISDIRECTED_REQUEST);
        // The app's own addresses.
        for h in [
            "127.0.0.1:3471",
            "localhost:3300",
            "[::1]:3471",
            "app.example.com",
            "APP.example.com:443",
            "gtm.lan:8080",
            "box",
            "10.0.0.7:3300",
            "fly-app.internal:3300",
        ] {
            let (s, _) = status("GET", "/api/things", &[("host", h)]).await;
            assert_eq!(s, StatusCode::OK, "{h}");
        }
        // What outsiders are meant to reach answers on any host (customer domains, health checks).
        for p in [
            "/api/abm/collect",
            "/api/health",
            "/api/abm/hooks/mail/lob/tok",
        ] {
            let (s, _) = status("GET", p, &[("host", "go.customer.com")]).await;
            assert_eq!(s, StatusCode::OK, "{p}");
        }
    }

    #[tokio::test]
    async fn cross_site_writes_refused() {
        let local = ("host", "127.0.0.1:3471");
        for m in ["POST", "PUT", "PATCH", "DELETE"] {
            let (s, _) = status(
                m,
                "/api/things",
                &[local, ("origin", "https://evil.example")],
            )
            .await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{m}");
        }
        for o in [
            "null",
            "http://127.0.0.1:9999",
            "http://localhost:3471",
            "file://",
        ] {
            let (s, _) = status("POST", "/api/things", &[local, ("origin", o)]).await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{o}");
        }
        // No Origin, but the browser says it's from another site.
        for site in ["cross-site", "same-site"] {
            let (s, _) = status("POST", "/api/things", &[local, ("sec-fetch-site", site)]).await;
            assert_eq!(s, StatusCode::FORBIDDEN, "{site}");
        }
        // Rebinding can't sneak past by faking a forwarded host.
        let (s, _) = status(
            "POST",
            "/api/things",
            &[
                ("host", "evil.example"),
                ("x-forwarded-host", "127.0.0.1:3471"),
                ("origin", "http://evil.example"),
            ],
        )
        .await;
        assert_eq!(s, StatusCode::MISDIRECTED_REQUEST);
        // Reads stay open to the app's own address (a link, an <img>).
        let (s, _) = status(
            "GET",
            "/api/things",
            &[local, ("origin", "https://evil.example")],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        // A bearer token API from a browser on another site: the key is the sign-in. Without one: refused.
        let (s, _) = status(
            "POST",
            "/api/mcp",
            &[
                local,
                ("origin", "https://claude.ai"),
                ("authorization", "Bearer gtm_x"),
            ],
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (s, _) = status(
            "POST",
            "/api/mcp",
            &[local, ("origin", "https://claude.ai")],
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn same_origin_programs_and_webhooks_work() {
        let local = ("host", "127.0.0.1:3471");
        for h in [
            vec![
                local,
                ("origin", "http://127.0.0.1:3471"),
                ("sec-fetch-site", "same-origin"),
            ],
            vec![
                ("host", "app.example.com"),
                ("origin", "https://app.example.com"),
            ],
            vec![
                ("host", "app.example.com:443"),
                ("origin", "https://app.example.com"),
            ],
            // The desktop's window on 127.0.0.1 while APP_URL is the tunnel's public address.
            vec![local, ("origin", "https://app.example.com")],
            // The CLI, MCP clients: no Origin, no Sec-Fetch-Site.
            vec![local],
            vec![local, ("sec-fetch-site", "none")],
            // Our Chrome extension (store build).
            vec![
                local,
                (
                    "origin",
                    "chrome-extension://fcnjpaahobgchmalfaebhiknabjeecng",
                ),
            ],
        ] {
            let (s, _) = status("POST", "/api/things", &h).await;
            assert_eq!(s, StatusCode::OK, "{h:?}");
        }
        // Webhooks and the website tag: other sites and servers post to them on purpose.
        for p in ["/api/abm/hooks/mail/lob/tok", "/api/abm/collect"] {
            let (s, _) = status(
                "POST",
                p,
                &[
                    ("host", "hooks.example.net"),
                    ("origin", "https://customer.com"),
                ],
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{p}");
        }
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789a";

    async fn desk(m: &str, path: &str, h: &[(&str, &str)]) -> StatusCode {
        let r = Router::new()
            .route("/api/things", any(|| async { "ok" }))
            .route("/api/abm/collect", any(|| async { "tag" }))
            .route("/api/mcp", any(|| async { "mcp" }))
            .route("/api/b/mcp", any(|| async { "bmcp" }))
            .route("/api/b/chat-mcp", any(|| async { "chat" }))
            .route("/api/v1/tables/{id}/run", any(|| async { "v1" }))
            .route("/api/swipe/save", any(|| async { "swipe" }))
            .route("/api/desktop/token", any(|| async { "signin" }));
        // Stands in for the routes' own checks: one valid credential per kind.
        let verify: Verify = Arc::new(|kind, h: HeaderMap| {
            Box::pin(async move {
                let auth = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
                let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
                match kind {
                    Exempt::Mcp | Exempt::V1 => auth == Some("Bearer gtm_good"),
                    Exempt::BMcp => auth == Some("Bearer desk_good"),
                    Exempt::ChatMcp => auth == Some("Bearer run_good"),
                    Exempt::Extension => cookie == Some("sid=good"),
                }
            })
        });
        let app = Guard::new("https://pub.example.com", "")
            .desktop(3471, TOKEN)
            .verifier(verify)
            .layer(r);
        let mut b = Request::builder().method(m).uri(path);
        for (k, v) in h {
            b = b.header(*k, *v);
        }
        app.oneshot(b.body(Body::empty()).expect("req"))
            .await
            .expect("res")
            .status()
    }

    #[tokio::test]
    async fn desktop_exact_host_and_launch_token() {
        // Only this launch's port on this computer, or the tunnel's host.
        for h in ["127.0.0.1:3471", "localhost:3471", "pub.example.com"] {
            assert_eq!(
                desk("GET", "/api/things", &[("host", h)]).await,
                StatusCode::OK,
                "{h}"
            );
        }
        for h in [
            "127.0.0.1:3472",
            "127.0.0.1",
            "localhost",
            "10.0.0.7:3471",
            "[::1]:3471",
            "evil.example:3471",
        ] {
            assert_eq!(
                desk("GET", "/api/things", &[("host", h)]).await,
                StatusCode::MISDIRECTED_REQUEST,
                "{h}"
            );
        }
        let local = ("host", "127.0.0.1:3471");
        let same = ("origin", "http://127.0.0.1:3471");
        // A write needs the token, even from the app's own origin (another program can forge Origin).
        assert_eq!(
            desk("POST", "/api/things", &[local, same]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk("POST", "/api/things", &[local]).await,
            StatusCode::FORBIDDEN
        );
        let cookie = format!("sid=1; {LAUNCH_COOKIE}={TOKEN}");
        assert_eq!(
            desk("POST", "/api/things", &[local, same, ("cookie", &cookie)]).await,
            StatusCode::OK
        );
        assert_eq!(
            desk("POST", "/api/things", &[local, (LAUNCH_HEADER, TOKEN)]).await,
            StatusCode::OK
        );
        let wrong = format!("{LAUNCH_COOKIE}={}x", &TOKEN[..TOKEN.len() - 1]);
        assert_eq!(
            desk("POST", "/api/things", &[local, ("cookie", &wrong)]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk("POST", "/api/things", &[local, (LAUNCH_HEADER, "short")]).await,
            StatusCode::FORBIDDEN
        );
        // Public paths, as before.
        assert_eq!(
            desk(
                "POST",
                "/api/abm/collect",
                &[
                    ("host", "go.customer.com"),
                    ("origin", "https://customer.com")
                ]
            )
            .await,
            StatusCode::OK
        );
        // Reads need no token.
        assert_eq!(desk("GET", "/api/things", &[local]).await, StatusCode::OK);
        // A weak token never switches the rules on.
        assert!(Guard::new("", "").desktop(3471, "short").desk.is_none());
        assert!(
            same_secret(b"abc", b"abc")
                && !same_secret(b"abc", b"abd")
                && !same_secret(b"abc", b"ab")
        );
    }

    #[tokio::test]
    async fn desktop_only_named_routes_skip_the_token_with_real_credentials() {
        let local = ("host", "127.0.0.1:3471");
        let ext = (
            "origin",
            "chrome-extension://fcnjpaahobgchmalfaebhiknabjeecng",
        );
        // Any bearer header on any other route: refused (the old gate let every one through).
        for p in ["/api/things", "/api/desktop/token"] {
            for b in ["Bearer gtm_good", "Bearer desk_good", "Bearer anything"] {
                assert_eq!(
                    desk("POST", p, &[local, ("authorization", b)]).await,
                    StatusCode::FORBIDDEN,
                    "{p} {b}"
                );
            }
        }
        // A forged extension Origin, on any route but the extension's own, or without a signed-in session: refused.
        assert_eq!(
            desk("POST", "/api/things", &[local, ext, ("cookie", "sid=good")]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk("POST", "/api/desktop/token", &[local, ext]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk("POST", "/api/swipe/save", &[local, ext]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk(
                "POST",
                "/api/swipe/save",
                &[local, ext, ("cookie", "sid=bad")]
            )
            .await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            desk(
                "POST",
                "/api/swipe/save",
                &[local, ext, ("cookie", "sid=good")]
            )
            .await,
            StatusCode::OK
        );
        // The token routes: a made-up key is refused, the right kind of valid key passes, and a key that is valid
        // for one route doesn't open another.
        for (p, good) in [
            ("/api/mcp", "Bearer gtm_good"),
            ("/api/v1/tables/1/run", "Bearer gtm_good"),
            ("/api/b/mcp", "Bearer desk_good"),
            ("/api/b/chat-mcp", "Bearer run_good"),
        ] {
            assert_eq!(
                desk("POST", p, &[local, ("authorization", "Bearer made_up")]).await,
                StatusCode::FORBIDDEN,
                "{p}"
            );
            assert_eq!(
                desk("POST", p, &[local]).await,
                StatusCode::FORBIDDEN,
                "{p}"
            );
            assert_eq!(
                desk("POST", p, &[local, ("authorization", good)]).await,
                StatusCode::OK,
                "{p}"
            );
        }
        assert_eq!(
            desk(
                "POST",
                "/api/b/chat-mcp",
                &[local, ("authorization", "Bearer gtm_good")]
            )
            .await,
            StatusCode::FORBIDDEN
        );
        // With no way to check (no database), nothing skips the token.
        let bare = Guard::new("", "").desktop(3471, TOKEN);
        let mut h = HeaderMap::new();
        h.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer gtm_good"),
        );
        assert!(!bare.exempt_ok(&Method::POST, "/api/mcp", &h).await);
    }

    #[test]
    fn server_image_never_starts_open() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(a, _)| *a == k)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let why = crate::open_bind_refusal("0.0.0.0", &env(&[])).expect("refused");
        assert!(
            why.contains("AUTH_MODE=local") && why.contains("HOST=127.0.0.1"),
            "{why}"
        );
        assert!(crate::open_bind_refusal("::", &env(&[("AUTH_MODE", "")])).is_some());
        assert!(
            crate::open_bind_refusal(
                "[::]",
                &env(&[("NEXT_PUBLIC_SUPABASE_URL", "https://x.supabase.co")])
            )
            .is_some(),
            "half of Supabase"
        );
        assert!(crate::open_bind_refusal("0.0.0.0", &env(&[("AUTH_MODE", "local")])).is_none());
        assert!(
            crate::open_bind_refusal(
                "0.0.0.0",
                &env(&[
                    ("NEXT_PUBLIC_SUPABASE_URL", "https://x.supabase.co"),
                    ("NEXT_PUBLIC_SUPABASE_ANON_KEY", "k")
                ])
            )
            .is_none()
        );
        assert!(
            crate::open_bind_refusal("127.0.0.1", &env(&[])).is_none(),
            "this computer only"
        );
    }

    #[tokio::test]
    async fn cookies_secure_over_https() {
        let (_, c) = status(
            "GET",
            "/api/things",
            &[("host", "app.example.com"), ("x-forwarded-proto", "https")],
        )
        .await;
        assert_eq!(
            c.as_deref(),
            Some("sid=1; Path=/; HttpOnly; SameSite=Lax; Secure")
        );
        let (_, c) = status("GET", "/api/things", &[("host", "127.0.0.1:3471")]).await;
        assert_eq!(
            c.as_deref(),
            Some("sid=1; Path=/; HttpOnly; SameSite=Lax"),
            "plain http on this computer"
        );
    }
}
