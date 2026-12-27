//! Google Ads routes (Node `app/api/connections/google-ads/*`, `app/api/ads/{overview,campaign,keyword-plan}`):
//! connect (our own Google OAuth app, sealed state cookie), pick ad accounts, disconnect; the live campaigns view; the
//! keyword plan (build, pick, group with the company's AI, edit, ads, pages, forecast, paused campaigns) and its Google
//! Ads Editor file.

use super::origin::{allowed_origin, refuse};
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::gads::plan::{GroupEdit, estimate_usd, known_place};
use gtm_areas::toolkit::js;
use gtm_auth::member::{Access, Member, Role};
use gtm_connections::google_ads::{GadsError, STATE_COOKIE, plain_google};
use serde_json::{Value, json};
use std::collections::HashMap;

const COOKIE_PATH: &str = "/api/connections/google-ads";

pub(crate) async fn member_on(
    api: &Api,
    headers: &HeaderMap,
    agent: &str,
    need: Access,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require(agent, need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}
fn status(n: u16) -> StatusCode {
    StatusCode::from_u16(n).unwrap_or(StatusCode::BAD_GATEWAY)
}

// ---- connection -------------------------------------------------------------------------------------------------

pub async fn conn_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    Json(api.gads.conn.status(&m.company_id, true).await).into_response()
}

pub async fn conn_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let r: Result<Value, GadsError> = async {
        // The company's own service account key file. Never logged or echoed back.
        if let Some(raw) = b["serviceAccount"].as_str() {
            if m.role == Role::Member {
                return Ok(json!({ "error": "Only owners and admins can connect tools", "_status": 403 }));
            }
            let v = api
                .gads
                .conn
                .connect_service_account(&m.company_id, &m.user.id, raw)
                .await?;
            let mut o = serde_json::Map::new();
            o.insert("ok".into(), json!(true));
            if let Value::Object(x) = v {
                o.extend(x);
            }
            return Ok(Value::Object(o));
        }
        if js::truthy(&b["disconnect"]) {
            if m.role == Role::Member {
                return Ok(json!({ "error": "Only owners and admins can disconnect tools", "_status": 403 }));
            }
            api.gads.conn.disconnect(&m.company_id).await?;
            return Ok(json!({ "ok": true }));
        }
        if let Some(a) = b["accounts"].as_array() {
            let ids: Vec<String> = a.iter().map(|x| if x.is_null() { String::new() } else { js::string(x) }).collect();
            let picked = api.gads.conn.pick_accounts(&m.company_id, &ids).await?;
            return Ok(json!({ "ok": true, "picked": gtm_connections::google_ads::accounts_json(&picked) }));
        }
        Ok(json!({ "error": "Bad request", "_status": 400 }))
    }
    .await;
    match r {
        Ok(mut v) => match v.as_object_mut().and_then(|o| o.remove("_status")) {
            Some(s) => (status(s.as_u64().unwrap_or(400) as u16), Json(v)).into_response(),
            None => Json(v).into_response(),
        },
        Err(e) if e.google => {
            let msg = if e.status < 500 && e.code.is_empty() {
                e.message.clone()
            } else {
                plain_google(&e)
            };
            error(
                status(if (400..600).contains(&e.status) {
                    e.status
                } else {
                    502
                }),
                &msg,
            )
        }
        Err(e) => {
            eprintln!("google ads: {}", e.message);
            error(
                StatusCode::BAD_GATEWAY,
                "Couldn't do that · try again in a minute",
            )
        }
    }
}

fn redirect(to: &str, cookie: Option<String>) -> Response {
    let mut r = (StatusCode::SEE_OTHER, [(header::LOCATION, to.to_owned())]).into_response();
    if let Some(c) = cookie
        && let Ok(v) = c.parse()
    {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    r
}

/// GET /api/connections/google-ads/start[?json=1]: Google's consent page (a redirect; `json=1`: `{ url }`, for the
/// desktop app, which opens it in the person's browser), with the sealed state cookie (10 minutes). On the desktop the
/// sealed state is the OAuth state itself (see `desktop_signin`).
pub async fn start(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let g = &api.gads.conn;
    let now = chrono::Utc::now();
    let desktop = super::desktop_signin::on();
    let as_json = q.get("json").map(String::as_str) == Some("1");
    let origin = super::public::origin_of(&headers);
    let back_to = super::desktop_signin::origin(&origin, desktop);
    match g
        .start_auth(
            &m.company_id,
            &m.user.id,
            now.timestamp_millis(),
            Some(&back_to),
        )
        .await
    {
        Ok((url, cookie)) => {
            let url = if desktop {
                super::desktop_signin::with_sealed_state(&url, &cookie)
            } else {
                url
            };
            let expires =
                (now + chrono::Duration::seconds(600)).format("%a, %d %b %Y %H:%M:%S GMT");
            let secure = if origin.starts_with("https://") {
                "; Secure"
            } else {
                ""
            };
            let c = format!(
                "{STATE_COOKIE}={cookie}; Path={COOKIE_PATH}; Expires={expires}; Max-Age=600{secure}; HttpOnly; SameSite=lax"
            );
            if as_json {
                let mut r = Json(json!({ "url": url })).into_response();
                if let Ok(v) = c.parse() {
                    r.headers_mut().insert(header::SET_COOKIE, v);
                }
                return r;
            }
            redirect(&url, Some(c))
        }
        Err(e) => {
            let why = if e.code == "not_configured" {
                "not_ready"
            } else {
                "failed"
            };
            if as_json {
                return Json(json!({ "error": why })).into_response();
            }
            redirect(&format!("{origin}/agent?settings=setup&gads={why}"), None)
        }
    }
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|p| {
        let (k, v) = p.trim().split_once('=')?;
        (k.trim() == name).then(|| v.trim().to_owned())
    })
}

pub async fn callback(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let g = &api.gads.conn;
    let origin = super::public::origin_of(&headers);
    let cookie = cookie_value(&headers, STATE_COOKIE);
    let now = chrono::Utc::now().timestamp_millis();
    let p = |k: &str| q.get(k).map(String::as_str);
    // The desktop: back in the person's browser, with the sealed state as the OAuth state (no cookie there).
    let from_url = cookie.is_none() && super::desktop_signin::on();
    let cookie = if from_url {
        p("state").map(str::to_owned)
    } else {
        cookie
    };
    let back = |r: &str| {
        if from_url {
            return super::desktop_signin::done_page(r, "Google Ads");
        }
        redirect(
            &format!("{origin}/agent?settings=setup&gads={r}"),
            Some(format!("{STATE_COOKIE}=; Path={COOKIE_PATH}; Max-Age=0")),
        )
    };
    let Some((inner, company, user)) = g.read_state_cookie(cookie.as_deref(), now) else {
        return back("expired");
    };
    let allowed = if from_url {
        super::desktop_signin::may_finish(
            &api,
            &company,
            Some(&user),
            None,
            gtm_auth::own::Role::Viewer,
        )
        .await
    } else {
        let cookies = headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        api.auth
            .member(&api.db, cookies, Some(&company))
            .await
            .is_ok()
    };
    if !allowed {
        return back("signin");
    }
    let state = if from_url {
        Some(inner.as_str())
    } else {
        p("state")
    };
    match g
        .callback(p("code"), state, p("error"), cookie.as_deref(), now)
        .await
    {
        Ok((_, picked, _)) => back(if picked { "connected" } else { "pick" }),
        Err(e) => {
            if !e.google {
                eprintln!("google ads callback: {}", e.message);
            }
            let code = if e.google { e.code.as_str() } else { "" };
            back(match code {
                "denied" => "denied",
                "bad_state" => "expired",
                "no_scope" => "no_scope",
                _ => "failed",
            })
        }
    }
}

// ---- the Ads screens --------------------------------------------------------------------------------------------

fn range(q: &HashMap<String, String>) -> u32 {
    match q
        .get("range")
        .map(|s| js::to_number(&Value::from(s.as_str())))
    {
        Some(7.) => 7,
        Some(90.) => 90,
        _ => 30,
    }
}
fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

pub async fn overview(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    Json(gtm_areas::gads::google::overview(&api.gads.conn, &m.company_id, range(&q)).await)
        .into_response()
}

pub async fn campaign(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let account = digits(q.get("account").map_or("", String::as_str));
    let id = digits(q.get("id").map_or("", String::as_str));
    if account.is_empty() || id.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Which campaign?");
    }
    match gtm_areas::gads::google::campaign(&api.gads.conn, &m.company_id, &account, &id, range(&q))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(
            StatusCode::BAD_GATEWAY,
            &super::public::public_message(&e, "Couldn't read that campaign"),
        ),
    }
}

pub async fn plan_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let g = &api.gads;
    let (plan, inputs, st) = tokio::join!(
        g.latest(&m.company_id),
        g.defaults(&m.company_id),
        g.conn.status(&m.company_id, false)
    );
    let (plan, inputs) = match (plan, inputs) {
        (Ok(p), Ok(i)) => (p, i),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("/api/ads/keyword-plan: {e}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
        }
    };
    let google = st["state"] == "ready";
    let accounts: Vec<Value> = st["picked"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|a| !js::truthy(&a["manager"]))
        .map(|a| json!({ "id": a["id"], "name": a["name"], "currency": a["currency"], "test": a["test"] }))
        .collect();
    Json(json!({ "plan": plan, "inputs": inputs, "google": google, "accounts": accounts, "estimate": js::jnum(estimate_usd(inputs.competitors.len(), google)),
        "countries": gtm_areas::market::names() }))
    .into_response()
}

pub async fn plan_post(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "ads", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = match serde_json::from_slice::<Value>(&body) {
        Ok(Value::Null) | Err(_) => json!({}),
        Ok(v) => v,
    };
    let (co, user) = (m.company_id.clone(), m.user.id.clone());
    let g = api.gads.clone();
    let id = js::truthy(&b["id"]).then(|| js::string(&b["id"]));
    let action = b["action"].as_str().unwrap_or("");
    let r: Result<Value, String> = async {
        if let Some(id) = &id {
            match action {
                "write_ads" => {
                    let (g2, co2, u2, id2) = (g.clone(), co.clone(), user.clone(), id.clone());
                    let work = Box::pin(async move { g2.write_ads(&co2, &u2, &id2).await.map(|_| ()) });
                    return Ok(json!({ "result": g.in_background(&co, id, "ads", work).await? }));
                }
                // Pages for ad groups: one agreed structure, then every page from it; approve, publish, change all.
                "page_look" if js::truthy(&b["look"]) => return Ok(json!({ "result": g.set_page_look(&co, id, &b["look"]).await?.json() })),
                "approve_pages" => {
                    let names: Vec<String> = groups_of(&b)?.into_iter().take(50).collect();
                    return Ok(json!({ "result": g.approve_pages(&co, id, &names, b["on"] != false).await?.json() }));
                }
                "publish_pages" => return g.publish_approved(&co, id).await,
                "change_pages" => {
                    let text = if b["instruction"].is_null() { String::new() } else { js::string(&b["instruction"]) };
                    let only = groups_of(&b)?;
                    return g.change_all(&co, &user, id, &text, &only).await;
                }
                "make_pages" => {
                    let group = js::truthy(&b["group"]).then(|| js::string(&b["group"]));
                    let (all, redo) = (b["all"] == true, b["redo"] == true);
                    let (g2, co2, id2) = (g.clone(), co.clone(), id.clone());
                    let work = Box::pin(async move { g2.make_pages(&co2, &id2, group.as_deref(), all, redo).await.map(|_| ()) });
                    return Ok(json!({ "result": g.in_background(&co, id, "pages", work).await? }));
                }
                "refresh_pages" => return Ok(json!({ "result": g.refresh_pages(&co, id).await?.json() })),
                "forecast" => {
                    let account = js::truthy(&b["account"]).then(|| digits(&js::string(&b["account"])));
                    let budget = js::to_number(if b.get("dailyBudget").is_none() { &Value::Null } else { &b["dailyBudget"] });
                    let budget = if b.get("dailyBudget").is_none() { f64::NAN } else { budget };
                    return Ok(json!({ "result": g.forecast_plan(&co, id, account.as_deref(), budget).await?.json() }));
                }
                "rename_plan" => {
                    let name = if b["name"].is_null() { String::new() } else { js::string(&b["name"]) };
                    return Ok(json!({ "result": g.rename_plan(&co, id, &name).await?.json() }));
                }
                "push" => {
                    if m.role == Role::Member {
                        return Ok(json!({ "error": "Only owners and admins can create campaigns in Google Ads", "_status": 403 }));
                    }
                    let account = digits(&if b["account"].is_null() { String::new() } else { js::string(&b["account"]) });
                    let budget = if b.get("dailyBudget").is_none() { f64::NAN } else { js::to_number(&b["dailyBudget"]) };
                    let confirm = b["confirm"].as_str();
                    return g.push_to_google(&co, id, &account, budget, b["dryRun"] == true, confirm, Some(&m.user.email)).await;
                }
                _ => {}
            }
            if let Some(e) = GroupEdit::from_json(&b["edit"]) {
                return Ok(json!({ "result": g.edit_groups(&co, id, &e?).await?.json() }));
            }
            if js::truthy(&b["regroup"]) {
                let (g2, co2, u2, id2) = (g.clone(), co.clone(), user.clone(), id.clone());
                let work = Box::pin(async move { g2.regroup(&co2, &u2, &id2).await.map(|_| ()) });
                return Ok(json!({ "result": g.in_background(&co, id, "group", work).await? }));
            }
            if let (Some(keys), Some(pile)) = (b["keys"].as_array(), b["pile"].as_str().filter(|p| ["keep", "drop", "check"].contains(p))) {
                let keys: Vec<String> = keys.iter().take(2000).map(js::string).collect();
                return Ok(json!({ "result": g.decide(&co, id, &keys, pile).await?.json() }));
            }
        }
        let competitors = b["competitors"].as_array().map(|a| a.iter().map(js::string).take(8).collect());
        let country = b["country"].as_str().filter(|c| known_place(c)).map(str::to_owned);
        Ok(json!({ "id": g.start_plan(&co, &user, competitors, country).await? }))
    }
    .await;
    match r {
        Ok(mut v) => match v.as_object_mut().and_then(|o| o.remove("_status")) {
            Some(s) => (status(s.as_u64().unwrap_or(400) as u16), Json(v)).into_response(),
            None => Json(v).into_response(),
        },
        Err(e) => error(
            StatusCode::BAD_REQUEST,
            &super::public::public_message(&e, "Couldn't do that"),
        ),
    }
}

/// `(b.groups ?? []).map(String)`: a value that isn't a list can't be read (the app's TypeError, shown plainly).
fn groups_of(b: &Value) -> Result<Vec<String>, String> {
    match &b["groups"] {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a.iter().map(js::string).collect()),
        _ => Err("Couldn't do that".into()),
    }
}

pub async fn plan_export(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let id = q.get("id").map_or("", String::as_str);
    let r: Option<(Option<Value>, Value)> = sqlx::query_as(
        "select result, inputs from ads_keyword_plans where id::text = $1 and company_id = $2",
    )
    .bind(id)
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    let parsed = r.and_then(|(res, inputs)| {
        let res = res.filter(|r| r["campaigns"].as_array().is_some_and(|c| !c.is_empty()))?;
        Some((
            gtm_areas::gads::Plan::from_json(&res).ok()?,
            serde_json::from_value::<gtm_areas::gads::Inputs>(inputs).unwrap_or_default(),
        ))
    });
    let Some((plan, inputs)) = parsed else {
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain;charset=UTF-8")],
            "No campaigns in this plan yet",
        )
            .into_response();
    };
    let site: String = inputs
        .site
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"google-ads-plan-{site}.csv\""),
            ),
        ],
        gtm_areas::gads::plan::editor_csv(&plan, &inputs),
    )
        .into_response()
}
