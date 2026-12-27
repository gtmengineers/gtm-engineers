//! Outbound's core screens (Node `app/api/outbound/{setup,icps,offer,contexts,segments,review,results,summary,records,
//! plays,runs,cards,actions}`): settings and setup, ICPs, the offer, AI context, segments, the Review inbox, Results,
//! Home's summary, one record, plays and their runs. Same inputs, statuses, keys and messages as Node. Customer-facing:
//! no costs or suppliers (credits only on the operator's play canvas, as in Node).

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::outbound::{self as ob, Error as ObError};
use gtm_areas::plays::{audiences, engine as plays, templates};
use gtm_auth::member::{Access, Member};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

type Q = Query<HashMap<String, String>>;

pub(super) async fn guard(
    api: &Api,
    headers: &HeaderMap,
    need: Access,
) -> Result<Member, Response> {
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
pub(super) fn ok(v: Value) -> Response {
    Json(v).into_response()
}
/// A 400 with the error in words the customer may see (the app's `publicError(e, 400)`).
fn bad(e: impl std::fmt::Display) -> Response {
    super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string())
}
/// `await req.json().catch(() => ({}))`.
pub(super) fn body(b: &Bytes) -> Value {
    match serde_json::from_slice::<Value>(b) {
        Ok(v) if v.is_object() => v,
        _ => json!({}),
    }
}
/// `x ?? {}`.
fn obj(v: &Value) -> Value {
    if v.is_null() { json!({}) } else { v.clone() }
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
fn truthy(v: &Value) -> bool {
    gtm_areas::toolkit::js::truthy(v)
}
async fn table_owner(api: &Api, table: &str) -> Option<String> {
    sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
        .bind(table)
        .fetch_optional(&api.db)
        .await
        .ok()
        .flatten()
}

// ---- Setup --------------------------------------------------------------------------------------------------------
pub async fn setup_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    // ?never=1: the never-contact entries themselves, and how many customers are left out too.
    if q.get("never").is_some_and(|v| !v.is_empty()) {
        let r = async {
            let entries: Vec<Value> = sqlx::query_scalar("select jsonb_build_object('id', id, 'kind', kind, 'value', coalesce(attrs->>'email', attrs->>'domain', key)) from entities where workspace_id::text = $1 and attrs->>'dnc' = 'yes' order by coalesce(attrs->>'email', attrs->>'domain', key) limit 2000")
                .bind(ws)
                .fetch_all(&api.db)
                .await?;
            let customers: i32 = sqlx::query_scalar("select count(*)::int from entities where workspace_id::text = $1 and kind = 'company' and attrs->>'customer' = 'yes'")
                .bind(ws)
                .fetch_one(&api.db)
                .await?;
            Ok::<_, sqlx::Error>(json!({ "entries": entries, "customers": customers }))
        }
        .await;
        return match r {
            Ok(v) => ok(v),
            Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    let r = async {
        let st = ob::settings::get_settings(&api.db, ws).await?;
        let lists: Value = sqlx::query_scalar(
            "select json_build_object('customers', coalesce(sum((attrs->>'customer' = 'yes' and kind = 'company')::int), 0)::int, 'contacts', coalesce(sum((attrs->>'customer' = 'yes' and kind = 'person')::int), 0)::int,
                    'dnc', coalesce(sum((attrs->>'dnc' = 'yes')::int), 0)::int, 'targets', coalesce(sum((attrs->>'list' = 'target')::int), 0)::int) from entities where workspace_id::text = $1",
        )
        .bind(ws)
        .fetch_one(&api.db)
        .await?;
        let ids: Vec<String> = st["setup"]["plays"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default();
        let play_rows: Vec<Value> = if ids.is_empty() {
            vec![]
        } else {
            sqlx::query_scalar(
                "select to_jsonb(x) from (select p.id, p.name, p.status, p.version, r.status as test_status, r.records_in, r.summary from plays p
                   left join lateral (select * from play_runs where play_id = p.id and test order by created_at desc limit 1) r on true where p.id::text = any($1)) x",
            )
            .bind(&ids)
            .fetch_all(&api.db)
            .await?
        };
        let mut out = st.as_object().cloned().unwrap_or_default();
        out.insert("lists".into(), lists);
        out.insert("recommended".into(), json!(ob::settings::recommend_plays(&api.db, ws).await?));
        out.insert("plays".into(), json!(play_rows));
        Ok::<_, ObError>(Value::Object(out))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn setup_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.clone();
    let db = &api.db;
    let b = body(&b);
    let setup = |k: &str, v: Value| {
        let mut x = Map::new();
        x.insert(k.into(), v);
        x
    };
    let r: Result<Option<Value>, ObError> = async {
        match b["action"].as_str().unwrap_or("") {
            // Saves onto an ICP row: icp_id, "new", or the first ICP; the first one is mirrored to Settings.
            "icp" => {
                let icp_id = truthy(&b["icp_id"]).then(|| s(&b["icp_id"]));
                let icp = if b["icp"].is_null() { json!({}) } else { b["icp"].clone() };
                let row = ob::icp_pick::save_icp_fields(db, &ws, icp_id.as_deref(), &icp, &b["name"]).await?;
                let st = ob::settings::get_settings(db, &ws).await?;
                let step = st["setup"]["step"].as_f64().unwrap_or(1.).max(2.);
                ob::settings::save_setup(db, &ws, setup("step", gtm_areas::toolkit::js::jnum(step))).await?;
                return Ok(Some(json!({ "ok": true, "id": row["id"] })));
            }
            "connect" => {
                let app = s(&b["app"]);
                if !b["app"].is_string() || !ob::settings::APPS.contains(&app.as_str()) {
                    return Err(ObError::Say("Unknown app".into()));
                }
                return Ok(Some(ob::settings::set_connection(db, &ws, &app, truthy(&b["on"])).await?));
            }
            "customers" => {
                let rows = b["rows"].as_array().cloned().unwrap_or_default();
                return Ok(Some(ob::settings::import_customers(db, &ws, &rows).await?));
            }
            "demo_lists" => return Err(ObError::Say("Not available".into())),
            "dnc" => {
                let entries = b["entries"].as_array().cloned().unwrap_or_default();
                return Ok(Some(json!({ "added": ob::settings::add_do_not_contact(db, &ws, &entries).await? })));
            }
            // Take one entry off the never-contact list (only this company's own).
            "dnc_remove" => {
                let id = if b["id"].is_null() { String::new() } else { s(&b["id"]) };
                sqlx::query("update entities set attrs = attrs - 'dnc' where id = $1::uuid and workspace_id::text = $2")
                    .bind(&id)
                    .bind(&ws)
                    .execute(db)
                    .await?;
            }
            "step" => {
                ob::settings::save_setup(db, &ws, setup("step", b.get("step").cloned().unwrap_or(Value::Null))).await?;
            }
            "diag_limits" => {
                let reset = truthy(&b["reset"]);
                let l = ob::diagnose::limits_of(if reset { &Value::Null } else { &b["limits"] });
                ob::settings::save_setup(db, &ws, setup("diag_limits", if reset { Value::Null } else { l.json() })).await?;
                return Ok(Some(json!({ "limits": l.json() })));
            }
            "pcpl_auto_pause" => {
                let on = truthy(&b["on"]);
                ob::settings::save_setup(db, &ws, setup("pcpl_auto_pause", json!(on))).await?;
                return Ok(Some(json!({ "on": on })));
            }
            "share_sources" => {
                let on = truthy(&b["on"]);
                ob::shared::set_sharing(db, &ws, on).await?;
                return Ok(Some(json!({ "on": on })));
            }
            "plays" => {
                let mut ids: Vec<String> = vec![];
                for t in b["templates"].as_array().into_iter().flatten() {
                    let t = s(t);
                    let had: Option<String> = sqlx::query_scalar(
                        "select id::text from plays where workspace_id::text = $1 and template = $2 and name <> 'Find contacts' order by created_at limit 1",
                    )
                    .bind(&ws)
                    .bind(&t)
                    .fetch_optional(db)
                    .await?;
                    if let Some(id) = had {
                        ids.push(id);
                        continue;
                    }
                    let answers = ob::settings::auto_answers(db, &ws, &t).await?;
                    let p = plays::create_play(db, &ws, &t, None, &answers).await?;
                    let pid = s(&p["id"]);
                    ob::agent::create_play_thread(db, &ws, &pid, None).await?;
                    let _ = plays::start_run(db, &pid, true, "test", None).await;
                    ids.push(pid);
                }
                let mut x = setup("step", json!(6));
                x.insert("plays".into(), json!(ids));
                ob::settings::save_setup(db, &ws, x).await?;
            }
            // Only this company's own play (the id comes straight from the request).
            "publish" => {
                let id = if b["play_id"].is_null() { String::new() } else { s(&b["play_id"]) };
                let own: Option<i32> = sqlx::query_scalar("select 1 from plays where id = $1::uuid and workspace_id::text = $2")
                    .bind(&id)
                    .bind(&ws)
                    .fetch_optional(db)
                    .await?;
                if own.is_none() {
                    return Ok(Some(json!({ "_status": 404, "error": "Play not found" })));
                }
                return Ok(Some(plays::publish_play(db, &id, Some("First version")).await?));
            }
            // The first list setup built: only one of this company's own tables.
            "first_list" => {
                let id = if b["table_id"].is_null() { String::new() } else { s(&b["table_id"]) };
                let own: Option<i32> = sqlx::query_scalar("select 1 from tables where id = $1::uuid and workspace_id::text = $2")
                    .bind(&id)
                    .bind(&ws)
                    .fetch_optional(db)
                    .await?;
                if own.is_none() {
                    return Ok(Some(json!({ "_status": 404, "error": "List not found" })));
                }
                ob::settings::save_setup(db, &ws, setup("first_list", json!(id))).await?;
            }
            "done" => {
                ob::settings::save_setup(db, &ws, setup("done", json!(true))).await?;
            }
            _ => return Ok(None),
        }
        Ok(Some(json!({ "ok": true })))
    }
    .await;
    match r {
        Ok(Some(v)) if v["_status"] == 404 => error(
            StatusCode::NOT_FOUND,
            v["error"].as_str().unwrap_or("Not found"),
        ),
        Ok(Some(v)) => ok(v),
        Ok(None) => error(StatusCode::BAD_REQUEST, "Unknown action"),
        Err(e) => bad(e),
    }
}

// ---- ICPs ---------------------------------------------------------------------------------------------------------
pub async fn icps_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let ws = m.company_id.as_str();
    // How many companies each ICP matches (a free count), for the ICPs page.
    if q.get("counts").is_some_and(|c| !c.is_empty()) {
        let r = async {
            let mut counts = Map::new();
            for x in ob::icps::list_icps(&api.db, ws, false).await? {
                let f = &x["fields"];
                let max = f["employees_max"].as_f64().filter(|m| *m < 1_000_000.);
                let input = json!({ "industries": if f["industries"].is_null() { json!([]) } else { f["industries"].clone() },
                    "countries": if f["countries"].is_null() { json!([]) } else { f["countries"].clone() },
                    "employees_min": f["employees_min"], "employees_max": max, "count_only": true, "limit": 1 });
                let r = ob::tbl::call(&api.db, ob::tbl::providers().as_ref(), ws, "company.search", &input, "_icp_count").await.ok();
                let n = r.filter(|r| r.kind == "hit").map(|r| {
                    let c = r.data.as_ref().map_or(Value::Null, |d| d["count"].clone());
                    gtm_areas::toolkit::js::jnum(if c.is_null() { 0. } else { gtm_areas::toolkit::js::to_number(&c) })
                });
                counts.insert(js_string(&x["id"]), n.unwrap_or(Value::Null));
            }
            Ok::<_, ObError>(json!({ "counts": counts }))
        }
        .await;
        return match r {
            Ok(v) => ok(v),
            Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    // Company › ICP reads them too, without Outbound: anyone in the company.
    let outbound = m.require("outbound", Access::View).is_ok();
    let r = async {
        let segments = match q.get("icp") {
            Some(icp) if outbound && !icp.is_empty() => ob::icps::list_segments(&api.db, ws, icp).await?,
            _ => Value::Null,
        };
        Ok::<_, ObError>(json!({
            "icps": ob::icps::list_icps(&api.db, ws, true).await?, "context": ob::icps::get_context(&api.db, ws).await?,
            "pattern": if outbound { ob::icps::deal_pattern(&api.db, ws).await? } else { Value::Null }, "segments": segments,
        }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Changing the ICP itself: anyone with Outbound edit, or the company's owners and admins.
async fn can_edit_icps(api: &Api, headers: &HeaderMap) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    if m.require("outbound", Access::Edit).is_ok() {
        return Ok(m);
    }
    if m.role == gtm_auth::member::Role::Member {
        return Err(error(
            StatusCode::FORBIDDEN,
            "Only owners and admins can change the ICP",
        ));
    }
    Ok(m)
}

pub async fn icps_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let icp_only = ["save", "duplicate", "archive", "setup_icps"]
        .contains(&b["action"].as_str().unwrap_or(""));
    let m = if icp_only {
        match can_edit_icps(&api, &headers).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    } else {
        member!(api, headers, Access::Edit)
    };
    let ws = m.company_id.as_str();
    let db = &api.db;
    let r: Result<Value, ObError> = async {
        Ok(match b["action"].as_str().unwrap_or("") {
            "save" => ob::icps::save_icp_row(db, ws, &b["icp"]).await?,
            // The setup chat's ICP cards, in order.
            "setup_icps" => {
                let cards = if b["icps"].is_null() { json!([]) } else { b["icps"].clone() };
                json!({ "ids": ob::icp_pick::save_setup_icps(db, ws, &cards, b["offer"].as_str()).await? })
            }
            "duplicate" => ob::icps::duplicate_icp(db, ws, &js_string(&b["id"])).await?,
            "archive" => {
                ob::icps::archive_icp(db, ws, &js_string(&b["id"]), truthy(&b["archived"])).await?;
                json!({ "ok": true })
            }
            "context" => ob::icps::save_context(db, ws, &obj(&b["context"])).await?,
            "deals" => {
                let rows = b["rows"].as_array().cloned().unwrap_or_default();
                let imported = ob::icps::import_deals(db, ws, &rows).await?;
                json!({ "imported": imported, "pattern": ob::icps::deal_pattern(db, ws).await? })
            }
            "suggest_segments" => {
                ob::icps::suggest_segments(db, ws, &js_string(&b["icp_id"])).await?
            }
            "pick" => {
                ob::icps::pick_segment(db, ws, &js_string(&b["id"]), truthy(&b["picked"])).await?;
                json!({ "ok": true })
            }
            _ => return Err(ObError::Say("Unknown action".into())),
        })
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}

// ---- Offer --------------------------------------------------------------------------------------------------------
pub async fn offer_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let r = async {
        Ok::<_, ObError>(json!({ "offers": ob::offer::list_offers(&api.db, ws).await?, "proof": ob::offer::list_proof(&api.db, ws).await? }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn offer_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    let or_empty = |v: &Value| if v.is_null() { json!({}) } else { v.clone() };
    let kind = if b["type"].is_null() {
        "front_end".to_owned()
    } else {
        s(&b["type"])
    };
    let r: Result<Value, ObError> = async {
        Ok(match b["action"].as_str().unwrap_or("") {
            "save_offer" => {
                json!({ "offer": ob::offer::save_offer(db, ws, &or_empty(&b["offer"])).await? })
            }
            "delete_offer" => {
                ob::offer::delete_offer(db, ws, &js_string(&b["id"])).await?;
                json!({ "ok": true })
            }
            "save_proof" => {
                json!({ "proof": ob::offer::save_proof(db, ws, &or_empty(&b["proof"])).await? })
            }
            "delete_proof" => {
                ob::offer::delete_proof(db, ws, &js_string(&b["id"])).await?;
                json!({ "ok": true })
            }
            "suggest" => json!({ "promises": ob::offer::suggest_promises(db, ws, &kind).await? }),
            "score" => ob::offer::score_json(&kind, &or_empty(&b["answers"])),
            _ => return Err(ObError::Say("Unknown action".into())),
        })
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(ObError::NotConnected(_)) => {
            error(StatusCode::CONFLICT, "Connect your Claude or ChatGPT first")
        }
        Err(e) => bad(e),
    }
}

// ---- AI context ---------------------------------------------------------------------------------------------------
pub async fn contexts_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match ob::contexts::list_contexts(&api.db, &m.company_id).await {
        Ok(c) => ok(json!({ "contexts": c, "read_credits": ob::contexts::read_credits() })),
        Err(e) => bad(e),
    }
}

pub async fn contexts_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let who = if m.user.email.is_empty() {
        "you".to_owned()
    } else {
        m.user.email.clone()
    };
    let db = &api.db;
    let b = body(&b);
    let r: Result<Value, ObError> = async {
        Ok(match b["action"].as_str().unwrap_or("") {
            "save" => ob::contexts::save_context(db, ws, &obj(&b["context"]), &who).await?,
            "delete" => ob::contexts::delete_context(db, ws, &js_string(&b["id"])).await?,
            "icp_questions" => ob::contexts::icp_questions(db, ws, &b).await?,
            "icp_generate" => ob::contexts::icp_generate(db, ws, &b).await?,
            "icp_save" => ob::contexts::icp_save(db, ws, &b, &who).await?,
            "website" => ob::contexts::website_context(db, ws, &b).await?,
            "use" => {
                ob::contexts::use_in_table(db, ws, &js_string(&b["id"]), &js_string(&b["table_id"]))
                    .await?
            }
            _ => return Err(ObError::Say("Unknown action".into())),
        })
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => {
            let msg = e.to_string();
            let low = msg.to_lowercase();
            let offline = ["not installed", "not signed in", "not connected"]
                .iter()
                .any(|x| low.contains(x));
            if offline {
                error(
                    StatusCode::BAD_REQUEST,
                    "Connect your Claude in Settings to generate this",
                )
            } else {
                bad(msg)
            }
        }
    }
}

// ---- Segments -----------------------------------------------------------------------------------------------------
pub async fn segments_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let table = if b["table_id"].is_null() {
        String::new()
    } else {
        s(&b["table_id"])
    };
    let r: Result<Value, ObError> = async {
        if table_owner(&api, &table).await.as_deref() != Some(ws) {
            return Err(ObError::Say("Unknown table".into()));
        }
        match b["action"].as_str() {
            Some("propose") => ob::segments::propose_segments(&api.db, &table).await,
            Some("save") => {
                let who = if m.user.email.is_empty() { "you".to_owned() } else { m.user.email.clone() };
                let segs = b["segments"].as_array().cloned().unwrap_or_default();
                Ok(json!({ "views": ob::segments::save_segments(&api.db, &table, &segs, &who).await? }))
            }
            _ => Err(ObError::Say("Unknown action".into())),
        }
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}

// ---- Review -------------------------------------------------------------------------------------------------------
pub async fn review_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    // ?play=<id>: that play's campaign plan alone, even with no drafts waiting; null if none.
    if let Some(play) = q.get("play").filter(|p| !p.is_empty()) {
        let db = &api.db;
        let p: Option<(String, String, String)> = sqlx::query_as(
            "select id::text, name, workspace_id::text from plays where id = $1::uuid",
        )
        .bind(play)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        let Some((pid, name, _)) = p.filter(|p| p.2 == ws) else {
            return error(StatusCode::NOT_FOUND, "Not found");
        };
        let r = async {
            let plan = match ob::campaign::get_plan(db, ws, &format!("play:{play}")).await? {
                Some(plan) => ob::campaign::plan_view(db, &plan).await?,
                None => Value::Null,
            };
            let table: Option<String> = sqlx::query_scalar("select r.table_id::text from play_runs r where r.play_id = $1::uuid and r.table_id is not null order by r.created_at desc limit 1")
                .bind(play)
                .fetch_optional(db)
                .await
                .ok()
                .flatten();
            let has_offer = !ob::offer::list_offers(db, ws).await?.is_empty();
            Ok::<_, ObError>(json!({ "play": { "id": pid, "name": name }, "plan": plan, "table_id": table, "has_offer": has_offer }))
        }
        .await;
        return match r {
            Ok(v) => ok(v),
            Err(e) => {
                super::public::public_error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())
            }
        };
    }
    match ob::views::review_inbox(&api.db, ws).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// What the campaign-writing and sending parts of Outbound add to Review; until they're in Rust these answer this.
const LATER: &str = "That action isn't available yet";

pub async fn review_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    let r: Result<Value, ObError> = async {
        let action = b["action"].as_str().unwrap_or("");
        match action {
            "skip" | "unskip" => {
                let row = s(&b["row_id"]);
                let owner: String = sqlx::query_scalar("select t.workspace_id::text from rows r join tables t on t.id = r.table_id where r.id::text = $1")
                    .bind(&row)
                    .fetch_one(db)
                    .await?;
                if owner != ws {
                    return Err(ObError::Say("Not found".into()));
                }
                if action == "unskip" {
                    ob::views::unskip(db, &row).await?;
                } else {
                    ob::views::skip(db, &row, b["reason"].as_str()).await?;
                }
                Ok(json!({ "ok": true }))
            }
            "resume_held" => {
                let kind = if b["kind"] == "segment" { "segment" } else { "play" };
                ob::r#loop::resume_held(db, ws, kind, &s(&b["key"])).await
            }
            "skip_many" | "unskip_many" => {
                let ids: Vec<String> = b["row_ids"].as_array().map(|a| a.iter().map(js_string).collect()).unwrap_or_default();
                ob::views::skip_many(db, ws, &ids, b["reason"].as_str(), action == "unskip_many").await
            }
            "start" => ob::send::start_campaign(db, ws, &js_string(&b["app"]), &s(&b["campaign_id"])).await,
            "new_campaign" => ob::send::new_campaign(db, ws, &js_string(&b["app"]), &s(&b["name"])).await,
            // The campaign plan, the first review.
            "plan_make" => {
                let table = s(&b["table_id"]);
                let owner: String = sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
                    .bind(&table)
                    .fetch_one(db)
                    .await?;
                if owner != ws {
                    return Err(ObError::Say("Not found".into()));
                }
                let plan = ob::campaign::make_plan(db, ws, &table, b["offer_id"].as_str(), None).await?;
                ob::campaign::plan_view(db, &plan).await
            }
            "plan_save" => ob::campaign::save_plan(db, ws, &js_string(&b["plan_id"]), &json!({ "thesis": b["thesis"], "variants": b["variants"] })).await,
            "plan_approve" => ob::campaign::approve_plan(db, ws, &js_string(&b["plan_id"])).await,
            "plan_changes" => ob::campaign::ask_changes(db, ws, &js_string(&b["plan_id"]), &s(&b["note"])).await.map(|_| json!({ "ok": true })),
            "email_save" => ob::campaign::save_email_edit(db, ws, &js_string(&b["row_id"]), &b["email"]).await,
            _ => {
                let table = s(&b["table_id"]);
                let owner: String = sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
                    .bind(&table)
                    .fetch_one(db)
                    .await?;
                if owner != ws {
                    return Err(ObError::Say("Not found".into()));
                }
                let rows = b["rows"].as_array().cloned().unwrap_or_default();
                ob::views::approve(db, ws, &table, &s(&b["app"]), &b["campaign"], &rows).await
            }
        }
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}

// ---- Results, Home, one record ------------------------------------------------------------------------------------
pub async fn results_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match ob::views::results(&api.db, &m.company_id).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// One answer per company shared for 60 s (about 10 queries, several screens ask at once); `?fresh=1` skips it.
static SUMMARY: std::sync::LazyLock<
    std::sync::Mutex<HashMap<String, (std::time::Instant, Value)>>,
> = std::sync::LazyLock::new(Default::default);

pub async fn summary_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let fresh = q.get("fresh").map(String::as_str) == Some("1");
    let hit = SUMMARY.lock().expect("lock").get(&ws).cloned();
    if !fresh
        && let Some((at, v)) = hit
        && at.elapsed() < std::time::Duration::from_secs(60)
    {
        return ok(v);
    }
    match ob::views::summary(&api.db, &ws).await {
        Ok(v) => {
            let mut memo = SUMMARY.lock().expect("lock");
            if memo.len() > 500 {
                memo.clear();
            }
            memo.insert(ws, (std::time::Instant::now(), v.clone()));
            ok(v)
        }
        Err(e) => {
            SUMMARY.lock().expect("lock").remove(&ws);
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": e.to_string(), "offline": true })),
            )
                .into_response()
        }
    }
}

pub async fn record_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    match ob::views::record_page(&api.db, &m.company_id, &id).await {
        Ok(Some(v)) => ok(v),
        Ok(None) => error(StatusCode::NOT_FOUND, "Not found"),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ---- Plays --------------------------------------------------------------------------------------------------------
use super::outbound_ops::NOT_BUILDER;

pub async fn plays_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let db = &api.db;
    // ?templates=1: the ready plays a customer can add, with what each needs.
    if q.get("templates").is_some_and(|v| !v.is_empty()) {
        let list: Vec<Value> = templates::all()
            .iter()
            .filter(|t| !t.hidden)
            .map(|t| {
                let fields: Vec<&str> = t.questions.iter().filter_map(|x| x["field"].as_str()).collect();
                json!({ "key": t.key, "name": t.name, "job": t.job, "description": t.description, "trigger": plays::trigger_label(&t.trigger, Some(&t.key)),
                    "needs": t.needs, "uses": ob::needs::template_needs(&fields) })
            })
            .collect();
        return ok(json!({ "templates": list }));
    }
    let r: Result<Value, ObError> = async {
        let list = plays::list_plays(db, ws).await?;
        let inbox = ob::views::review_inbox(db, ws).await?;
        let mut review: HashMap<String, usize> = HashMap::new();
        for g in inbox["groups"].as_array().into_iter().flatten() {
            if truthy(&g["play_id"]) {
                *review.entry(s(&g["play_id"])).or_insert(0) += g["rows"].as_array().map_or(0, Vec::len);
            }
        }
        let res = ob::views::results(db, ws).await?;
        let replies: HashMap<String, Value> = res["plays"].as_array().into_iter().flatten().map(|r| (s(&r["key"]), r.clone())).collect();
        let runs: Vec<(String, Option<i32>)> = sqlx::query_as(
            "select play_id::text, records_in from (select r.*, row_number() over (partition by r.play_id order by r.created_at desc) n from play_runs r join plays p on p.id = r.play_id
               where p.workspace_id::text = $1 and r.status = 'done') x where n <= 8 order by created_at",
        )
        .bind(ws)
        .fetch_all(db)
        .await?;
        let specs: HashMap<String, Value> = sqlx::query_as::<_, (String, Option<Value>)>("select id::text, coalesce(live_spec, spec) from plays where workspace_id::text = $1")
            .bind(ws)
            .fetch_all(db)
            .await?
            .into_iter()
            .map(|(id, sp)| (id, sp.unwrap_or(Value::Null)))
            .collect();
        let mut out = vec![];
        for p in list {
            let id = s(&p["id"]);
            let template = s(&p["template"]);
            let t = templates::get(&template).ok_or_else(|| ObError::Say(format!("Unknown play template {template}")))?;
            let spec = specs.get(&id).cloned().unwrap_or(Value::Null);
            let needs: Vec<String> = ob::needs::missing(&ob::needs::play_needs(db, ws, &spec).await?).iter().map(|n| n.name.clone()).collect();
            let entity = match spec["entity"].as_str() {
                Some(e @ ("person" | "company")) => json!(e),
                _ => json!(t.entity),
            };
            let trig = if p["live_trigger"].is_null() { &p["trigger"] } else { &p["live_trigger"] };
            let rr = replies.get(&id);
            let name = s(&p["name"]);
            let mut o = p.as_object().cloned().unwrap_or_default();
            o.insert("entity".into(), entity);
            o.insert("needs".into(), json!(needs));
            o.insert("trigger_label".into(), json!(plays::trigger_label(trig, Some(&template))));
            o.insert("job".into(), json!(t.job));
            o.insert("to_review".into(), json!(review.get(&id).copied().unwrap_or(0)));
            o.insert("sent".into(), rr.map_or(json!(0), |r| r["sent"].clone()));
            o.insert("replied".into(), rr.map_or(json!(0), |r| r["replied"].clone()));
            o.insert("history".into(), json!(runs.iter().filter(|r| r.0 == id).map(|r| r.1).collect::<Vec<_>>()));
            o.insert("finder".into(), json!((name == "Find contacts" && template == "websites") || (name == "Find accounts" && template == "tam")));
            out.push(Value::Object(o));
        }
        Ok(json!(out))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn plays_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.as_str();
    let db = &api.db;
    let b = body(&b);
    if truthy(&b["blank"]) {
        if !super::outbound_ops::can_build_plays(&api, &headers, &m).await {
            return error(StatusCode::FORBIDDEN, NOT_BUILDER);
        }
        let entity = if b["entity"] == "person" {
            "person"
        } else {
            "company"
        };
        return match gtm_areas::plays::builder::create_custom_play(db, ws, "New play", entity).await
        {
            Ok(id) => ok(json!({ "play_id": id })),
            Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    let key = if b["template"].is_null() {
        ob::agent::pick_template(&s(&b["describe"])).to_owned()
    } else {
        s(&b["template"])
    };
    let Some(t) = templates::get(&key) else {
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("Unknown play template {key}"),
        );
    };
    if let Some(n) = &t.needs {
        return error(StatusCode::BAD_REQUEST, n);
    }
    let r: Result<Value, ObError> = async {
        let play = plays::create_play(db, ws, &key, None, &Map::new()).await?;
        let id = s(&play["id"]);
        let opening =
            truthy(&b["describe"]).then(|| gtm_areas::toolkit::js::slice(&s(&b["describe"]), 500));
        ob::agent::create_play_thread(db, ws, &id, opening.as_deref()).await?;
        Ok(json!({ "play_id": id }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

async fn own_play(api: &Api, ws: &str, id: &str) -> Option<Value> {
    let p: Option<Value> =
        sqlx::query_scalar("select to_jsonb(p) from plays p where id::text = $1")
            .bind(id)
            .fetch_optional(&api.db)
            .await
            .ok()
            .flatten();
    p.filter(|p| s(&p["workspace_id"]) == ws)
}
fn credit() -> gtm_engine::credits::Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| gtm_engine::credits::Credits::new(v).ok())
        .unwrap_or_default()
}
fn as_columns(spec: &Value) -> Vec<gtm_engine::ColumnRecord> {
    spec["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| gtm_engine::ColumnRecord {
            id: uuid::Uuid::nil(),
            table_id: uuid::Uuid::nil(),
            key: s(&c["key"]),
            name: s(&c["name"]),
            kind: s(&c["kind"]),
            config: if c["config"].is_null() {
                json!({})
            } else {
                c["config"].clone()
            },
            run_condition: None,
            depends_on: vec![],
            position: 0,
            version: 0,
        })
        .collect()
}
/// Node `columns.estimate(ws, step, 10).up` for the canvas: the most a 10-row test of one step can cost.
fn test_credits(c: &gtm_engine::ColumnRecord, cr: gtm_engine::credits::Credits) -> f64 {
    let usd = match c.kind.as_str() {
        "enrichment" => {
            let op = s(&c.config["op"]);
            gtm_engine::registry::get_operation(&op).map_or(0., |o| o.usd_for(&c.config["input"]))
        }
        "research" => gtm_engine::credits::RESEARCH_USD,
        "judge" => gtm_engine::credits::JUDGE_USD,
        _ => 0.,
    } * 10.;
    if usd > 0. {
        (usd / cr.credit_usd * 1e4).round() / 1e4
    } else {
        0.
    }
}

/// Where the webhook is called from outside: PUBLIC_URL, else the request's own origin.
fn webhook_origin(api: &Api, headers: &HeaderMap) -> String {
    // PUBLIC_URL set: the app's publicUrl() (that address when it's a plain http(s) origin, else APP_URL).
    if std::env::var("PUBLIC_URL").is_ok_and(|u| !u.is_empty()) {
        return gtm_areas::b::urls::public_url();
    }
    // Otherwise the address the person is on. The app takes its own listening address (new URL(req.url).origin,
    // "http://localhost:<port>"), which a caller from outside can't reach; this is an intended difference.
    match headers.get("host").and_then(|h| h.to_str().ok()) {
        Some(h) => format!(
            "{}://{h}",
            if headers
                .get("x-forwarded-proto")
                .is_some_and(|p| p.as_bytes() == b"https")
            {
                "https"
            } else {
                "http"
            }
        ),
        None => api.app_url.clone(),
    }
}

pub async fn play_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let Some(p) = own_play(&api, &ws, &id).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let db = &api.db;
    let r: Result<Value, ObError> = async {
        let template = s(&p["template"]);
        let t = templates::get(&template).ok_or_else(|| ObError::Say(format!("Unknown play template {template}")))?;
        let thread: Option<String> = sqlx::query_scalar("select id::text from agent_threads where play_id::text = $1 order by created_at desc limit 1")
            .bind(&id)
            .fetch_optional(db)
            .await?;
        let versions: Vec<Value> = sqlx::query_scalar("select to_jsonb(x) from (select version, name, created_at from play_versions where play_id::text = $1 order by version desc) x")
            .bind(&id)
            .fetch_all(db)
            .await?;
        let segment: Option<Value> = match p["trigger"]["segment_id"].as_str() {
            Some(sid) if !sid.is_empty() => sqlx::query_scalar("select jsonb_build_object('id', id, 'name', name, 'kind', kind) from segments where id::text = $1")
                .bind(sid)
                .fetch_optional(db)
                .await?,
            _ => None,
        };
        let runs = plays::play_runs(db, &id).await?;
        let cr = credit();
        let cols = as_columns(&p["spec"]);
        let limit = p["spec"]["source"]["limit"].as_i64().unwrap_or(25);
        let mut by_run = Map::new();
        for r in runs.iter().filter(|r| truthy(&r["table_id"])).take(20) {
            by_run.insert(s(&r["id"]), gtm_engine::credits::run_credits(db, &s(&r["table_id"]), cr).await?);
        }
        // Builders (an operator signed in) see credits: the estimate, per run, and the balance.
        let credits = if super::outbound_ops::current_operator(&api, &headers).await.is_some() {
            json!({
                "balance": super::outbound_ops::balance(db, &s(&p["workspace_id"])).await?,
                "estimate_test": gtm_engine::credits::estimate_steps(&cols, 10, cr)?,
                "estimate_run": gtm_engine::credits::estimate_steps(&cols, limit, cr)?,
                "by_run": by_run,
            })
        } else {
            Value::Null
        };
        let last_table = runs.iter().find(|r| truthy(&r["table_id"])).map(|r| s(&r["table_id"]));
        let mut counts = Map::new();
        if let Some(lt) = &last_table {
            let rows: Vec<(String, String, i32)> = sqlx::query_as(
                "select col.key, c.status, count(*)::int from cells c join columns col on col.id = c.column_id where c.table_id::text = $1 group by 1, 2",
            )
            .bind(lt)
            .fetch_all(db)
            .await?;
            for (k, st, n) in rows {
                let e = counts.entry(k).or_insert_with(|| json!({}));
                e[st] = json!(n);
            }
        }
        let mut per10 = Map::new();
        for c in &cols {
            // Email waterfalls price from the workspace's waterfall settings.
            let v = if c.kind == "waterfall" {
                ob::columns::estimate(db, &ws, "waterfall", &c.config, 10).await?["up"].clone()
            } else {
                gtm_areas::toolkit::js::jnum(test_credits(c, cr))
            };
            per10.insert(c.key.clone(), v);
        }
        let entity = if p["spec"]["entity"].is_null() { t.entity.clone() } else { s(&p["spec"]["entity"]) };
        let segments: Vec<Value> = audiences::list_segments(db, &ws)
            .await?
            .into_iter()
            .filter(|x| s(&x["kind"]) == entity)
            .map(|x| json!({ "id": x["id"], "name": x["name"], "kind": x["kind"], "count": x["count"] }))
            .collect();
        let tables: Vec<(String, String)> = sqlx::query_as(
            "select id::text, name from tables where workspace_id::text = $1 and play_run_id is null and deleted_at is null and (brief->>'sandbox_of') is null order by created_at desc limit 50",
        )
        .bind(&ws)
        .fetch_all(db)
        .await?;
        let mut other = vec![];
        for (tid, name) in tables {
            let cs = gtm_engine::tables::get_columns(db, &tid).await?;
            other.push(json!({ "id": tid, "name": name, "columns": cs.iter().map(|c| json!({ "key": c.key, "name": c.name })).collect::<Vec<_>>() }));
        }
        let needs = ob::needs::play_needs(db, &ws, &p["spec"]).await?;
        // What a test's source costs (dollars × 0.4, as the app has it).
        let src = p["spec"]["source"]["op"].as_str().map(str::to_owned).or_else(|| truthy(&p["spec"]["source"]["search"]).then(|| "company.search".to_owned()));
        let source_test = src.map_or(0., |o| gtm_engine::registry::get_operation(&o).map_or(0., |o| o.usd * 0.4));
        let icps: Vec<Value> = ob::icps::list_icps(db, &ws, false).await?.iter().map(|x| json!({ "id": x["id"], "name": x["name"] })).collect();
        // The play's ICP was edited after the play took its values.
        let icp_changed = match p["inputs"]["icp_id"].as_str().filter(|i| !i.is_empty() && *i != ob::icp_pick::NO_ICP) {
            Some(i) => match ob::icp_pick::icp_by_id(db, &ws, i).await? {
                Some(r) => {
                    let since = p["inputs"]["icp_at"].as_str().or(p["created_at"].as_str()).unwrap_or("");
                    let t = |x: &str| chrono::DateTime::parse_from_rfc3339(x).ok();
                    matches!((t(r["updated_at"].as_str().unwrap_or("")), t(since)), (Some(a), Some(b)) if a > b)
                }
                None => false,
            },
            None => false,
        };
        let question = plays::next_question(&p).map(|n| {
            let left = t.questions.iter().filter(|x| if x["field"] == "employees" { p["inputs"].get("employees_min").is_none() } else { p["inputs"].get(x["field"].as_str().unwrap_or("")).is_none() }).count();
            json!({ "field": n["field"], "question": n["question"], "options": n["options"], "multi": truthy(&n["multi"]), "free": truthy(&n["free"]), "why": n["why"], "left": left })
        });
        let price = json!({
            "test": gtm_areas::plays::price::play_price(db, &ws, &p, true).await.unwrap_or(Value::Null),
            "run": if p["live_spec"].is_null() { Value::Null } else { gtm_areas::plays::price::play_price(db, &ws, &p, false).await.unwrap_or(Value::Null) },
        });
        Ok(json!({
            "canvas": { "table_id": last_table, "counts": counts, "test_credits": per10, "source_test": gtm_areas::toolkit::js::jnum(source_test), "segments": segments, "tables": other },
            "icps": icps, "icp_changed": icp_changed,
            "play": { "id": p["id"], "name": p["name"], "status": p["status"], "version": p["version"], "template": t.key, "job": t.job, "description": t.description, "entity": entity,
                      "inputs": p["inputs"], "trigger": p["trigger"], "live_trigger": p["live_trigger"], "next_run_at": p["next_run_at"], "spec": p["spec"], "live_spec": p["live_spec"], "updated_at": p["updated_at"] },
            "trigger_label": plays::trigger_label(&p["trigger"], Some(&template)), "segment": segment, "ready": plays::next_question(&p).is_none(),
            "question": question,
            "changed": p["version"].as_i64().unwrap_or(0) > 0 && p["spec"] != p["live_spec"],
            "webhook_url": format!("{}/api/outbound/hooks/{}", webhook_origin(&api, &headers), js_string(&p["webhook_token"])),
            "thread_id": thread, "runs": runs, "versions": versions, "credits": credits, "price": price,
            "needs": needs.iter().map(ob::needs::Need::json).collect::<Vec<_>>(),
        }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn play_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.clone();
    let Some(p) = own_play(&api, &ws, &id).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let db = &api.db;
    let b = body(&b);
    let action = b["action"].as_str().unwrap_or("");
    // One set-up answer (the question card): the option's text, or the customer's own words for a free one.
    if action == "answer" {
        let field = b["field"].as_str().unwrap_or("");
        let t = templates::get(&s(&p["template"]));
        if !t.is_some_and(|t| {
            t.questions
                .iter()
                .any(|x| x["field"] == field && b["field"].is_string())
        }) {
            return error(StatusCode::BAD_REQUEST, "That question isn't on this play");
        }
        let v = match &b["value"] {
            Value::Array(a) => a.iter().map(js_string).collect::<Vec<_>>().join(", "),
            Value::Null => String::new(),
            x => gtm_areas::toolkit::js::trim(&js_string(x)).to_owned(),
        };
        if v.is_empty() {
            return error(StatusCode::BAD_REQUEST, "Pick or write an answer");
        }
        let mut patch = Map::new();
        patch.insert(field.into(), json!(v));
        return match gtm_areas::plays::answers::set_answers(db, &id, patch).await {
            Ok(_) => ok(json!({ "ok": true })),
            Err(e) => bad(e),
        };
    }
    // Who the play is for: an ICP id or "none". A customer may change it; the steps' who-fields follow.
    if action == "set_icp" {
        let mut patch = Map::new();
        patch.insert(
            "icp_id".into(),
            json!(if b["icp_id"].is_null() {
                String::new()
            } else {
                s(&b["icp_id"])
            }),
        );
        patch.insert("_refresh".into(), json!(true));
        return match gtm_areas::plays::answers::set_answers(db, &id, patch).await {
            Ok((play, ready, summary)) => {
                ok(json!({ "play": play, "ready": ready, "summary": summary }))
            }
            Err(e) => bad(e),
        };
    }
    if action == "edit" {
        // Canvas edits (Node `plays/canvas-edit`) come with the play builder's part.
        return error(StatusCode::BAD_REQUEST, LATER);
    }
    // A play runs without its sending tool, Slack or CRM connected: rows wait at that last step until it's connected.
    let rows = b["rows"].as_array().cloned();
    let r: Result<Value, ObError> = match action {
        "publish" => plays::publish_play(db, &id, b["version_name"].as_str())
            .await
            .map_err(Into::into),
        "pause" | "resume" => {
            plays::set_status(db, &id, if action == "pause" { "paused" } else { "live" })
                .await
                .map_err(Into::into)
        }
        "test" => plays::start_run(db, &id, true, "test", rows)
            .await
            .map_err(Into::into),
        "run" => {
            let trig = if b["rows"].is_null() || b["rows"] == false {
                "manual"
            } else {
                "csv"
            };
            plays::start_run(db, &id, false, trig, rows)
                .await
                .map_err(Into::into)
        }
        _ => return error(StatusCode::BAD_REQUEST, "Unknown action"),
    };
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}

pub async fn play_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    if own_play(&api, &m.company_id, &id).await.is_none() {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let r = async {
        sqlx::query("delete from tables where play_run_id in (select id from play_runs where play_id::text = $1)").bind(&id).execute(&api.db).await?;
        sqlx::query("delete from plays where id::text = $1").bind(&id).execute(&api.db).await?;
        Ok::<_, sqlx::Error>(())
    }
    .await;
    match r {
        Ok(()) => ok(json!({ "ok": true })),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn play_trace(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let table = q.get("table_id").cloned().unwrap_or_default();
    let row = q.get("row_id").cloned().unwrap_or_default();
    if table_owner(&api, &table).await.as_deref() != Some(m.company_id.as_str()) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    match plays::trace_row(&api.db, &table, &row).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ---- Runs, the report's buttons, cards ----------------------------------------------------------------------------
pub async fn runs_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    let mut args = Map::new();
    for k in ["table_id", "column_keys", "row_ids", "only_missing"] {
        if let Some(v) = b.get(k).filter(|v| !v.is_null()) {
            args.insert(k.into(), v.clone());
        }
    }
    let ctx = gtm_tools::Ctx {
        db: &api.db,
        workspace_id: m.company_id.clone(),
        actor: gtm_tools::Actor::Ui,
        builder: false,
        who: None,
    };
    match gtm_tools::run("run_columns", &Value::Object(args), &ctx).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::BAD_REQUEST, &e),
    }
}

pub async fn runs_delete(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    let table = s(&b["table_id"]);
    if table_owner(&api, &table).await.as_deref() != Some(m.company_id.as_str()) {
        return error(StatusCode::BAD_REQUEST, "Unknown table");
    }
    let runs: Vec<String> = match sqlx::query_scalar(
        "select id::text from runs where table_id::text = $1 and status = 'running'",
    )
    .bind(&table)
    .fetch_all(&api.db)
    .await
    {
        Ok(r) => r,
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    for r in &runs {
        if let Err(e) = gtm_engine::runs::cancel_run(&api.db, r).await {
            return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
        }
    }
    ok(json!({ "stopped": runs.len() }))
}

pub async fn actions_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    let table = s(&b["table_id"]);
    if table_owner(&api, &table).await.as_deref() != Some(m.company_id.as_str()) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let thread: Option<String> = sqlx::query_scalar("select id::text from agent_threads where table_id::text = $1 order by created_at desc limit 1")
        .bind(&table)
        .fetch_optional(&api.db)
        .await
        .ok()
        .flatten();
    let action = js_string(&b["action"]);
    match gtm_engine::report::perform_action(&api.db, &table, &action, "ui").await {
        Ok(out) => {
            if let Some(t) = thread {
                let label = if b["label"].is_null() {
                    action.clone()
                } else {
                    s(&b["label"])
                };
                for (role, text) in [("user", json!(label)), ("assistant", out["text"].clone())] {
                    let _ = sqlx::query("insert into agent_messages (thread_id, role, content) values ($1::uuid, $2, $3)")
                        .bind(&t)
                        .bind(role)
                        .bind(json!([{ "type": "text", "text": text }]))
                        .execute(&api.db)
                        .await;
                }
            }
            ok(out)
        }
        Err(e) => bad(e),
    }
}

pub async fn cards_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.as_str();
    let r = async {
        Ok::<_, ObError>(json!({ "cards": ob::rules::list_cards(&api.db, ws, q.contains_key("all")).await?, "thresholds": ob::rules::get_thresholds(&api.db, ws).await? }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

pub async fn cards_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    let ws = m.company_id.as_str();
    let b = body(&b);
    let r: Result<Value, ObError> = match b["action"].as_str().unwrap_or("") {
        "thresholds" => ob::rules::save_thresholds(&api.db, ws, &obj(&b["thresholds"]))
            .await
            .map(|t| json!({ "thresholds": t })),
        "check" => ob::rules::evaluate(&api.db, ws, chrono::Utc::now())
            .await
            .map(|f| json!({ "fired": f.len() })),
        a => ob::rules::act_on_card(&api.db, ws, &js_string(&b["id"]), a).await,
    };
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}
