//! gtm-pages on workers-rs (stage 7.2, port of the TypeScript Worker in `cloudflare/pages`): one customer page per
//! request, from R2. GET /<slug> → that company's page when ?a=<link token> matches one (sha256 of the token names the
//! file, so a forged link finds nothing); else the audience version the routing map picks (?v=<version>, utm_source /
//! utm_campaign, country; a held-out share of matched visitors gets the base page marked "held out", by the lpvid
//! cookie, so the lift is measured), else the base page. POST /<slug> → the form goes to the app (with LP_EDGE_KEY),
//! then back to the page with a thank-you. Never serves the zone's own hosts. No app, no database per view: R2 reads
//! only (the routing map is kept in memory for a minute). Also /sitemap.xml and /robots.txt per host, 301 for a
//! renamed page, and pages at a path on the customer's own site (/lp-site/<host>/… on the pages host, /_lp/ping).

pub mod route;

#[cfg(target_arch = "wasm32")]
mod worker_main {
    use crate::route::{self, Visit};
    use serde_json::Value;
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    use worker::*;

    #[derive(Clone, Copy, PartialEq)]
    enum Cache {
        Public,
        Private,
        Personal,
    }

    fn html(body: &str, status: u16, cache: Cache, extra: &[(String, String)]) -> Result<Response> {
        let h = Headers::new();
        h.set("content-type", "text/html; charset=utf-8")?;
        h.set("x-content-type-options", "nosniff")?;
        h.set("referrer-policy", "strict-origin-when-cross-origin")?;
        h.set(
            "cache-control",
            match cache {
                Cache::Personal => "private, no-store",
                Cache::Private => "private, max-age=0, must-revalidate",
                Cache::Public => "public, max-age=60",
            },
        )?;
        if cache == Cache::Personal {
            h.set("x-robots-tag", "noindex")?;
        }
        for (k, v) in extra {
            h.set(k, v)?;
        }
        Ok(Response::from_bytes(body.as_bytes().to_vec())?.with_status(status).with_headers(h))
    }
    fn plain(body: String, status: u16, headers: &[(&str, &str)]) -> Result<Response> {
        let h = Headers::new();
        for (k, v) in headers {
            h.set(k, v)?;
        }
        Ok(Response::from_bytes(body.into_bytes())?.with_status(status).with_headers(h))
    }
    fn redirect(status: u16, location: &str, cache: Option<&str>) -> Result<Response> {
        let h = Headers::new();
        h.set("location", location)?;
        if let Some(c) = cache {
            h.set("cache-control", c)?;
        }
        Ok(Response::empty()?.with_status(status).with_headers(h))
    }

    async fn text_of(b: &Bucket, key: &str) -> Result<Option<String>> {
        match b.get(key).execute().await? {
            Some(o) => match o.body() {
                Some(body) => Ok(Some(String::from_utf8_lossy(&body.bytes().await?).into_owned())),
                None => Ok(Some(String::new())),
            },
            None => Ok(None),
        }
    }

    // Routing maps per page, kept a minute per isolate (a publish shows within a minute).
    type Map = Option<std::result::Result<Value, String>>;
    thread_local! {
        static ROUTES: RefCell<(HashMap<String, (f64, Map)>, VecDeque<String>)> = RefCell::new(Default::default());
    }
    async fn routes_of(b: &Bucket, base: &str) -> Result<Map> {
        let now = Date::now().as_millis() as f64;
        if let Some(hit) = ROUTES.with(|r| r.borrow().0.get(base).filter(|h| now - h.0 < 60_000.0).map(|h| h.1.clone())) {
            return Ok(hit);
        }
        let r = match text_of(b, &format!("{base}routes.json")).await? {
            Some(t) => route::parse_routes(&t),
            None => None,
        };
        ROUTES.with(|cell| {
            let mut c = cell.borrow_mut();
            if c.0.insert(base.to_owned(), (now, r.clone())).is_none() {
                c.1.push_back(base.to_owned());
            }
            if c.0.len() > 500
                && let Some(first) = c.1.pop_front()
            {
                c.0.remove(&first);
            }
        });
        Ok(r)
    }

    fn new_id() -> String {
        use base64::Engine as _;
        let mut b = [0u8; 9];
        getrandom::fill(&mut b).expect("the system random number source failed");
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    }

    #[event(fetch)]
    pub async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
        let u = req.url()?;
        let var = |k: &str| env.var(k).map(|v| v.to_string()).unwrap_or_default();
        let (app, zone) = (var("APP_ORIGIN"), var("OWN_ZONE"));
        let mut host = u.host_str().unwrap_or("").to_lowercase();
        let mut pathname = u.path().to_owned();
        let search = match u.query() {
            Some(q) if !q.is_empty() => format!("?{q}"),
            _ => String::new(),
        };
        let q = |k: &str| u.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
        let has = |k: &str| u.query_pairs().any(|(n, _)| n == k);
        let method = req.method();
        let get_or_head = matches!(method, Method::Get | Method::Head);
        // A path on the customer's own site, sent here by their reverse proxy: /lp-site/<their host>/<rest>.
        let pages_host = Some(var("PAGES_HOST")).filter(|v| !v.is_empty()).unwrap_or_else(|| format!("pages.{zone}")).to_lowercase();
        let via = if host == pages_host { route::via(&pathname) } else { None };
        if let Some((h, p)) = &via {
            host = h.clone();
            pathname = p.clone();
        } else if host == zone || host.ends_with(&format!(".{zone}")) {
            // Belt and braces: the zone's own hosts go to their origin untouched, even if a route sends them here.
            return Fetch::Request(req).send().await;
        }
        if !route::ok_host(&host) {
            return html(route::NOT_FOUND, 404, Cache::Public, &[]);
        }
        if via.is_some() && pathname == "/_lp/ping" {
            return plain(format!("lp-ok {host}"), 200, &[("content-type", "text/plain; charset=utf-8"), ("cache-control", "no-store")]);
        }
        // An ebook edition handed out by a page's form (/a/<pub>/<edition>?t=…): served by the app, on this address.
        if route::is_ebook(&pathname) && get_or_head {
            let init = RequestInit { method, redirect: RequestRedirect::Manual, ..RequestInit::default() };
            return Fetch::Request(Request::new_with_init(&format!("{app}{pathname}{search}"), &init)?).send().await;
        }
        // The host's sitemap (and a subdomain's robots.txt), written on publish.
        let bucket = env.bucket("PAGES")?;
        let robots = pathname == "/robots.txt" && via.is_none();
        if (pathname == "/sitemap.xml" || robots) && get_or_head {
            let f = text_of(&bucket, &format!("lp-sites/{host}{pathname}")).await?;
            let ty = if robots { "text/plain; charset=utf-8" } else { "application/xml; charset=utf-8" };
            return match f {
                None if robots => plain("User-agent: *\nAllow: /\n".into(), 200, &[("content-type", ty)]),
                None => html(route::NOT_FOUND, 404, Cache::Public, &[]),
                Some(t) => plain(t, 200, &[("content-type", ty), ("cache-control", "public, max-age=300"), ("x-content-type-options", "nosniff")]),
            };
        }
        let slug = route::slug_of(&pathname).to_owned();
        if !route::ok_slug(&slug) {
            return html(route::NOT_FOUND, 404, Cache::Public, &[]);
        }
        let base = format!("lp-sites/{host}/{slug}/");
        let routes = match routes_of(&bucket, &base).await? {
            // A renamed page: its old address forwards for good.
            Some(Err(to)) => return redirect(301, &format!("{to}{search}"), Some("public, max-age=3600")),
            Some(Ok(r)) => Some(r),
            None => None,
        };
        if let Some(to) = routes.as_ref().and_then(|r| r.get("moved")) {
            return redirect(301, &format!("{}{search}", route::js_str(to)), Some("public, max-age=3600"));
        }
        let prefix = routes.as_ref().map(|r| route::js_str(&r["prefix"])).unwrap_or_default();
        let here = format!("{prefix}/{slug}");
        if method == Method::Post {
            let mut req = req;
            // Decoded leniently, as JS `req.text()` is: bad UTF-8 becomes U+FFFD instead of an error.
            // Passed on whole: the app refuses one that's too long, and the page says it didn't go through.
            let body = String::from_utf8_lossy(&req.bytes().await.unwrap_or_default()).into_owned();
            let f = |k: &str| form_urlencoded::parse(body.as_bytes()).find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).unwrap_or_default();
            let (a, v) = (f("a"), f("v"));
            let h = Headers::new();
            h.set("content-type", "application/x-www-form-urlencoded")?;
            h.set("x-lp-edge-key", &env.secret("LP_EDGE_KEY").map(|s| s.to_string()).unwrap_or_default())?;
            let init = RequestInit { method: Method::Post, headers: h, body: Some(body.clone().into()), ..RequestInit::default() };
            let url = format!("{app}/api/abm/lp/form?host={}&slug={}", route::enc(&host), route::enc(&slug));
            let ok = match Request::new_with_init(&url, &init) {
                Ok(r) => matches!(Fetch::Request(r).send().await, Ok(res) if (200..300).contains(&res.status_code())),
                Err(_) => false,
            };
            // Back to the same version (a held-out visitor's form says v=base, so they stay on the base page).
            let keep = if !a.is_empty() && route::ok_token(&a) {
                format!("&a={}", route::enc(&a))
            } else if route::ok_version(&v) && !v.starts_with("company:") {
                format!("&v={}", route::enc(&v))
            } else {
                String::new()
            };
            return redirect(303, &format!("{here}?{}{keep}#form", if ok { "sent=1" } else { "error=1" }), None);
        }
        if !get_or_head {
            return Ok(Response::empty()?.with_status(405));
        }
        let token = q("a").unwrap_or_default();
        let mine = if route::ok_token(&token) { text_of(&bucket, &format!("{base}{}.html", route::sha40(&token))).await? } else { None };
        let mut cache = if mine.is_some() { Cache::Personal } else { Cache::Public };
        let mut extra = vec![];
        let mut page = mine;
        if page.is_none() {
            let mut file = "default".to_owned();
            if let Some(r) = &routes {
                let mut cookie_id = route::cookie_id(&req.headers().get("cookie")?.unwrap_or_default());
                let cc = req.headers().get("cf-ipcountry")?.unwrap_or_default();
                let mut visit = Visit { v: q("v"), utm_source: q("utm_source"), utm_campaign: q("utm_campaign"), country: route::country_of(&cc), cookie_id: cookie_id.clone() };
                let mut pick = route::pick_edge(r, &visit);
                if pick.uses_cookie && cookie_id.is_none() {
                    // First visit that matched a version: a sticky id, then the holdout decided with it (same as the app).
                    let id = new_id();
                    extra.push(("set-cookie".to_owned(), format!("lpvid={id}; Path=/; Max-Age=31536000; SameSite=Lax; Secure")));
                    cookie_id = Some(id);
                    visit.cookie_id = cookie_id.clone();
                    pick = route::pick_edge(r, &visit);
                }
                if route::ok_file(&pick.file) {
                    file = pick.file.clone();
                }
                if pick.uses_cookie || route::uses_country(r) {
                    cache = Cache::Private;
                }
            }
            page = text_of(&bucket, &format!("{base}{file}.html")).await?;
            if page.is_none() && file != "default" {
                page = text_of(&bucket, &format!("{base}default.html")).await?;
            }
        }
        let Some(page) = page else {
            return html(route::NOT_FOUND, 404, Cache::Public, &[]);
        };
        let (sent, error) = (has("sent"), has("error"));
        let page = route::after_form(page, sent, error);
        if (sent || error) && cache != Cache::Personal {
            cache = Cache::Private;
        }
        html(&page, 200, cache, &extra)
    }
}
