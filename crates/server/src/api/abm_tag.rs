//! ABM's website tag and personalized pages (Node `app/api/abm/{tag,tag/*,collect,p,p/miss,pages,pages/[id]}` on
//! `pipeline/abm/{tag,tag-loader,pages}.ts` and the site-marks part of `pipeline/abm-lp/site.ts`).
//! Signed-in routes answer with their own Node words ("Couldn't load that. Try again." and so on); the public ones
//! (loader, beacon, swaps, editor, marks, miss) answer cross-origin as Node does and never show a session.

use super::Api;
use super::abm::guard;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use gtm_areas::abm::{Error, pages, tag, tag_loader, tag_marks};
use gtm_areas::toolkit::js;
use gtm_auth::member::Access;
use serde_json::{Value, json};

const TEMPLATE: &str = include_str!("../../../../gtm-template/template.tpl");

fn with(status: u16, body: Option<Value>, headers: Vec<(&'static str, String)>) -> Response {
    let mut r = match body {
        Some(b) => Json(b).into_response(),
        None => ().into_response(),
    };
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);
    for (k, v) in headers {
        if let Ok(v) = v.parse() {
            r.headers_mut().append(k, v);
        }
    }
    r
}
fn err(status: u16, msg: &str) -> Response {
    with(status, Some(json!({ "error": msg })), vec![])
}
/// `new URL(req.url).searchParams.get(name)`.
fn qp(uri: &Uri, name: &str) -> Option<String> {
    url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}
fn header<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}
/// `JSON.parse((await req.text()).slice(0, n))`.
fn parse(b: &Bytes, n: usize) -> Option<Value> {
    serde_json::from_str(&js::slice(&String::from_utf8_lossy(b), n)).ok()
}
/// A pipeline error: its own status and words, else the route's calm 503 words.
fn fail(e: Error, calm: &str) -> Response {
    match e {
        Error::Say(s, m, _) => err(s, &m),
        e => {
            eprintln!("abm tag route: {e}");
            err(503, calm)
        }
    }
}
macro_rules! member {
    ($api:expr, $headers:expr, $level:expr) => {
        match guard(&$api, &$headers, $level).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}

// ---- the tag (signed in) --------------------------------------------------------------------------------------------
fn snippet(o: &str, key: &str) -> String {
    format!(
        "<script>window.gtme=window.gtme||function(){{(window.gtmeq=window.gtmeq||[]).push([].slice.call(arguments))}};</script>\n<script async src=\"{o}/api/abm/tag/js?k={key}\"></script>"
    )
}
async fn view(api: &Api, company: &str) -> Result<Value, Error> {
    let io = &api.abm_tag;
    let t = tag::get_tag(&io.db, company).await?;
    let o = &io.app_origin;
    Ok(json!({
        "tag": t.to_json(), "stats": tag::tag_stats(&io.db, company).await?,
        "loaderUrl": format!("{o}/api/abm/tag/js?k={}", t.key), "snippet": snippet(o, &t.key),
    }))
}
/// GET /api/abm/tag
pub async fn tag_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match view(&api, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("abm tag: {e}");
            err(503, "Couldn't load that. Try again.")
        }
    }
}
/// POST /api/abm/tag { domains?, consent?, personalize? }
pub async fn tag_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let Some(body) = parse(&b, 5000) else {
        return err(400, "Bad request");
    };
    let r = async {
        match tag::save_tag(&api.abm_tag.db, &m.company_id, &body).await? {
            Err(e) => Ok(err(400, &e)),
            Ok(_) => Ok(Json(view(&api, &m.company_id).await?).into_response()),
        }
    };
    r.await.unwrap_or_else(|e: Error| {
        eprintln!("abm tag save: {e}");
        err(503, "Couldn't save that. Try again.")
    })
}
/// POST /api/abm/tag/check { url }
pub async fn tag_check(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let Some(body) = parse(&b, 2000) else {
        return err(400, "Bad request");
    };
    let url = js::slice(
        &if body["url"].is_null() {
            String::new()
        } else {
            js::string(&body["url"])
        },
        300,
    );
    match tag::check_install(&api.abm_tag, &m.company_id, &m.user.id, &url).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e, "Couldn't check right now. Try again in a minute."),
    }
}
/// URLSearchParams.set(name, value) on a parsed address: the first one replaced in place, others dropped.
fn set_param(u: &mut url::Url, name: &str, value: &str) {
    let mut pairs: Vec<(String, String)> = u.query_pairs().into_owned().collect();
    match pairs.iter().position(|(k, _)| k == name) {
        Some(i) => {
            pairs[i].1 = value.to_owned();
            let mut n = 0;
            pairs.retain(|(k, _)| {
                if k == name {
                    n += 1;
                    n == 1
                } else {
                    true
                }
            });
        }
        None => pairs.push((name.to_owned(), value.to_owned())),
    }
    let q = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();
    u.set_query(Some(&q));
}
/// POST /api/abm/tag/links { accountId, url? } → { token, link }; { accountId, revoke: true } → { revoked }.
pub async fn tag_links(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let Some(body) = parse(&b, 2000) else {
        return err(400, "Bad request");
    };
    let account = js::slice(
        &if body["accountId"].is_null() {
            String::new()
        } else {
            js::string(&body["accountId"])
        },
        80,
    );
    let io = &api.abm_tag;
    let r = async {
        if tag::account(&io.db, &m.company_id, &account)
            .await?
            .is_none()
        {
            return Ok(err(404, "That account isn't in your list"));
        }
        if js::truthy(&body["revoke"]) {
            let n = tag::revoke_tokens(&io.db, &m.company_id, &account).await?;
            // Served pages carry a token map: rebuild them so the old link stops at once (Node revokeTokens).
            if n > 0
                && let Err(e) =
                    gtm_areas::abm_lp::snapshot::recompile_company(&api.lp, &m.company_id).await
            {
                eprintln!("lp snapshot: {}", e.message);
            }
            return Ok(Json(json!({ "revoked": n })).into_response());
        }
        let token = tag::token_for(io, &m.company_id, &account).await?;
        let mut link = String::new();
        if js::truthy(&body["url"]) {
            let s = js::string(&body["url"]);
            let full = if s.starts_with("http://") || s.starts_with("https://") {
                s
            } else {
                format!("https://{s}")
            };
            if let Ok(mut u) = url::Url::parse(&full) {
                set_param(&mut u, "a", &token);
                link = u.to_string();
            }
        }
        Ok(Json(json!({ "token": token, "link": link })).into_response())
    };
    r.await.unwrap_or_else(|e: Error| {
        eprintln!("abm tag links: {e}");
        err(503, "Couldn't do that. Try again.")
    })
}
/// GET /api/abm/tag/template: the GTM Community Template with this app's address.
pub async fn tag_template(State(api): State<Api>, headers: HeaderMap) -> Response {
    member!(api, headers, Access::View);
    let raw = std::env::var("APP_URL")
        .ok()
        .or_else(|| std::env::var("NEXT_PUBLIC_APP_URL").ok())
        .unwrap_or_default();
    let origin = url::Url::parse(&raw)
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_default();
    let tpl = if origin.is_empty() {
        TEMPLATE.to_owned()
    } else {
        TEMPLATE.replace("https://app.your-domain.example", &origin)
    };
    let mut r = tpl.into_response();
    let h = r.headers_mut();
    h.insert(
        "content-type",
        "text/plain; charset=utf-8".parse().expect("h"),
    );
    h.insert(
        "content-disposition",
        "attachment; filename=\"gtm-engineers-abm.tpl\""
            .parse()
            .expect("h"),
    );
    r
}

// ---- public: loader, editor, beacon -------------------------------------------------------------------------------------
fn js_response(body: String, cache: &str) -> Response {
    let mut r = body.into_response();
    let h = r.headers_mut();
    h.insert(
        "content-type",
        "application/javascript; charset=utf-8".parse().expect("h"),
    );
    h.insert("cache-control", cache.parse().expect("h"));
    r
}
/// GET /api/abm/tag/js?k=<key>: the loader with the key's config inlined. Cached 5 minutes.
pub async fn tag_js(State(api): State<Api>, uri: Uri) -> Response {
    let k = js::slice(&qp(&uri, "k").unwrap_or_default(), 60);
    let io = &api.abm_tag;
    let r: Result<String, Error> = async {
        let Some(t) = tag::tag_by_key(&io.db, &k).await? else {
            return Ok(tag_loader::LOADER_NOOP.to_owned());
        };
        let m = if t.personalize { tag_marks::site_marks(&io.db, &t.company).await } else { vec![] };
        let p = t.personalize && (!m.is_empty() || pages::any_live(&io.db, &t.company).await?);
        let mut cfg = json!({ "k": t.key, "o": io.app_origin, "p": p, "w": t.consent == "everywhere", "t": 400 });
        if !m.is_empty() {
            cfg["m"] = json!(m);
        }
        Ok(tag_loader::loader_for(&cfg))
    }
    .await;
    let (body, cache) = match r {
        Ok(b) => (b, "public, max-age=300"),
        Err(_) => (tag_loader::LOADER_NOOP.to_owned(), "no-store"),
    };
    let mut res = js_response(body, cache);
    let h = res.headers_mut();
    h.insert("x-content-type-options", "nosniff".parse().expect("h"));
    h.insert("access-control-allow-origin", "*".parse().expect("h"));
    res
}
/// GET /api/abm/tag/editor?t=<signed token>: the click-to-mark editor, or a comment when the link expired.
pub async fn tag_editor(State(api): State<Api>, uri: Uri) -> Response {
    let t = js::slice(&qp(&uri, "t").unwrap_or_default(), 400);
    let io = &api.abm_tag;
    let ok = tag_loader::read_edit_token(&io.secret, &t, chrono::Utc::now().timestamp_millis())
        .is_some();
    let body = if ok {
        tag_loader::editor_for(&json!({ "o": io.app_origin, "t": t }))
    } else {
        tag_loader::EDITOR_EXPIRED.to_owned()
    };
    js_response(body, "no-store")
}

/// OPTIONS /api/abm/collect
pub async fn collect_options(State(api): State<Api>, headers: HeaderMap, uri: Uri) -> Response {
    let origin = header(&headers, "origin").filter(|o| !o.is_empty());
    let k = qp(&uri, "k").unwrap_or_default();
    if let Some(o) = origin
        && !k.is_empty()
        && let Ok(Some(t)) = tag::tag_by_key(&api.abm_tag.db, &k).await
        && tag::origin_allowed(&t.domains, Some(o))
    {
        return with(204, None, tag::cors_for(o, "POST, OPTIONS"));
    }
    with(204, None, vec![])
}
fn region(headers: &HeaderMap) -> &'static str {
    tag::region_of(|k| header(headers, k).map(str::to_owned))
}
/// POST /api/abm/collect: one beacon per page view.
pub async fn collect(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let len = header(&headers, "content-length").map_or(0., |v| js::to_number(&json!(v)));
    if len > 4000. {
        return with(413, None, vec![]);
    }
    let body = String::from_utf8_lossy(&b);
    let req = tag::BeaconReq {
        origin: header(&headers, "origin"),
        body: &body,
        user_agent: header(&headers, "user-agent"),
        region: region(&headers),
        ip: tag::client_ip(&super::routes_more::client_ip(&headers)),
    };
    match tag::collect(&api.abm_tag, req).await {
        Ok(o) => with(o.status, None, o.headers),
        Err(e) => {
            eprintln!("abm collect {e}");
            with(503, None, vec![])
        }
    }
}

// ---- public: swaps, misses, marks -------------------------------------------------------------------------------------
/// OPTIONS /api/abm/p
pub async fn p_options(headers: HeaderMap) -> Response {
    let h = match header(&headers, "origin") {
        Some(o) => vec![
            ("Access-Control-Allow-Origin", o.to_owned()),
            ("Access-Control-Allow-Methods", "GET, OPTIONS".to_owned()),
            ("Vary", "Origin".to_owned()),
        ],
        None => vec![],
    };
    with(204, None, h)
}
/// GET /api/abm/p?k=&a=&path=: the live swaps for a visitor's account, plus marked parts on their own pages.
pub async fn p_get(State(api): State<Api>, headers: HeaderMap, uri: Uri) -> Response {
    let k = js::slice(&qp(&uri, "k").unwrap_or_default(), 60);
    let a = js::slice(&qp(&uri, "a").unwrap_or_default(), 90);
    let path = js::slice(&qp(&uri, "path").unwrap_or_else(|| "/".into()), 300);
    let origin = header(&headers, "origin");
    let ip = tag::client_ip(&super::routes_more::client_ip(&headers));
    let io = &api.abm_tag;
    let r = async {
        let (r, m) = tokio::join!(
            async {
                if a.is_empty() {
                    Ok(None)
                } else {
                    pages::serve_swaps(io, &k, &a, &path, origin)
                        .await
                        .map(Some)
                }
            },
            tag_marks::mark_swaps(
                io,
                &k,
                (!a.is_empty()).then_some(a.as_str()),
                &path,
                origin,
                &ip
            )
        );
        let (r, m) = (r?, m?);
        if m.0 != 200 {
            return Ok::<_, Error>(with(m.0, Some(m.1), m.2));
        }
        let ok = r.as_ref().filter(|r| r.0 == 200);
        let mut body = ok.map_or_else(|| json!({ "swaps": null }), |r| r.1.clone());
        for (key, v) in m.1.as_object().cloned().unwrap_or_default() {
            body[key] = v;
        }
        let no_marks = m.1["marks"].as_array().is_none_or(Vec::is_empty);
        let h = match ok {
            Some(r) if !a.is_empty() && no_marks => r.2.clone(),
            _ => m.2,
        };
        Ok(with(200, Some(body), h))
    };
    r.await.unwrap_or_else(|e| {
        eprintln!("abm p {e}");
        with(503, Some(json!({ "swaps": null })), vec![])
    })
}
/// POST /api/abm/p/miss: the tag couldn't find marked parts on a page. No reply body.
pub async fn p_miss(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let origin = header(&headers, "origin");
    if let Some(b) = parse(&b, 2000) {
        let ids: Vec<String> = b["ids"]
            .as_array()
            .map(|a| {
                a.iter()
                    .take(30)
                    .map(|x| js::slice(&js::string(x), 40))
                    .collect()
            })
            .unwrap_or_default();
        if !ids.is_empty() {
            let str_of = |v: &Value, n: usize| {
                js::slice(
                    &if v.is_null() {
                        String::new()
                    } else {
                        js::string(v)
                    },
                    n,
                )
            };
            let _ = tag_marks::report_miss(
                &api.abm_tag,
                &str_of(&b["k"], 60),
                origin,
                &str_of(&b["pg"], 40),
                &ids,
            )
            .await;
        }
    }
    with(
        204,
        None,
        vec![(
            "Access-Control-Allow-Origin",
            origin.unwrap_or("*").to_owned(),
        )],
    )
}

fn marks_cors(origin: Option<&str>) -> Vec<(&'static str, String)> {
    match origin {
        Some(o) => vec![
            ("Access-Control-Allow-Origin", o.to_owned()),
            (
                "Access-Control-Allow-Methods",
                "GET, POST, DELETE, OPTIONS".to_owned(),
            ),
            ("Access-Control-Allow-Headers", "content-type".to_owned()),
            ("Vary", "Origin".to_owned()),
        ],
        None => vec![],
    }
}
fn marks_done(origin: Option<&str>, r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => with(200, Some(v), marks_cors(origin)),
        Err(Error::Say(s, m, _)) => with(s, Some(json!({ "error": m })), marks_cors(origin)),
        Err(e) => {
            eprintln!("abm marks {e}");
            with(
                503,
                Some(json!({ "error": "That didn't work" })),
                marks_cors(origin),
            )
        }
    }
}
fn token(uri: &Uri) -> String {
    js::slice(&qp(uri, "t").unwrap_or_default(), 400)
}
/// OPTIONS /api/abm/tag/marks
pub async fn marks_options(headers: HeaderMap) -> Response {
    with(204, None, marks_cors(header(&headers, "origin")))
}
/// GET /api/abm/tag/marks?t=
pub async fn marks_get(State(api): State<Api>, headers: HeaderMap, uri: Uri) -> Response {
    let origin = header(&headers, "origin");
    marks_done(
        origin,
        tag_marks::list_marks(&api.abm_tag, &token(&uri)).await,
    )
}
/// POST /api/abm/tag/marks?t= { sel, fp, kind, label }
pub async fn marks_post(
    State(api): State<Api>,
    headers: HeaderMap,
    uri: Uri,
    b: Bytes,
) -> Response {
    let origin = header(&headers, "origin");
    let r = match parse(&b, 4000) {
        None => Err(Error::Say(400, "Bad request".into(), String::new())),
        Some(body) => tag_marks::add_mark(&api.abm_tag, &token(&uri), origin, &body).await,
    };
    marks_done(origin, r)
}
/// DELETE /api/abm/tag/marks?t=&id=
pub async fn marks_delete(State(api): State<Api>, headers: HeaderMap, uri: Uri) -> Response {
    let origin = header(&headers, "origin");
    let id = js::slice(&qp(&uri, "id").unwrap_or_default(), 40);
    marks_done(
        origin,
        tag_marks::remove_mark(&api.abm_tag, &token(&uri), origin, &id).await,
    )
}

// ---- personalized pages (signed in) -----------------------------------------------------------------------------------
/// GET /api/abm/pages: versions and what you can make one for.
pub async fn pages_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match pages::list_versions(&api.abm_tag.db, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("abm pages: {e}");
            err(503, "Couldn't load that. Try again.")
        }
    }
}
/// POST /api/abm/pages { scope, value, path }: a new version, drafted on the company's AI in the background.
pub async fn pages_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let Some(body) = parse(&b, 5000) else {
        return err(400, "Bad request");
    };
    match pages::create_version(&api.abm_tag.db, &m.company_id, &body).await {
        Ok(v) => {
            pages::spawn_draft(
                &api.abm_tag,
                &m.company_id,
                &m.user.id,
                v["id"].as_str().unwrap_or(""),
            );
            Json(v).into_response()
        }
        Err(e) => fail(e, "Couldn't start that. Try again."),
    }
}
/// GET /api/abm/pages/{id}: who saw it.
pub async fn page_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    match pages::version_visits(&api.abm_tag.db, &m.company_id, &js::slice(&id, 40)).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e, "Couldn't load that. Try again."),
    }
}
/// POST /api/abm/pages/{id} { action: edit | approve | pause | resume | redraft, ... }
pub async fn page_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let body = parse(&b, 10_000);
    let action = body
        .as_ref()
        .map(|b| {
            if b["action"].is_null() {
                String::new()
            } else {
                js::string(&b["action"])
            }
        })
        .unwrap_or_default();
    let m = member!(
        api,
        headers,
        if action == "approve" {
            Access::Approve
        } else {
            Access::Edit
        }
    );
    let Some(body) = body.filter(|b| !b.is_null()) else {
        return err(400, "Bad request");
    };
    let id = js::slice(&id, 40);
    let (io, co) = (&api.abm_tag, m.company_id.as_str());
    let r = match action.as_str() {
        "edit" => pages::edit_version(&io.db, co, &id, &body).await,
        "approve" => pages::approve_version(&io.db, co, &m.user.email, &id).await,
        "pause" | "resume" => pages::set_paused(&io.db, co, &id, action == "pause").await,
        "redraft" => match pages::redraft(&io.db, co, &id).await {
            Ok((v, started)) => {
                if started {
                    pages::spawn_draft(io, co, &m.user.id, &id);
                }
                Ok(v)
            }
            Err(e) => Err(e),
        },
        _ => return err(400, "Unknown action"),
    };
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e, "Couldn't do that. Try again."),
    }
}
/// DELETE /api/abm/pages/{id}
pub async fn page_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    match pages::delete_version(&api.abm_tag.db, &m.company_id, &js::slice(&id, 40)).await {
        Ok(()) => with(204, None, vec![]),
        Err(e) => {
            eprintln!("abm page delete: {e}");
            err(503, "Couldn't delete that. Try again.")
        }
    }
}

/// Mount each route as routes.csv switches it (or all of them).
pub fn mount(mut r: axum::Router<Api>, on: &[&str], every: bool) -> axum::Router<Api> {
    use axum::routing::{get, post};
    let s = |p: &str| every || on.contains(&p);
    if s("/api/abm/tag") {
        r = r.route("/api/abm/tag", get(tag_get).post(tag_post));
    }
    if s("/api/abm/tag/check") {
        r = r.route("/api/abm/tag/check", post(tag_check));
    }
    if s("/api/abm/tag/editor") {
        r = r.route("/api/abm/tag/editor", get(tag_editor));
    }
    if s("/api/abm/tag/js") {
        r = r.route("/api/abm/tag/js", get(tag_js));
    }
    if s("/api/abm/tag/links") {
        r = r.route("/api/abm/tag/links", post(tag_links));
    }
    if s("/api/abm/tag/marks") {
        r = r.route(
            "/api/abm/tag/marks",
            get(marks_get)
                .post(marks_post)
                .delete(marks_delete)
                .options(marks_options),
        );
    }
    if s("/api/abm/tag/template") {
        r = r.route("/api/abm/tag/template", get(tag_template));
    }
    if s("/api/abm/collect") {
        r = r.route("/api/abm/collect", post(collect).options(collect_options));
    }
    if s("/api/abm/p") {
        r = r.route("/api/abm/p", get(p_get).options(p_options));
    }
    if s("/api/abm/p/miss") {
        r = r.route("/api/abm/p/miss", post(p_miss));
    }
    if s("/api/abm/pages") {
        r = r.route("/api/abm/pages", get(pages_get).post(pages_post));
    }
    if s("/api/abm/pages/[id]") {
        r = r.route(
            "/api/abm/pages/{id}",
            get(page_get).post(page_post).delete(page_delete),
        );
    }
    r
}
