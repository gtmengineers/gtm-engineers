//! The Connections screens' routes and the teammate LinkedIn invite: Node
//! `app/api/connections/{route,crm,bing,search-console,linkedin/people,nango,nango/webhook}` and
//! `app/api/connect/linkedin/[token]{,/done}`. The work is in `gtm_areas::connections`; statuses come from our
//! database plus Composio (never Nango). Customers never see Composio's name.
//! Nango is gone (plan item 6): rows Nango made read as "expired" (the screen offers Reconnect), the old Nango connect
//! route starts the same Composio sign-in as the CRM route, and the Nango webhook accepts nothing (as Node with no
//! Nango secret: 401 "Bad signature").

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::connections::{Conns, Fail, crm, linkedin as li, pasted, who};
use gtm_areas::search::{bing, gsc};
use gtm_auth::member::{Access, Member, Role};
use serde_json::{Value, json};
use std::collections::HashMap;

fn conns(api: &Api) -> Conns {
    Conns::new(api.db.clone(), &api.composio_base, &api.app_url)
}
fn send(status: u16, body: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        Json(body),
    )
        .into_response()
}
/// Node rethrows anything that isn't a sign-in error: a plain 500.
fn oops(what: &str, e: impl std::fmt::Debug) -> Response {
    eprintln!("{what}: {e:?}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error")
}
/// `await req.json().catch(() => ({}))`.
fn body_of(b: &Bytes) -> Value {
    serde_json::from_slice::<Value>(b)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}
async fn member(
    api: &Api,
    headers: &HeaderMap,
    need: Option<(&str, Access)>,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    if let Some((agent, level)) = need {
        m.require(agent, level).map_err(|e| {
            let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
            (status, [("content-type", "application/json")], e.body()).into_response()
        })?;
    }
    Ok(m)
}
macro_rules! signed_in {
    ($api:expr, $headers:expr, $need:expr) => {
        match member(&$api, &$headers, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn env_all(names: &[&str]) -> bool {
    names
        .iter()
        .all(|n| std::env::var(n).is_ok_and(|v| !v.is_empty()))
}

/// abm_linkedin: status, ad account, who connected, when.
type AdsRow = (String, Option<String>, Option<String>, Option<String>);

/// GET /api/connections[?who=<tool>] → { ready, connections }.
pub async fn list_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, None);
    let c = conns(&api);
    let co = m.company_id.as_str();
    let ready = c.ready(co).await;
    let again = q.get("who").map(String::as_str).unwrap_or("");
    if ready {
        let _ = c.service().refresh(co).await;
        li::refresh_account(&c, co, again == "linkedin").await;
        li::refresh_people(&c, co, None, false).await;
        who::refresh_who(&c, co, false, None).await;
        if who::READERS.contains(&again) {
            who::refresh_who(&c, co, true, Some(&[again])).await;
        }
    }
    let mut rows = match c.service().status(co, false).await {
        Ok(r) => r,
        Err(e) => return oops("connections", e),
    };
    let who_rows: Vec<(String, Value)> = sqlx::query_as(
        "select tool_key, account_info from connections where company_id::text = $1 and tool_key <> 'linkedin' and account_info is not null",
    )
    .bind(co)
    .fetch_all(&api.db)
    .await
    .unwrap_or_default();
    let who_of: HashMap<String, Value> = who_rows
        .into_iter()
        .filter_map(|(k, v)| who::public_who(&v).map(|w| (k, w)))
        .collect();
    let has_li = rows.iter().any(|r| r["tool_key"] == "linkedin");
    let account = if has_li {
        li::public_info(li::founder_row(&c, co).await.ok().flatten().as_ref())
    } else {
        Value::Null
    };
    let many = li::public_linkedin(&c, co).await.ok();
    let people: Vec<Value> = many
        .as_ref()
        .and_then(|x| x["people"].as_array().cloned())
        .unwrap_or_default();
    let mates = people
        .iter()
        .any(|p| p["person"] != li::FOUNDER && p["status"] != "invited");
    let any_on = people.iter().any(|p| p["status"] == "active");
    if mates && !has_li {
        rows.push(
            json!({ "tool_key": "linkedin", "provider": "composio", "account_id": null,
                          "status": if any_on { "active" } else { "expired" }, "connected_by": "",
                          "connected_at": null, "last_checked_at": null, "last_error": null }),
        );
    }
    let mut out: Vec<Value> = vec![];
    for r in rows.iter().filter(|r| r["tool_key"] != "linkedin-ads") {
        let key = r["tool_key"].as_str().unwrap_or("");
        // Nango is gone: whatever it made needs connecting again.
        let status = if r["provider"] == "nango" {
            json!("expired")
        } else {
            r["status"].clone()
        };
        // Why it stopped, while it isn't on.
        let why = if status == "active" {
            Value::Null
        } else {
            r["last_error"].clone()
        };
        let mut o = json!({ "key": key, "status": status, "by": r["connected_by"], "at": r["connected_at"], "checked": r["last_checked_at"], "error": why });
        if key == "linkedin" {
            if !account.is_null() {
                o["account"] = account.clone();
            }
            if many.is_some() {
                o["people"] = Value::Array(
                    people
                        .iter()
                        .filter(|p| p["status"] != "invited")
                        .map(|p| json!({ "person": p["person"], "name": p["name"], "photo": p["photo"], "url": p["url"],
                                         "pages": p["pages"].as_array().map_or(0, Vec::len), "status": p["status"] }))
                        .collect(),
                );
                if any_on {
                    o["status"] = json!("active");
                }
            }
        } else if let Some(w) = who_of.get(key).filter(|_| status == "active") {
            o["account"] = w.clone();
        }
        out.push(o);
    }
    // LinkedIn Ads is our own app, kept in abm_linkedin: connected once an ad account is picked.
    let ads: Option<AdsRow> = sqlx::query_as(&format!(
        "select status, ad_account_id, connected_by, {} from abm_linkedin where company_id = $1",
        gtm_areas::abm_linkedin::util::iso_sql("connected_at")
    ))
    .bind(co)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    if let Some((status, ad, by, at)) = ads.filter(|a| a.0 != "off") {
        let st = if status == "reconnect" {
            "expired"
        } else if ad.is_some() {
            "active"
        } else {
            "initiated"
        };
        out.push(json!({ "key": "linkedin-ads", "status": st, "by": by.unwrap_or_default(), "at": at, "checked": at }));
    }
    // The app's `configured()`: a shared key, or each company's own (the default).
    let configured = (std::env::var("COMPOSIO_SHARED").as_deref() == Ok("yes")
        && env_all(&["COMPOSIO_API_KEY"]))
        || std::env::var("COMPOSIO_PER_COMPANY").as_deref() != Ok("no");
    Json(json!({ "ready": configured, "connections": out })).into_response()
}

/// POST /api/connections { tool: "linkedin", postAs } → who posts.
pub async fn list_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, None);
    let b = body_of(&body);
    let (Some("linkedin"), Some(urn)) = (b["tool"].as_str(), b["postAs"].as_str()) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let c = conns(&api);
    let co = m.company_id.as_str();
    match li::set_post_as(&c, co, urn).await {
        Ok(true) => {}
        Ok(false) => {
            return error(
                StatusCode::CONFLICT,
                "That isn't you or one of your pages · reconnect LinkedIn",
            );
        }
        Err(e) => return oops("post as", e),
    }
    let account = li::public_info(li::founder_row(&c, co).await.ok().flatten().as_ref());
    match li::public_linkedin(&c, co).await {
        Ok(Value::Object(rest)) => {
            let mut o = serde_json::Map::new();
            o.insert("ok".into(), json!(true));
            o.insert("account".into(), account);
            o.extend(rest);
            Json(Value::Object(o)).into_response()
        }
        Ok(_) => oops("post as", "no people"),
        Err(e) => oops("post as", e),
    }
}

/// GET /api/connections/crm[?waiting=1] → { ready, crms }.
pub async fn crm_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, None);
    let waiting = q.get("waiting").is_some_and(|v| !v.is_empty());
    match crm::get(&conns(&api), &m.company_id, waiting).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops("crm", e),
    }
}

/// POST /api/connections/crm { source, action }. Owners and admins only.
pub async fn crm_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, None);
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change connections",
        );
    }
    let b = body_of(&body);
    let source = b["source"].as_str().unwrap_or("");
    if source.is_empty() || crm::tool_for(source).is_none() {
        return error(StatusCode::BAD_REQUEST, "Unknown tool");
    }
    let action = b["action"].as_str().unwrap_or("");
    match crm::post(&conns(&api), &m.company_id, &m.user.id, source, action).await {
        Ok((s, v)) => send(s, v),
        Err(e) => oops("crm", e),
    }
}

/// POST /api/connections/nango { source } → { url }: Nango is gone, so this starts the same Composio sign-in as the CRM
/// route's Connect (old screens keep working). Owners and admins only.
pub async fn nango_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, None);
    if m.role == Role::Member {
        return error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can connect tools",
        );
    }
    let b = body_of(&body);
    let source = b["source"].as_str().unwrap_or("");
    if source.is_empty() || crm::tool_for(source).is_none() {
        return error(StatusCode::BAD_REQUEST, "Unknown tool");
    }
    match crm::post(&conns(&api), &m.company_id, &m.user.id, source, "connect").await {
        Ok((s, v)) => send(s, v),
        Err(e) => oops("nango", e),
    }
}

/// POST /api/connections/nango/webhook: nothing is accepted any more (Node without a Nango secret).
pub async fn nango_webhook(raw: Bytes) -> Response {
    if raw.len() > 256_000 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            [("content-type", "text/plain;charset=UTF-8")],
            "Too large",
        )
            .into_response();
    }
    (
        StatusCode::UNAUTHORIZED,
        [("content-type", "text/plain;charset=UTF-8")],
        "Bad signature",
    )
        .into_response()
}

fn clean(d: &str) -> String {
    let d = d.to_lowercase();
    let d = d
        .strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(&d);
    let d = d.strip_prefix("www.").unwrap_or(d);
    d.split('/').next().unwrap_or("").to_owned()
}

/// GET /api/connections/bing?domain=… → { connected, sites, chosen, auto }.
pub async fn bing_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::View)));
    let s = &api.search;
    let co = m.company_id.as_str();
    let domain = clean(q.get("domain").map_or("", String::as_str));
    let Some(key) = bing::bing_key(s, co).await else {
        return Json(json!({ "connected": false, "sites": [], "chosen": null, "auto": null }))
            .into_response();
    };
    match bing::user_sites(s, &key).await {
        Ok(sites) => {
            let chosen = pasted::chosen(s, co, bing::TOOL)
                .await
                .filter(|c| sites.iter().any(|x| &x.url == c));
            let auto = if domain.is_empty() {
                None
            } else {
                bing::pick_bing_site(&sites, &domain, None).map(|x| x.url)
            };
            Json(json!({ "connected": true, "sites": pasted::sites_json(&sites), "chosen": chosen, "auto": auto }))
                .into_response()
        }
        Err(e) => send(
            502,
            json!({ "connected": true, "sites": [], "chosen": null, "auto": null, "error": e.message }),
        ),
    }
}

fn bing_fail(e: bing::BingError) -> Response {
    if e.code.is_empty() {
        return send(502, json!({ "error": e.message }));
    }
    send(
        if e.code == "bad_key" { 400 } else { 502 },
        json!({ "error": e.message, "code": e.code }),
    )
}

/// POST /api/connections/bing { key } | { site } | { disconnect: true }.
pub async fn bing_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::Approve)));
    let s = &api.search;
    let co = m.company_id.as_str();
    let b = body_of(&body);
    if gtm_areas::toolkit::js::truthy(&b["disconnect"]) {
        if m.role == Role::Member {
            return error(
                StatusCode::FORBIDDEN,
                "Only owners and admins can disconnect tools",
            );
        }
        return match pasted::disconnect_bing(s, co).await {
            Ok(()) => Json(json!({ "ok": true })).into_response(),
            Err(e) => {
                eprintln!("bing connect: {e}");
                send(
                    502,
                    json!({ "error": "Couldn't connect Bing. Try again in a minute." }),
                )
            }
        };
    }
    if let Some(key) = b["key"].as_str() {
        return match pasted::connect_bing(s, co, key, &m.user.id).await {
            Ok((sites, label)) => {
                Json(json!({ "ok": true, "label": label, "sites": sites.len() })).into_response()
            }
            Err(e) => bing_fail(e),
        };
    }
    if let Some(raw) = b.get("site") {
        let Some(key) = bing::bing_key(s, co).await else {
            return error(StatusCode::CONFLICT, "Connect Bing Webmaster Tools first");
        };
        let site = (!raw.is_null()).then(|| gtm_areas::toolkit::js::string(raw));
        if let Some(want) = site.as_deref().filter(|x| !x.is_empty()) {
            match bing::user_sites(s, &key).await {
                Ok(list) if list.iter().any(|x| x.url == want) => {}
                Ok(_) => {
                    return error(
                        StatusCode::BAD_REQUEST,
                        "That site isn't in your Bing Webmaster Tools",
                    );
                }
                Err(e) => return bing_fail(e),
            }
        }
        return match pasted::choose(s, co, bing::TOOL, site.as_deref()).await {
            Ok(()) => Json(json!({ "ok": true, "chosen": site })).into_response(),
            Err(e) => {
                eprintln!("bing connect: {e}");
                send(
                    502,
                    json!({ "error": "Couldn't connect Bing. Try again in a minute." }),
                )
            }
        };
    }
    error(StatusCode::BAD_REQUEST, "Bad request")
}

/// GET /api/connections/search-console?domain=… → { sites, chosen, auto }.
pub async fn gsc_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::View)));
    let s = &api.search;
    let co = m.company_id.as_str();
    let domain = clean(q.get("domain").map_or("", String::as_str));
    match gsc::sites(s, co).await {
        Ok(list) => {
            let chosen = pasted::chosen(s, co, "search-console")
                .await
                .filter(|c| list.iter().any(|x| &x.site_url == c));
            let auto = if domain.is_empty() {
                None
            } else {
                gsc::pick_site(&list, &domain, None).map(|x| x.site_url)
            };
            Json(json!({ "sites": list, "chosen": chosen, "auto": auto })).into_response()
        }
        Err(e) => send(502, json!({ "error": e.message })),
    }
}

/// POST /api/connections/search-console { site } (null = automatic).
pub async fn gsc_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    static OK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^(sc-domain:[a-z0-9.-]+|https?://\S+)$").expect("re")
    });
    let m = signed_in!(api, headers, Some(("search", Access::Approve)));
    let s = &api.search;
    let co = m.company_id.as_str();
    let b = serde_json::from_slice::<Value>(&body).unwrap_or_else(|_| json!({}));
    let site = match b.get("site") {
        Some(Value::Null) => None,
        Some(v) => Some(gtm_areas::toolkit::js::string(v)),
        None => Some(String::new()),
    };
    if let Some(x) = &site
        && !OK.is_match(x)
    {
        return error(StatusCode::BAD_REQUEST, "Pick a property from the list");
    }
    if let Some(x) = &site {
        let list = gsc::sites(s, co).await.unwrap_or_default();
        if !list.iter().any(|p| &p.site_url == x) {
            return error(
                StatusCode::BAD_REQUEST,
                "That property isn't in your Search Console",
            );
        }
    }
    match pasted::choose(s, co, "search-console", site.as_deref()).await {
        Ok(()) => Json(json!({ "ok": true, "chosen": site })).into_response(),
        Err(e) => oops("search console", e),
    }
}

fn li_fail(f: &Fail) -> Response {
    if f.code == "refused" {
        send(
            502,
            json!({ "error": "Couldn't do that · try again", "code": f.code }),
        )
    } else {
        send(409, json!({ "error": f.message, "code": f.code }))
    }
}

/// GET /api/connections/linkedin/people → { people, authors, postAs, invites }.
pub async fn people_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, None);
    let c = conns(&api);
    li::refresh_people(&c, &m.company_id, None, false).await;
    match li::public_linkedin(&c, &m.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops("linkedin people", e),
    }
}

/// POST /api/connections/linkedin/people { action: invite | revoke | remove | reconnect, person, name, id }.
pub async fn people_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Some(("social", Access::Edit)));
    let c = conns(&api);
    let co = m.company_id.as_str();
    let b = body_of(&body);
    let by = if m.user.name.is_empty() {
        m.user.email.clone()
    } else {
        m.user.name.clone()
    };
    let action = b["action"].as_str().unwrap_or("");
    if action == "revoke"
        && let Some(id) = b["id"].as_str()
    {
        let id = gtm_areas::toolkit::js::slice(id, 40);
        return match li::revoke_invite(&c, co, &id).await {
            Ok(ok) => Json(json!({ "ok": ok })).into_response(),
            Err(e) => oops("linkedin revoke", e),
        };
    }
    let Some(person) = li::ok_person(&b["person"]) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    if action == "invite" || (action == "reconnect" && person != li::FOUNDER) {
        let name = match &b["name"] {
            Value::Null => String::new(),
            v => gtm_areas::toolkit::js::string(v),
        };
        return match li::create_invite(&c, co, person, &name, &by).await {
            Ok(v) => Json(v).into_response(),
            Err(f) => li_fail(&f),
        };
    }
    if action == "reconnect" {
        let back = format!("{}/api/connections/callback?tool=linkedin", c.app_url);
        return match li::start_person(&c, co, li::FOUNDER, "", &m.user.id, &back).await {
            Ok(url) => Json(json!({ "url": url })).into_response(),
            Err(f) => li_fail(&f),
        };
    }
    if action == "remove" {
        return match li::remove_person(&c, co, person).await {
            Ok(()) => Json(json!({ "ok": true })).into_response(),
            Err(f) => li_fail(&f),
        };
    }
    error(StatusCode::BAD_REQUEST, "Bad request")
}

/// GET /api/connect/linkedin/{token} (public, new for the screens move: Node's page read it on the server): what the
/// connect page shows. Errors read as an unknown link, as Node's page.
pub async fn invite_view(State(api): State<Api>, Path(token): Path<String>) -> Response {
    match li::invite_page_view(&conns(&api), &token).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("linkedin invite view: {e}");
            Json(json!({ "state": "missing" })).into_response()
        }
    }
}

/// POST /api/connect/linkedin/{token} (public): the person's LinkedIn sign-in link.
pub async fn invite_start(State(api): State<Api>, Path(token): Path<String>) -> Response {
    match li::start_from_invite(&conns(&api), &token).await {
        Ok(url) => Json(json!({ "url": url })).into_response(),
        Err(f) => {
            let msg = if f.message.contains("no longer works") || f.code != "refused" {
                f.message
            } else {
                "Couldn't start · try again".into()
            };
            send(409, json!({ "error": msg }))
        }
    }
}

/// GET /api/connect/linkedin/{token}/done (public): back from LinkedIn; read that person's state, then the page.
pub async fn invite_done(
    State(api): State<Api>,
    Path(token): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let safe = if li::ok_token(&token) {
        token.as_str()
    } else {
        "x"
    };
    if let Err(e) = li::finish_from_invite(&conns(&api), safe).await {
        eprintln!("linkedin invite done: {e}");
    }
    let failed = q.get("status").map(String::as_str) == Some("failed");
    let to = format!(
        "{}/connect/linkedin/{safe}{}",
        api.app_url,
        if failed { "?failed=1" } else { "" }
    );
    (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
}
