//! Outbound's sending, inbox and meetings (Node `app/api/outbound/{send,sender,sending,inbox,bookings,apikeys,ownkeys}`
//! and the public webhooks `hooks/[token]`, `hooks/booking/[token]`, `hooks/sender/[token]`). Same inputs, statuses,
//! keys and messages as Node. The sending tool is the customer's own (Instantly on their key; mock data in demo).

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::outbound::{self as ob, Error as ObError};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

type Q = Query<HashMap<String, String>>;

async fn guard(api: &Api, headers: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("outbound", need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}
macro_rules! member {
    ($api:expr, $h:expr, $need:expr) => {
        match guard(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn ok(v: Value) -> Response {
    Json(v).into_response()
}
/// A 400 with the error in words the customer may see (the app's `publicError(e, 400)`).
fn bad(e: impl std::fmt::Display) -> Response {
    super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string())
}
fn answer(r: Result<Value, ObError>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}
/// `await req.json().catch(() => ({}))`.
fn body(b: &Bytes) -> Value {
    match serde_json::from_slice::<Value>(b) {
        Ok(v) if v.is_object() => v,
        _ => json!({}),
    }
}
fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        v => gtm_areas::toolkit::js::string(v),
    }
}
/// Node's `String(x)` (undefined → "undefined").
fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        v => s(v),
    }
}
fn unknown() -> ObError {
    ObError::Say("Unknown action".into())
}
async fn table_owner(api: &Api, table: &str) -> Option<String> {
    sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
        .bind(table)
        .fetch_optional(&api.db)
        .await
        .ok()
        .flatten()
}

// ---- Send (the review screen's push) ----------------------------------------------------------------------------
pub async fn send_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let table = q.get("table_id").cloned().unwrap_or_default();
    if table_owner(&api, &table).await.as_deref() != Some(ws) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    use gtm_areas::plays::destinations as D;
    let db = &api.db;
    let r = async {
        let mut apps: Vec<Value> = vec![];
        for d in D::list_destinations(db, ws).await {
            let name = D::app_name(&d.app);
            apps.push(match D::list_campaigns(db, &d).await {
                Ok(c) => json!({ "app": d.app, "name": name, "campaigns": c }),
                Err(e) => json!({ "app": d.app, "name": name, "campaigns": [], "error": super::public::public_message(&e.to_string(), "Couldn't read the campaigns") }),
            });
        }
        let mine: Vec<Value> = ob::ownkeys::list_own(db, ws)
            .await?
            .into_iter()
            .filter(|x| (x["app"] == "heyreach" || x["app"] == "lemlist") && gtm_areas::toolkit::js::truthy(&x["connected"]))
            .collect();
        let mut li = vec![];
        for x in &mine {
            let app = s(&x["app"]);
            li.push(match ob::ownkeys::options_for(db, ws, &format!("{app}_campaigns")).await {
                Ok(o) => json!({ "app": app, "name": x["name"], "kind": "linkedin", "campaigns": o.iter().map(|p| json!({ "id": p[0], "name": p[1] })).collect::<Vec<_>>() }),
                Err(e) => json!({ "app": app, "name": x["name"], "kind": "linkedin", "campaigns": [], "error": super::public::public_message(&e.to_string(), "Couldn't read the campaigns") }),
            });
        }
        let li_rows = if li.is_empty() { vec![] } else { ob::linkedin_send::review_linkedin(db, &table).await? };
        apps.extend(li);
        Ok::<_, ObError>(json!({ "rows": ob::send::review_rows(db, &table).await?, "apps": apps, "li_rows": li_rows }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn send_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let b = body(&b);
    let table = s(&b["table_id"]);
    if table_owner(&api, &table).await.as_deref() != Some(ws) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let app = js_string(&b["app"]);
    let rows = b["rows"].as_array().cloned().unwrap_or_default();
    answer(if app == "heyreach" || app == "lemlist" {
        ob::linkedin_send::send_linkedin(&api.db, ws, &table, &app, &b["campaign"], &rows).await
    } else {
        ob::send::send_rows(&api.db, ws, &table, &app, &b["campaign"], &rows).await
    })
}

// ---- Sender (connect Instantly with the customer's key) ----------------------------------------------------------
pub async fn sender_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let snd = match ob::sender::sender_for(&api.db, ws, "instantly").await {
        Ok(x) => x,
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Some(snd) = snd else {
        return ok(json!({ "instantly": { "connected": false } }));
    };
    let r = async {
        let boxes = snd.mailboxes().await?;
        let camps = snd.campaigns().await?;
        let key = ob::sender::has_key(&api.db, ws, "instantly").await?;
        Ok::<_, ObError>(json!({ "connected": true, "key": key, "mailboxes": boxes.iter().map(|b| b.json()).collect::<Vec<_>>(), "campaigns": camps }))
    }
    .await;
    ok(json!({ "instantly": match r {
        Ok(v) => v,
        Err(e) => json!({ "connected": true, "error": super::public::public_message(&e.to_string(), "Couldn't read your sending tool") }),
    } }))
}

pub async fn sender_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let b = body(&b);
    let app = if b["app"].is_null() {
        "instantly".to_owned()
    } else {
        js_string(&b["app"])
    };
    if b["action"] == "disconnect" {
        return answer(
            ob::sender::disconnect_sender(&api.db, ws, &app)
                .await
                .map(|_| json!({ "ok": true })),
        );
    }
    let r = ob::sender::connect_sender(&api.db, ws, &app, &s(&b["api_key"]), &m.user.email).await;
    answer(r.map(|v| {
        let mut o = json!({ "ok": true });
        for (k, x) in v.as_object().cloned().unwrap_or_default() {
            o[k] = x;
        }
        o
    }))
}

// ---- Sending (planner, mailboxes, ramp, domain checks) --------------------------------------------------------------
pub async fn sending_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let r = async {
        let snd = ob::sender::sender_for(db, ws, "instantly").await?;
        let (mut mailboxes, mut err) = (vec![], Value::Null);
        if let Some(x) = &snd {
            match x.mailboxes().await {
                Ok(b) => mailboxes = b.iter().map(|b| b.json()).collect(),
                Err(e) => err = json!(super::public::public_message(&e.to_string(), "Couldn't read your mailboxes")),
            }
        }
        Ok::<_, ObError>(json!({
            "connected": snd.is_some(), "error": err, "mailboxes": mailboxes,
            "ramps": ob::ramp::list_ramps(db, ws).await?, "health": ob::health::saved_health(db, ws).await?,
            "plan": ob::planner::plan_sending(&json!({ "perDay": 200, "mix": "google", "reserve": false, "prewarmed": true }), ob::planner::today()),
        }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn sending_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    let r = async {
        match b["action"].as_str().unwrap_or("") {
            "plan" => {
                let input = if b["input"].is_null() {
                    json!({})
                } else {
                    b["input"].clone()
                };
                Ok(ob::planner::plan_sending(&input, ob::planner::today()))
            }
            "save_ramp" => ob::ramp::save_ramp(db, ws, &b["ramp"]).await,
            "run_ramp" => Ok(
                json!({ "changes": ob::ramp::ramp_tick(db, Some(ws), chrono::Utc::now()).await? }),
            ),
            "check_domains" => Ok(json!({ "health": ob::health::check_workspace(db, ws).await? })),
            a @ ("pause_mailbox" | "resume_mailbox") => {
                let Some(snd) = ob::sender::sender_for(db, ws, "instantly").await? else {
                    return Err(ObError::Say("Instantly isn't connected".into()));
                };
                let email = js_string(&b["email"]);
                if a == "pause_mailbox" {
                    snd.pause_mailbox(&email).await?;
                } else {
                    snd.resume_mailbox(&email).await?;
                }
                Ok(json!({ "ok": true }))
            }
            _ => Err(unknown()),
        }
    }
    .await;
    answer(r)
}

// ---- Inbox ------------------------------------------------------------------------------------------------------------
pub async fn inbox_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match ob::replies::inbox(&api.db, &m.company_id).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn inbox_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    let id = js_string(&b["id"]);
    let r = async {
        match b["action"].as_str().unwrap_or("") {
            "intent" => ob::replies::set_intent(db, ws, &id, &b["intent"]).await,
            "send" => ob::replies::send_reply(db, ws, &id, &s(&b["text"])).await,
            "snooze" => {
                ob::replies::snooze(db, ws, &id, b["until"].as_str()).await?;
                Ok(json!({ "ok": true }))
            }
            "remove_contact" => {
                ob::r#loop::remove_reply_contact(db, ws, &js_string(&b["contact_id"])).await
            }
            "named" => {
                ob::replies::set_named(db, ws, &id, &s(&b["email"])).await?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(unknown()),
        }
    }
    .await;
    answer(r)
}

// ---- Bookings ---------------------------------------------------------------------------------------------------------
pub async fn bookings_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let r = async {
        let hook = ob::sender::webhook_url(&api.db, ws)
            .await?
            .replace("/hooks/sender/", "/hooks/booking/");
        let mut v = ob::bookings::list_bookings(&api.db, ws).await?;
        v["hook"] = json!(hook);
        Ok::<_, ObError>(v)
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn bookings_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    let r = async {
        match b["action"].as_str().unwrap_or("") {
            "add" => {
                let bk = ob::bookings::BookingIn {
                    external_id: format!("m-{}", chrono::Utc::now().timestamp_millis()),
                    email: s(&b["email"]),
                    name: b["name"].as_str().map(str::to_owned),
                    starts_at: s(&b["starts_at"]),
                    ..Default::default()
                };
                Ok(ob::bookings::record_booking(db, ws, "manual", &bk)
                    .await?
                    .unwrap_or(Value::Null))
            }
            "cancel" => {
                ob::bookings::cancel_booking(db, ws, &js_string(&b["id"])).await?;
                Ok(json!({ "ok": true }))
            }
            "show" => {
                ob::bookings::mark_show(
                    db,
                    ws,
                    &js_string(&b["id"]),
                    gtm_areas::toolkit::js::truthy(&b["showed"]),
                )
                .await?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(unknown()),
        }
    }
    .await;
    answer(r)
}

// ---- API keys and own accounts ----------------------------------------------------------------------------------------
pub async fn apikeys_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::Edit);
    answer(
        ob::apikeys::list_keys(&api.db, &m.company_id)
            .await
            .map(|k| json!({ "keys": k })),
    )
}

pub async fn apikeys_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    // Making and revoking keys: the company's owner and admins only.
    if m.role == gtm_auth::member::Role::Member {
        return super::error(
            StatusCode::FORBIDDEN,
            "Only the company's owner or an admin can make or revoke API keys",
        );
    }
    let ws = m.company_id.as_str();
    let b = body(&b);
    let who = m.user.email.clone();
    let db = &api.db;
    // A key's budget (what its runs pay from): one of this company's, not deleted; empty = the usual pick.
    let budget = |id: String| async move {
        let ok: Option<i32> = sqlx::query_scalar("select 1 from spend_budgets where id = $1 and company_id::text = $2 and deleted_at is null")
            .bind(&id)
            .bind(ws)
            .fetch_optional(db)
            .await?;
        if ok.is_none() {
            return Err(ObError::Say("That budget is gone".into()));
        }
        Ok(id)
    };
    let given = |v: &Value| gtm_areas::toolkit::js::truthy(v).then(|| js_string(v));
    answer(
        async {
            match b["action"].as_str().unwrap_or("") {
                "create" => {
                    let bid = match given(&b["budget_id"]) {
                        Some(id) => Some(budget(id).await?),
                        None => None,
                    };
                    let r = ob::apikeys::create_key(db, ws, &b, &who).await?;
                    if bid.is_some() {
                        sqlx::query("update api_keys set budget_id = $2 where id::text = $1")
                            .bind(s(&r["id"]))
                            .bind(&bid)
                            .execute(db)
                            .await?;
                    }
                    Ok(r)
                }
                "budget" => {
                    let bid = match given(&b["budget_id"]) {
                        Some(id) => Some(budget(id).await?),
                        None => None,
                    };
                    sqlx::query("update api_keys set budget_id = $3 where id = $1::uuid and workspace_id::text = $2")
                        .bind(js_string(&b["id"]))
                        .bind(ws)
                        .bind(&bid)
                        .execute(db)
                        .await?;
                    Ok(json!({ "ok": true }))
                }
                "revoke" => ob::apikeys::revoke_key(db, ws, &js_string(&b["id"])).await,
                _ => Err(unknown()),
            }
        }
        .await,
    )
}

pub async fn ownkeys_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    answer(match q.get("options").filter(|o| !o.is_empty()) {
        Some(o) => ob::ownkeys::options_for(&api.db, ws, o)
            .await
            .map(|x| json!({ "options": x })),
        None => ob::ownkeys::list_own(&api.db, ws)
            .await
            .map(|x| json!({ "apps": x })),
    })
}

pub async fn ownkeys_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let b = body(&b);
    let app = s(&b["app"]);
    answer(match b["action"].as_str().unwrap_or("") {
        "save" => {
            let name = if b["name"].is_null() {
                "Main".to_owned()
            } else {
                js_string(&b["name"])
            };
            let who = Some(m.user.email.as_str()).filter(|e| !e.is_empty());
            ob::ownkeys::save_own(&api.db, ws, &app, &s(&b["key"]), &name, who).await
        }
        "remove" => {
            let id = gtm_areas::toolkit::js::truthy(&b["id"]).then(|| js_string(&b["id"]));
            ob::ownkeys::remove_own(&api.db, ws, &app, id.as_deref()).await
        }
        _ => Err(unknown()),
    })
}

// ---- Public webhooks ----------------------------------------------------------------------------------------------------
/// A play's webhook (form submissions, booked meetings): one record or a list. Only a live play runs.
pub async fn hook_play(State(api): State<Api>, Path(token): Path<String>, b: Bytes) -> Response {
    let p: Option<(String, String)> =
        sqlx::query_as("select id::text, status from plays where webhook_token = $1")
            .bind(&token)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    let Some((id, status)) = p else {
        return error(StatusCode::NOT_FOUND, "Unknown webhook");
    };
    if status != "live" {
        return error(StatusCode::CONFLICT, "This play isn't live");
    }
    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    let rows: Vec<Value> = if let Some(a) = body.as_array() {
        a.clone()
    } else if !body["records"].is_null() {
        body["records"].as_array().cloned().unwrap_or_default()
    } else if body.is_object() {
        vec![body.clone()]
    } else {
        vec![]
    };
    if rows.is_empty() {
        return error(
            StatusCode::BAD_REQUEST,
            "Send a JSON record or a list of records",
        );
    }
    let rows: Vec<Value> = rows.into_iter().take(1000).collect();
    match gtm_areas::plays::engine::start_run(&api.db, &id, false, "webhook", Some(rows)).await {
        Ok(r) => ok(json!({ "received": r["records"] })),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Calendly or Cal.com posts bookings and cancels here; the token names the workspace.
pub async fn hook_booking(State(api): State<Api>, Path(token): Path<String>, b: Bytes) -> Response {
    let ws = ob::sender::workspace_for_token(&api.db, &token)
        .await
        .ok()
        .flatten();
    let Some(ws) = ws else {
        return error(StatusCode::NOT_FOUND, "Unknown webhook");
    };
    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    let p = if gtm_areas::toolkit::js::truthy(&body) {
        ob::bookings::parse_booking(&body)
    } else {
        None
    };
    let Some((source, bk)) = p else {
        return error(StatusCode::BAD_REQUEST, "Not a Calendly or Cal.com booking");
    };
    match ob::bookings::record_booking(&api.db, &ws, source, &bk).await {
        Ok(row) => ok(
            json!({ "ok": true, "status": row.map_or(json!("ignored"), |r| if r["status"].is_null() { json!("ignored") } else { r["status"].clone() }) }),
        ),
        Err(e) => bad(e),
    }
}

/// The customer's Instantly posts every event here; the same token comes back in the x-gtm-secret header.
pub async fn hook_sender(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(token): Path<String>,
    b: Bytes,
) -> Response {
    let ws = ob::sender::workspace_for_token(&api.db, &token)
        .await
        .ok()
        .flatten();
    let Some(ws) = ws else {
        return error(StatusCode::NOT_FOUND, "Unknown webhook");
    };
    if let Some(h) = headers.get("x-gtm-secret").and_then(|v| v.to_str().ok())
        && !h.is_empty()
        && h != token
    {
        return error(StatusCode::UNAUTHORIZED, "Bad secret");
    }
    let body: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    if !(body.is_object() || body.is_array()) {
        return error(StatusCode::BAD_REQUEST, "Send the event as JSON");
    }
    let snd = match ob::sender::sender_for(&api.db, &ws, "instantly").await {
        Ok(x) => x,
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    let Some(snd) = snd else {
        return error(StatusCode::CONFLICT, "Instantly isn't connected");
    };
    let list: Vec<Value> = match body {
        Value::Array(a) => a,
        v => vec![v],
    };
    let events: Vec<_> = list.iter().map(|x| snd.parse_event(x)).collect();
    match ob::sender::events::record_events(&api.db, &ws, "instantly", &events).await {
        Ok(added) => ok(json!({ "received": list.len(), "added": added })),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
