//! The public page routes and the page tools around them: `/lp/<id>`, `/lp-host/…` (the customer's subdomain),
//! `/lp-site/<host>/…` (a path on their site), `/api/lp/beacon`, `/api/lp/who`, `/api/abm/lp/form` (the edge Worker's
//! form fills), and signed-in `/api/abm/lp/domain`, `/api/abm/lp/pages/<id>/{preview,resolve,results,mark}`.
//! Node: `app/lp/[id]`, `app/lp-host/[[...path]]`, `app/lp-site/[host]/[[...path]]`, `app/api/lp/{beacon,who}`,
//! `app/api/abm/lp/{form,domain}`, `app/api/abm/lp/pages/[id]/{preview,resolve,results,mark}`, `pipeline/abm-lp/http.ts`.

use super::{MAX, Need, handle, json_err, member, not_found, qget, qhas};
use crate::api::Api;
use axum::{
    Router,
    body::Bytes,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use gtm_areas::abm_lp::snapshot::{self as S, Out};
use gtm_areas::abm_lp::{Lp, LpError, base, pages as P, recognize, results, serve, site, views};
use serde_json::{Value, json};

pub fn add(mut r: Router<Api>, sw: &dyn Fn(&str) -> bool) -> Router<Api> {
    if sw("/lp/[id]") {
        r = r.route("/lp/{id}", get(lp_get).post(lp_post));
    }
    if sw("/lp-host/[[...path]]") {
        r = r
            .route("/lp-host", get(host_get_root).post(host_post_root))
            .route("/lp-host/{*path}", get(host_get).post(host_post));
    }
    if sw("/lp-site/[host]/[[...path]]") {
        r = r
            .route("/lp-site/{host}", get(site_get_root).post(site_post_root))
            .route("/lp-site/{host}/{*path}", get(site_get).post(site_post));
    }
    if sw("/api/lp/beacon") {
        r = r.route("/api/lp/beacon", post(beacon).options(beacon_options));
    }
    if sw("/api/lp/who") {
        r = r.route("/api/lp/who", get(who).options(who_options));
    }
    if sw("/api/abm/lp/form") {
        r = r.route("/api/abm/lp/form", post(edge_form));
    }
    if sw("/api/abm/lp/domain") {
        r = r.route("/api/abm/lp/domain", get(domain_get).post(domain_post));
    }
    if sw("/api/abm/lp/pages/[id]/preview") {
        r = r.route("/api/abm/lp/pages/{id}/preview", get(preview));
    }
    if sw("/api/abm/lp/pages/[id]/resolve") {
        r = r.route("/api/abm/lp/pages/{id}/resolve", get(resolve));
    }
    if sw("/api/abm/lp/pages/[id]/results") {
        r = r.route("/api/abm/lp/pages/{id}/results", get(results_route));
    }
    if sw("/api/abm/lp/pages/[id]/mark") {
        r = r.route("/api/abm/lp/pages/{id}/mark", post(mark));
    }
    r
}

// ---- helpers (Node pipeline/abm-lp/http.ts) -------------------------------------------------------------------------------
/// A served page with its content security policy added (200 HTML only; 304s and redirects pass through).
fn with_page_csp(mut o: Out) -> Out {
    let html = o.status == 200
        && o.headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("content-type") && v.contains("text/html"));
    if html {
        let page = String::from_utf8_lossy(&o.body).into_owned();
        let csp = gtm_areas::abm_lp::csp::page_csp(&page, &gtm_areas::b::urls::public_url());
        o.headers
            .retain(|(k, _)| !k.eq_ignore_ascii_case("content-security-policy"));
        o.headers.push(("content-security-policy".into(), csp));
    }
    o
}
fn send(o: Out) -> Response {
    let mut r = (
        StatusCode::from_u16(o.status).unwrap_or(StatusCode::OK),
        o.body,
    )
        .into_response();
    let h = r.headers_mut();
    // Bytes answer as octet-stream by default; only the types the page sets itself (a 303 has none, as Node).
    h.remove(axum::http::header::CONTENT_TYPE);
    for (k, v) in &o.headers {
        if let (Ok(k), Ok(v)) = (axum::http::HeaderName::from_bytes(k.as_bytes()), v.parse()) {
            h.insert(k, v);
        }
    }
    r
}
fn hv<'a>(h: &'a HeaderMap, k: &str) -> Option<&'a str> {
    h.get(k).and_then(|v| v.to_str().ok())
}
/// Node `serveHtml(null)`: the plain not-found page.
fn no_page() -> Response {
    send(Out {
        status: 404,
        headers: vec![
            ("content-type".into(), "text/html; charset=utf-8".into()),
            (
                "content-security-policy".into(),
                gtm_areas::abm_lp::csp::NOT_FOUND_CSP.into(),
            ),
        ],
        body: S::NOT_FOUND_HTML.as_bytes().to_vec(),
    })
}
/// Node `hostOf`: the request's own Host, without the port, lowercased. A client-sent `x-lp-host` is never trusted
/// (anyone could send it to our address and have another company's pages served there).
fn host_of(h: &HeaderMap) -> String {
    hv(h, "host")
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase()
}
/// The longest form post taken (bytes). Longer is refused in words, never cut.
const FORM_MAX: usize = 200_000;
/// The urlencoded body: every field as it was typed (a repeated name keeps its last value).
fn read_form(body: &[u8]) -> Result<Vec<(String, String)>, LpError> {
    if body.len() > FORM_MAX {
        return Err(LpError::new(
            413,
            "That's too long to send. Shorten it and send it again.",
        ));
    }
    let mut out: Vec<(String, String)> = vec![];
    for (k, v) in url::form_urlencoded::parse(body) {
        match out.iter_mut().find(|(n, _)| *n == k) {
            Some(x) => x.1 = v.into_owned(),
            None => out.push((k.into_owned(), v.into_owned())),
        }
    }
    Ok(out)
}
/// What a visitor sees when their form wasn't saved: never the thank-you.
fn not_sent(e: &LpError) -> Response {
    let (status, words) = match e.status {
        s @ (400 | 413 | 429) => (s, e.message.as_str()),
        _ => (
            503,
            "Something went wrong on our side. Try again in a few minutes.",
        ),
    };
    if status == 503 {
        eprintln!("lp form not saved: {e}");
    }
    send(Out {
        status,
        headers: vec![
            ("content-type".into(), "text/html; charset=utf-8".into()),
            ("cache-control".into(), "no-store".into()),
            (
                "content-security-policy".into(),
                gtm_areas::abm_lp::csp::NOT_FOUND_CSP.into(),
            ),
        ],
        body: format!(
            "<!doctype html><title>Not sent</title><meta name=\"viewport\" content=\"width=device-width\"><div style=\"font:16px system-ui;padding:40px\"><p><b>Your form wasn’t sent.</b></p><p>{words}</p><p>Go back in your browser to find what you typed.</p></div>"
        )
        .into_bytes(),
    })
}
fn form_a(f: &[(String, String)]) -> Option<&str> {
    f.iter()
        .find(|(k, _)| k == "a")
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}
fn ok_id(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
fn ok_slug(s: &str) -> bool {
    (1..=80).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn ok_host(h: &str) -> bool {
    let p: Vec<&str> = h.split('.').collect();
    p.len() >= 2
        && p.iter().all(|x| {
            !x.is_empty()
                && x.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}
/// Catch-all segments (Next's `[[...path]]`; axum has already decoded them).
fn segs(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn slug_of(path: &[String]) -> String {
    P::js_slice(path.first().map(String::as_str).unwrap_or(""), 80)
}
fn live_req(h: &HeaderMap, query: Option<&str>, action: &str) -> S::LiveReq {
    S::live_req_of(
        query,
        hv(h, "cookie"),
        hv(h, "cf-ipcountry"),
        hv(h, "if-none-match"),
        action,
    )
}
fn search(query: Option<&str>) -> String {
    query
        .filter(|q| !q.is_empty())
        .map(|q| format!("?{q}"))
        .unwrap_or_default()
}
/// Rate-limited per network and page.
async fn submit(lp: &Lp, s: &Value, f: &[(String, String)], h: &HeaderMap) -> Result<(), LpError> {
    let ip = super::super::routes_more::client_ip(h);
    serve::submit_form(lp, &base::js_str(&s["companyId"]), &s["page"], f, &ip).await?;
    Ok(())
}
fn sent_location(s: &Value, f: &[(String, String)]) -> String {
    format!(
        "{}?sent=1{}#form",
        S::form_path(s),
        form_a(f)
            .map(|a| format!("&a={}", serve::enc(a)))
            .unwrap_or_default()
    )
}
fn see_other(location: &str) -> Response {
    send(Out {
        status: 303,
        headers: vec![("location".into(), location.into())],
        body: vec![],
    })
}
async fn ebook(lp: &Lp, path: &[String], query: Option<&str>) -> Response {
    let t = qget(query, "t");
    match gtm_areas::abm_lp::proof::serve_ebook(
        lp,
        &path[1],
        &path[2],
        t.as_deref(),
        qhas(query, "pdf"),
    )
    .await
    {
        Ok((status, headers, body)) => send(Out {
            status,
            headers,
            body,
        }),
        Err(_) => no_page(),
    }
}

// ---- /lp/<id> ---------------------------------------------------------------------------------------------------------------
async fn by_id(lp: &Lp, id: &str) -> Option<Value> {
    if !ok_id(id) {
        return None;
    }
    S::snapshot_by_id(lp, id).await.ok().flatten()
}
async fn lp_get(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    let snap = by_id(&api.lp, &id).await;
    send(with_page_csp(
        S::respond(
            &api.lp,
            snap.as_ref(),
            live_req(&headers, q.as_deref(), &format!("/lp/{id}")),
            true,
        )
        .await,
    ))
}
async fn lp_post(
    State(api): State<Api>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(snap) = by_id(&api.lp, &id).await else {
        return no_page();
    };
    let f = match read_form(&body) {
        Ok(f) => f,
        Err(e) => return not_sent(&e),
    };
    if let Err(e) = submit(&api.lp, &snap, &f, &headers).await {
        return not_sent(&e);
    }
    // Node `Response.redirect(new URL(…, req.url), 303)`: an absolute address on the request's origin.
    let proto = hv(&headers, "x-forwarded-proto")
        .and_then(|p| p.split(',').next())
        .map(str::trim)
        .unwrap_or("http");
    let host = hv(&headers, "host").unwrap_or("localhost");
    let a = form_a(&f)
        .map(|a| format!("&a={}", serve::enc(a)))
        .unwrap_or_default();
    see_other(&format!("{proto}://{host}/lp/{id}?sent=1{a}#form"))
}

// ---- /lp-host/… (the customer's subdomain) -------------------------------------------------------------------------------------
async fn host_find(lp: &Lp, headers: &HeaderMap, path: &[String]) -> Option<Value> {
    let host = host_of(headers);
    let slug = slug_of(path);
    if host.is_empty() || !ok_slug(&slug) {
        return None;
    }
    S::snapshot_by_host(lp, &host, &slug).await.ok().flatten()
}
async fn host_serve(
    api: Api,
    headers: HeaderMap,
    q: Option<String>,
    path: Vec<String>,
) -> Response {
    let lp = &api.lp;
    if path.len() == 3 && path[0] == "a" {
        return ebook(lp, &path, q.as_deref()).await;
    }
    if path.len() == 1 && (path[0] == "sitemap.xml" || path[0] == "robots.txt") {
        let f = S::site_files(lp, &host_of(&headers)).await.ok().flatten();
        let Some(f) = f.filter(|f| !base::truthy(&f["site"]["prefix"])) else {
            return no_page();
        };
        return send(if path[0] == "sitemap.xml" {
            S::text_response(&base::js_str(&f["sitemap"]), "application/xml")
        } else {
            S::text_response(&base::js_str(&f["robots"]), "text/plain")
        });
    }
    let snap = host_find(lp, &headers, &path).await;
    if let Some(to) = snap
        .as_ref()
        .and_then(|s| S::moved_to(s, &slug_of(&path), &search(q.as_deref())))
    {
        return send(S::moved(&to));
    }
    let action = snap
        .as_ref()
        .map(S::form_path)
        .unwrap_or_else(|| "/".into());
    send(with_page_csp(
        S::respond(
            lp,
            snap.as_ref(),
            live_req(&headers, q.as_deref(), &action),
            false,
        )
        .await,
    ))
}
async fn host_take(api: Api, headers: HeaderMap, path: Vec<String>, body: Bytes) -> Response {
    let Some(snap) = host_find(&api.lp, &headers, &path).await else {
        return no_page();
    };
    let f = match read_form(&body) {
        Ok(f) => f,
        Err(e) => return not_sent(&e),
    };
    if let Err(e) = submit(&api.lp, &snap, &f, &headers).await {
        return not_sent(&e);
    }
    see_other(&sent_location(&snap, &f))
}
async fn host_get_root(
    State(api): State<Api>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    host_serve(api, headers, q, vec![]).await
}
async fn host_get(
    State(api): State<Api>,
    Path(path): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    host_serve(api, headers, q, segs(&path)).await
}
async fn host_post_root(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    host_take(api, headers, vec![], body).await
}
async fn host_post(
    State(api): State<Api>,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    host_take(api, headers, segs(&path), body).await
}

// ---- /lp-site/<host>/… (a path on the customer's site) ------------------------------------------------------------------------
/// Node `decodeURIComponent(host).toLowerCase()` (axum has already decoded it).
fn site_host(h0: &str) -> String {
    h0.to_lowercase()
}
async fn site_find(lp: &Lp, host: &str, path: &[String]) -> (Option<Value>, String) {
    let slug = slug_of(path);
    if !ok_host(host) || !ok_slug(&slug) {
        return (None, slug);
    }
    let snap = S::snapshot_by_host(lp, host, &slug).await.ok().flatten();
    (snap.filter(|s| base::truthy(&s["prefix"])), slug)
}
async fn ping_ok(lp: &Lp, host: &str) -> bool {
    let now = chrono::Utc::now().timestamp_millis();
    let hit = lp.mem.pings.lock().expect("pings").get(host).copied();
    if let Some((at, ok)) = hit.filter(|(at, _)| now - at <= 60_000) {
        let _ = at;
        return ok;
    }
    let ok =
        sqlx::query_scalar::<_, i32>("select 1 from abm_lp_domains where host = $1 and path <> ''")
            .bind(host)
            .fetch_optional(&lp.db)
            .await
            .ok()
            .flatten()
            .is_some();
    let mut m = lp.mem.pings.lock().expect("pings");
    m.insert(host.to_owned(), (now, ok));
    if m.len() > 2000 {
        m.clear();
    }
    ok
}
async fn site_serve(
    api: Api,
    h0: String,
    q: Option<String>,
    headers: HeaderMap,
    path: Vec<String>,
) -> Response {
    let lp = &api.lp;
    let host = site_host(&h0);
    if !ok_host(&host) {
        return no_page();
    }
    if path.len() == 2 && path[0] == "_lp" && path[1] == "ping" {
        return if ping_ok(lp, &host).await {
            send(S::text_response(&serve::ping_text(&host), "text/plain"))
        } else {
            no_page()
        };
    }
    if path.len() == 3 && path[0] == "a" {
        return ebook(lp, &path, q.as_deref()).await;
    }
    if path.len() == 1 && path[0] == "sitemap.xml" {
        let f = S::site_files(lp, &host).await.ok().flatten();
        return match f.filter(|f| base::truthy(&f["site"]["prefix"])) {
            Some(f) => send(S::text_response(
                &base::js_str(&f["sitemap"]),
                "application/xml",
            )),
            None => no_page(),
        };
    }
    let (snap, slug) = site_find(lp, &host, &path).await;
    if let Some(to) = snap
        .as_ref()
        .and_then(|s| S::moved_to(s, &slug, &search(q.as_deref())))
    {
        return send(S::moved(&to));
    }
    let action = snap
        .as_ref()
        .map(S::form_path)
        .unwrap_or_else(|| "/".into());
    send(with_page_csp(
        S::respond(
            lp,
            snap.as_ref(),
            live_req(&headers, q.as_deref(), &action),
            false,
        )
        .await,
    ))
}
async fn site_take(api: Api, h0: String, path: Vec<String>, body: Bytes) -> Response {
    let (snap, _) = site_find(&api.lp, &site_host(&h0), &path).await;
    let Some(snap) = snap else { return no_page() };
    let f = match read_form(&body) {
        Ok(f) => f,
        Err(e) => return not_sent(&e),
    };
    // Per-page limit only: posts arrive through the customer's own proxy, so every visitor shares its address.
    if let Err(e) = serve::submit_form(
        &api.lp,
        &base::js_str(&snap["companyId"]),
        &snap["page"],
        &f,
        "",
    )
    .await
    {
        return not_sent(&e);
    }
    see_other(&sent_location(&snap, &f))
}
async fn site_get_root(
    State(api): State<Api>,
    Path(h0): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    site_serve(api, h0, q, headers, vec![]).await
}
async fn site_get(
    State(api): State<Api>,
    Path((h0, path)): Path<(String, String)>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    site_serve(api, h0, q, headers, segs(&path)).await
}
async fn site_post_root(State(api): State<Api>, Path(h0): Path<String>, body: Bytes) -> Response {
    site_take(api, h0, vec![], body).await
}
async fn site_post(
    State(api): State<Api>,
    Path((h0, path)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    site_take(api, h0, segs(&path), body).await
}

// ---- /api/lp/beacon --------------------------------------------------------------------------------------------------------------
const BEACON_H: [(&str, &str); 4] = [
    ("access-control-allow-origin", "*"),
    ("access-control-allow-methods", "POST, OPTIONS"),
    ("access-control-allow-headers", "content-type"),
    ("cache-control", "no-store"),
];
fn done() -> Response {
    (StatusCode::NO_CONTENT, BEACON_H).into_response()
}
async fn beacon_options() -> Response {
    done()
}
async fn beacon(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let lp = &api.lp;
    if views::is_bot(hv(&headers, "user-agent")) {
        return done();
    }
    let text = P::js_slice(&String::from_utf8_lossy(&body), 4000);
    let Ok(b) = serde_json::from_str::<Value>(&text) else {
        return done();
    };
    let page_id = if b["p"].is_null() {
        String::new()
    } else {
        base::js_str(&b["p"])
    };
    if !ok_id(&page_id) {
        return done();
    }
    let Some(s) = S::snapshot_by_id(lp, &page_id).await.ok().flatten() else {
        return done();
    };
    let v = if b["v"].is_null() {
        "base".to_owned()
    } else {
        base::js_str(&b["v"])
    };
    let versions = s["page"]["versions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let has_version = |id: &str| versions.iter().any(|x| x["id"] == id);
    let company = v.strip_prefix("company:");
    let ok =
        v == "base" || has_version(&v) || company.is_some_and(|a| !s["companyPages"][a].is_null());
    if !ok {
        return done();
    }
    let id = if b["id"].is_null() {
        String::new()
    } else {
        base::js_str(&b["id"])
    };
    let visitor = ((6..=40).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
    .then_some(id);
    let mut ev =
        json!({ "companyId": s["companyId"], "pageId": page_id, "versionId": v, "holdout": false });
    if let Some(a) = company {
        ev["accountId"] = json!(a);
    }
    if let Some(x) = &visitor {
        ev["visitor"] = json!(x);
    }
    if b["k"] == "d" {
        let ids: Vec<String> = s["page"]["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| base::js_str(&x["id"]))
            .collect();
        let seen: Vec<String> = b["s"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|x| ids.iter().any(|i| i == x))
            .take(40)
            .map(str::to_owned)
            .collect();
        let reach = b["f"]
            .as_str()
            .filter(|f| ids.iter().any(|i| i == f))
            .map(str::to_owned)
            .or_else(|| seen.last().cloned());
        let booked = b["b"].as_f64() == Some(1.0);
        if seen.is_empty() && !booked {
            return done();
        }
        ev["kind"] = json!("depth");
        if let Some(r) = reach {
            ev["reach"] = json!(r);
        }
        ev["seen"] = json!(seen);
        ev["booked"] = json!(booked);
        views::record_view(lp, ev, None);
        return done();
    }
    let w = b["w"]
        .as_str()
        .filter(|w| has_version(w))
        .map(str::to_owned);
    ev["holdout"] = json!(b["h"].as_f64() == Some(1.0) && w.is_some());
    if let Some(w) = w {
        ev["wouldBe"] = json!(w);
    }
    ev["kind"] = json!("view");
    views::record_view(lp, ev, None);
    done()
}

// ---- /api/lp/who -----------------------------------------------------------------------------------------------------------------
const WHO_H: [(&str, &str); 3] = [
    ("access-control-allow-origin", "*"),
    ("access-control-allow-methods", "GET, OPTIONS"),
    ("cache-control", "private, no-store"),
];
async fn who_options() -> Response {
    (StatusCode::NO_CONTENT, WHO_H).into_response()
}
async fn who(State(api): State<Api>, RawQuery(q): RawQuery, headers: HeaderMap) -> Response {
    if views::is_bot(hv(&headers, "user-agent")) {
        return (WHO_H, axum::Json(json!({}))).into_response();
    }
    let p = qget(q.as_deref(), "p").unwrap_or_default();
    let r = recognize::recognize(&api.lp, &p, &crate::api::routes_more::client_ip(&headers))
        .await
        .unwrap_or_else(|_| json!({ "why": "error" }));
    let out = if base::truthy(&r["a"]) {
        json!({ "a": r["a"] })
    } else {
        json!({})
    };
    (WHO_H, axum::Json(out)).into_response()
}

// ---- /api/abm/lp/form (the edge Worker's form fills) -------------------------------------------------------------------------
async fn edge_form(
    State(api): State<Api>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = &api.lp;
    let key = lp.env.edge_key.clone();
    let got = hv(&headers, "x-lp-edge-key").unwrap_or("");
    if key.is_empty() || !base::same(key.as_bytes(), got.as_bytes()) {
        return json_err(401, "Not allowed");
    }
    let host = P::js_slice(
        &qget(q.as_deref(), "host")
            .unwrap_or_default()
            .to_lowercase(),
        120,
    );
    let slug = P::js_slice(&qget(q.as_deref(), "slug").unwrap_or_default(), 80);
    let Some(co) = serve::company_by_host(lp, &host).await.ok().flatten() else {
        return json_err(404, "Not found");
    };
    let Some(page) = serve::page_by_slug(lp, &co, &slug)
        .await
        .ok()
        .flatten()
        .filter(|p| p["status"] == "live")
    else {
        return json_err(404, "Not found");
    };
    let sent = match read_form(&body) {
        Ok(f) => serve::submit_form(lp, &co, &page, &f, "").await,
        Err(e) => Err(e),
    };
    match sent {
        Ok(r) => {
            let mut out = json!({ "ok": true });
            if base::truthy(&r["id"]) {
                out["id"] = r["id"].clone();
            }
            axum::Json(out).into_response()
        }
        Err(e) if e.is_internal() => {
            eprintln!("lp form not saved: {e}");
            json_err(503, "Not saved. Try again")
        }
        Err(e) => json_err(e.status, &e.message),
    }
}

// ---- signed in -------------------------------------------------------------------------------------------------------------------
async fn domain_get(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/domain", &method, &headers, &body, Need::View, MAX, |m, _| async move {
        Ok(json!({ "domain": serve::domain_of(&lp, &m.company_id).await?, "target": serve::target(&lp) }))
    })
    .await
}
async fn domain_post(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/domain", &method, &headers, &body, Need::Edit, MAX, |m, b| async move {
        let co = m.company_id.as_str();
        if base::truthy(&b["remove"]) {
            serve::remove_domain(&lp, co).await?;
            return Ok(json!({ "domain": null, "target": serve::target(&lp) }));
        }
        if base::truthy(&b["check"]) {
            return Ok(json!({ "domain": serve::check_domain(&lp, co).await?, "target": serve::target(&lp) }));
        }
        let host = if b["host"].is_null() { String::new() } else { base::js_str(&b["host"]) };
        let path = base::truthy(&b["path"]).then(|| base::js_str(&b["path"]));
        Ok(json!({ "domain": serve::set_domain(&lp, co, &host, path.as_deref(), b["mode"] == "path").await?, "target": serve::target(&lp) }))
    })
    .await
}
/// Preview a page as one company sees it, drafts included; never indexed, no scripts.
async fn preview(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    let m = match member(&api, &headers, Need::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let lp = &api.lp;
    let html = async {
        let page = P::get_page(lp, &m.company_id, &id).await?;
        let o = serve::HtmlOpts {
            account_id: qget(q.as_deref(), "account"),
            preview: true,
            form_action: "#".into(),
            ..Default::default()
        };
        serve::html_for(lp, &m.company_id, &page, &o).await
    }
    .await;
    match html {
        Ok(Some(h)) => (
            [
                ("content-type", "text/html; charset=utf-8"),
                ("x-robots-tag", "noindex"),
                ("cache-control", "no-store"),
                (
                    "content-security-policy",
                    "script-src 'none'; frame-ancestors 'self'",
                ),
            ],
            h,
        )
            .into_response(),
        _ => not_found(),
    }
}
/// "Preview as": which version a visitor gets, why, and the page.
async fn resolve(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/resolve",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            let page = P::get_page(&lp, &m.company_id, &id).await?;
            let g = |k: &str| {
                qget(q.as_deref(), k)
                    .map(|v| P::js_slice(&v, 80))
                    .filter(|v| !v.is_empty())
            };
            let mut visitor = json!({});
            for (k, name) in [
                ("industry", "industry"),
                ("title", "title"),
                ("country", "country"),
            ] {
                if let Some(v) = g(k) {
                    visitor[name] = json!(v);
                }
            }
            let size = qget(q.as_deref(), "size")
                .map(|s| P::js_number(&json!(s)))
                .filter(|n| *n != 0.0 && !n.is_nan());
            if let Some(n) = size {
                visitor["size"] = base::jnum(n);
            }
            let mut utm = json!({});
            if let Some(v) = g("utm_source") {
                utm["source"] = json!(v);
            }
            if let Some(v) = g("utm_campaign") {
                utm["campaign"] = json!(v);
            }
            visitor["utm"] = utm;
            let o = serve::HtmlOpts {
                preview: true,
                form_action: "#".into(),
                account_id: g("account"),
                version: g("version"),
                visitor,
                ..Default::default()
            };
            let (html, r) = serve::resolved_html(&lp, &m.company_id, &page, &o)
                .await?
                .unwrap_or_default();
            let mut out = serde_json::Map::new();
            for k in [
                "versionId",
                "kind",
                "why",
                "holdout",
                "audienceId",
                "changed",
                "hidden",
            ] {
                if !r[k].is_null() {
                    out.insert(k.into(), r[k].clone());
                }
            }
            out.insert("html".into(), json!(html));
            Ok(Value::Object(out))
        },
    )
    .await
}
/// Results per version: `{ page, brand, results }`.
async fn results_route(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/pages/[id]/results", &method, &headers, &body, Need::View, MAX, |m, _| async move {
        let co = m.company_id.as_str();
        let page = P::get_page(&lp, co, &id).await?;
        let brand = serve::brand_of(&lp, co).await;
        let res = results::page_results(&lp, co, &page, results::range_of(qget(q.as_deref(), "range").as_deref()), false).await?;
        let mut p = json!({ "id": page["id"], "name": page["name"], "status": page["status"], "sections": page["sections"], "parts": page["parts"],
            "versions": if page["versions"].is_null() { json!([]) } else { page["versions"].clone() } });
        if !page["holdout"].is_null() {
            p["holdout"] = page["holdout"].clone();
        }
        if !page["seo"].is_null() {
            p["seo"] = page["seo"].clone();
        }
        Ok(json!({ "page": p, "brand": brand, "results": res }))
    })
    .await
}
async fn mark(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/mark",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move { site::mark_url(&lp, &m.company_id, &id).await },
    )
    .await
}
