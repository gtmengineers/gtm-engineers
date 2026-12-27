//! The screens (`web/dist`, built by Vite) served from inside the binary. On by default since 20 Dec (the
//! screen check 6.8 and the 24-hour soak passed); `SCREENS=node` hands pages back to Node's Next.js
//! (behind `UPSTREAM`) for side-by-side checks. Order for a page request:
//! API and Node route handlers (`/a/`, `/lp…`, `/auth/callback`, …) go to the gateway; customer domains are
//! rewritten to their hosted pages (gateway); signed-out visitors on a private page go to sign-in, as `proxy.ts`;
//! otherwise the file, or `index.html` for an app URL. Hashed files under `/assets/` are cached for a year.

use crate::access::{Decision, Policy};
use axum::{
    body::Body,
    extract::Request,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::session::Supabase;

#[derive(rust_embed::Embed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct Dist;

/// Paths Node answers with route handlers, not pages (contracts/routes.csv rows outside /api).
const NODE_ROUTES: [&str; 7] = [
    "/a/",
    "/auth/callback",
    "/join/accept",
    "/lp-host",
    "/lp-site/",
    "/lp/",
    "/signout",
];

pub struct Screens {
    app_host: Option<String>,
    own_hosts: String,
    supabase: Option<Supabase>,
    db: Option<gtm_db::PgPool>,
}

/// The public guides (Node `app/guides/[slug]`'s `generateStaticParams`): any other slug is a 404 page.
const GUIDES: [&str; 1] = ["meta-ads-key"];

impl Screens {
    /// On unless `SCREENS=node` (or `off`).
    pub fn from_env() -> Option<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        if matches!(get("SCREENS").as_deref(), Some("node" | "off")) {
            return None;
        }
        let app_url = get("APP_URL")
            .or_else(|| get("NEXT_PUBLIC_APP_URL"))
            .unwrap_or_else(|| "http://localhost:3300".into());
        let app_host = app_url
            .split("://")
            .nth(1)
            .and_then(|r| r.split(['/', ':', '?']).next())
            .map(str::to_lowercase);
        let supabase = match (
            get("NEXT_PUBLIC_SUPABASE_URL"),
            get("NEXT_PUBLIC_SUPABASE_ANON_KEY"),
        ) {
            (Some(u), Some(a)) => Some(Supabase::new(&u, &a)),
            _ => None,
        };
        Some(Screens {
            app_host,
            own_hosts: get("OWN_HOSTS").unwrap_or_default(),
            supabase,
            db: None,
        })
    }
    /// The database, to answer 404 for a public page whose item doesn't exist (as Node's server pages did).
    pub fn with_db(mut self, db: Option<gtm_db::PgPool>) -> Self {
        self.db = db;
        self
    }
    /// A public page for something that doesn't exist: the screen still says so, with a 404 status for search
    /// engines and link checkers. Only the public pages with an id (`/guides/<slug>`, `/share/t/<token>`).
    async fn missing(&self, path: &str) -> bool {
        if let Some(slug) = path.strip_prefix("/guides/") {
            return !GUIDES.contains(&slug.trim_end_matches('/'));
        }
        if let Some(token) = path.strip_prefix("/share/t/") {
            let token = token.trim_end_matches('/');
            let ok = token.starts_with("sh_")
                && token.len() >= 23
                && token[3..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !ok {
                return true;
            }
            let Some(db) = &self.db else { return false };
            return !sqlx::query_scalar::<_, bool>(
                "select exists(select 1 from table_shares where token = $1)",
            )
            .bind(token)
            .fetch_one(db)
            .await
            .unwrap_or(true);
        }
        false
    }

    /// The response for a page request, or None when the gateway should answer it.
    pub fn serve(&self, req: &Request) -> impl Future<Output = Option<Response>> + Send + '_ {
        let h = |n: header::HeaderName| {
            req.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_owned()
        };
        let method = req.method().as_str().to_owned();
        let path = req.uri().path().to_owned();
        let pq = req
            .uri()
            .path_and_query()
            .map_or_else(|| path.clone(), |p| p.as_str().to_owned());
        let (host, cookie) = (h(header::HOST), h(header::COOKIE));
        async move { self.serve_parts(&method, &path, &pq, &host, &cookie).await }
    }

    async fn serve_parts(
        &self,
        method: &str,
        path: &str,
        pq: &str,
        host: &str,
        cookie: &str,
    ) -> Option<Response> {
        if !matches!(method, "GET" | "HEAD") {
            return None;
        }
        if path.starts_with("/api/")
            || path == "/api"
            || NODE_ROUTES.iter().any(|p| path.starts_with(p))
        {
            return None;
        }
        let session = match &self.supabase {
            Some(sb) => sb.user(cookie).await.is_some(),
            None => false,
        };
        let policy = Policy {
            app_host: self.app_host.as_deref(),
            own_hosts: &self.own_hosts,
            live: self.supabase.is_some(),
        };
        match policy.decide(method, host, pq, session) {
            Decision::Rewrite(_) => None,
            Decision::Deny401 => Some(StatusCode::UNAUTHORIZED.into_response()),
            Decision::RedirectSignin(to) => {
                Some((StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, to)]).into_response())
            }
            Decision::Allow => {
                let mut r = file(path);
                if r.status() == StatusCode::OK && self.missing(path).await {
                    *r.status_mut() = StatusCode::NOT_FOUND;
                }
                Some(r)
            }
        }
    }
}

fn file(path: &str) -> Response {
    let name = path.trim_start_matches('/');
    let (name, hit) = match Dist::get(name).filter(|_| !name.is_empty()) {
        Some(f) => (name, f),
        // An app URL (no file): the screens' own router takes it from index.html.
        None => match Dist::get("index.html") {
            Some(f) => ("index.html", f),
            None => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Screens not built: run npm run build in web/",
                )
                    .into_response();
            }
        },
    };
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    let cache = if name.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mut r = (
        [
            (header::CONTENT_TYPE, mime.as_ref().to_owned()),
            (header::CACHE_CONTROL, cache.to_owned()),
        ],
        Body::from(hit.data.into_owned()),
    )
        .into_response();
    let h = r.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    if name.ends_with(".html")
        && let Ok(v) = header::HeaderValue::from_str(&csp())
    {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    r
}

/// The app screens' content rules (security plan, hole 3): scripts only from the app's own files (no inline script, no
/// eval), so a bad string shown on a screen can't run. Pictures, videos and live looks at a site may come from any https
/// address (customer sites, the file store); a brand's own font previews load from Google Fonts only when looked at. The
/// desktop window also talks to its shell (`ipc:`). Sign-in's Supabase project when one is set.
fn csp() -> String {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut connect = String::from("'self' https: data: blob:");
    if let Some(u) = get("NEXT_PUBLIC_SUPABASE_URL").filter(|u| u.starts_with("https://")) {
        connect.push_str(&format!(" {}", u.replacen("https://", "wss://", 1)));
    }
    if get("GTM_DESKTOP").is_some() {
        connect.push_str(" ipc: http://ipc.localhost");
    }
    format!(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         font-src 'self' data: https://fonts.gstatic.com; img-src 'self' data: blob: https:; media-src 'self' data: blob: https:; \
         connect-src {connect}; frame-src 'self' https: blob: data:; worker-src 'self' blob:; object-src 'none'; \
         base-uri 'self'; form-action 'self'; frame-ancestors 'self'"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screens() -> Screens {
        Screens {
            app_host: Some("app.example.com".into()),
            own_hosts: String::new(),
            supabase: None,
            db: None,
        }
    }
    fn get(host: &str, path: &str) -> Request {
        Request::builder()
            .uri(path)
            .header("host", host)
            .body(Body::empty())
            .expect("request")
    }

    #[tokio::test]
    async fn pages_files_and_what_goes_to_node() {
        let s = screens();
        for p in ["/api/state", "/lp/abc", "/auth/callback?x=1", "/a/one/two"] {
            assert!(
                s.serve(&get("app.example.com", p)).await.is_none(),
                "{p} goes to Node"
            );
        }
        assert!(
            s.serve(&get("www.customer.com", "/pricing"))
                .await
                .is_none(),
            "customer domains: hosted pages"
        );
        let page = s
            .serve(&get("app.example.com", "/outbound/plays"))
            .await
            .expect("served");
        if Dist::get("index.html").is_some() {
            assert_eq!(page.status(), StatusCode::OK);
            // Public pages for things that don't exist: still the page, with a 404 (no database: only the shapes).
            for (p, want) in [
                ("/guides/meta-ads-key", StatusCode::OK),
                ("/guides/sample-id", StatusCode::NOT_FOUND),
                ("/share/t/sample-id", StatusCode::NOT_FOUND),
                ("/share/t/sh_abcdefghijklmnopqrstuvwxyz", StatusCode::OK),
            ] {
                let r = s.serve(&get("app.example.com", p)).await.expect("served");
                assert_eq!(r.status(), want, "{p}");
            }
            assert_eq!(page.headers()[header::CACHE_CONTROL], "no-cache");
            let rules = page.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()
                .expect("csp");
            assert!(rules.contains("script-src 'self';") && !rules.contains("unsafe-eval"));
            let asset = Dist::iter()
                .find(|f| f.starts_with("assets/") && f.ends_with(".js"))
                .expect("a built script");
            let res = s
                .serve(&get("app.example.com", &format!("/{asset}")))
                .await
                .expect("file");
            assert_eq!(
                res.headers()[header::CACHE_CONTROL],
                "public, max-age=31536000, immutable"
            );
            assert_eq!(res.headers()[header::CONTENT_TYPE], "text/javascript");
        }
    }
}
