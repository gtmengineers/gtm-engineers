//! ABM core routes (Node `app/api/abm/{accounts,people,settings,refresh,reports,overview}` on `pipeline/abm/http.ts`):
//! signed in, with the access the route needs on ABM; body over 100,000 → 413 "Too large", bad JSON → 400
//! "Bad request"; ABM's own errors → their status and words; anything else → 503 "That didn't work. Try again in a
//! minute." (details in our logs only).

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::abm::{self, Error, accounts, reports, settings};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(super) fn err(status: u16, v: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
        Json(v),
    )
        .into_response()
}

pub(super) async fn guard(
    api: &Api,
    headers: &HeaderMap,
    level: Access,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    if let Err(e) = m.require("abm", level) {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        return Err((status, [("content-type", "application/json")], e.body()).into_response());
    }
    Ok(m)
}

pub(super) fn body(b: &Bytes) -> Result<Value, Response> {
    body_up_to(b, 100_000)
}
fn body_up_to(b: &Bytes, max: usize) -> Result<Value, Response> {
    let t = String::from_utf8_lossy(b);
    if t.encode_utf16().count() > max {
        return Err(err(413, json!({ "error": "Too large" })));
    }
    if t.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&t).map_err(|_| err(400, json!({ "error": "Bad request" })))
}

pub(super) fn done(path: &str, r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(Error::Say(status, m, code)) => {
            let mut v = json!({ "error": m });
            if !code.is_empty() {
                v["code"] = json!(code);
            }
            err(status, v)
        }
        Err(e) => {
            eprintln!("abm route {path}: {e}");
            err(
                503,
                json!({ "error": "That didn't work. Try again in a minute." }),
            )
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
macro_rules! body {
    ($b:expr) => {
        match body(&$b) {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
}
pub(super) fn id40(id: &str) -> String {
    id.chars().take(40).collect()
}

/// GET /api/abm/accounts → { accounts }
pub async fn accounts_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let r = accounts::list(&api.db, &m.company_id)
        .await
        .map(|a| json!({ "accounts": a }));
    done("/api/abm/accounts", r)
}
/// POST /api/abm/accounts { picks: [{ entityId | domain, tier, owner }] }
pub async fn accounts_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    // Room for a full list of 2,000 picks.
    let b = match body_up_to(&b, 1_000_000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let picks = b["picks"].as_array().cloned().unwrap_or_default();
    done(
        "/api/abm/accounts",
        accounts::pick(&api.db, &m.company_id, &m.user.email, &picks).await,
    )
}
/// GET /api/abm/accounts/suggestions
pub async fn suggestions(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let r = async {
        let mut s = accounts::suggestions(&api.db, &m.company_id).await?;
        let st = settings::get(&api.db, &m.company_id).await?;
        s["caps"] = json!({ "tier1Max": st["tier1Max"], "listMin": st["listMin"], "listMax": st["listMax"] });
        s["owners"] = st["owners"].clone();
        s["me"] = json!(m.user.email);
        Ok(s)
    };
    done("/api/abm/accounts/suggestions", r.await)
}
/// GET /api/abm/accounts/{id}: the row, committee with coverage, timeline, what plays did, stage history.
pub async fn account_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let (db, co) = (&api.db, &m.company_id);
    let r = async {
        let a = accounts::get(db, co, &id40(&id)).await?;
        let aid = a["id"].as_str().unwrap_or("").to_owned();
        let people = accounts::committee_of(db, co, &aid).await?;
        let sigs = abm::signals::timeline(db, co, &aid, 100).await?;
        let actions: Vec<Value> = sqlx::query_scalar(&format!(
            "select jsonb_build_object('id', id, 'kind', kind, 'play', play, 'status', status, 'subject', subject, 'to_email', to_email,
               'created_at', {}, 'sent_at', {}, 'replied_at', {})
             from abm_actions where company_id = $1 and account_id = $2 order by created_at desc limit 50",
            abm::iso("created_at"),
            abm::iso("sent_at"),
            abm::iso("replied_at")
        ))
        .bind(co)
        .bind(&aid)
        .fetch_all(db)
        .await?;
        let history: Vec<Value> = sqlx::query_scalar(&format!(
            "select jsonb_build_object('stage', stage, 'at', {}) from abm_stage_history where company_id = $1 and account_id = $2 order by at",
            abm::iso("at")
        ))
        .bind(co)
        .bind(&aid)
        .fetch_all(db)
        .await?;
        let roles: Vec<Option<String>> = people
            .iter()
            .map(|p| p["role"].as_str().map(str::to_owned))
            .collect();
        let signals: Vec<Value> = sigs
            .into_iter()
            .map(|mut s| {
                let k = s["kind"].as_str().unwrap_or("").to_owned();
                s["label"] = json!(abm::score::kind_label(&k).map_or(k.clone(), str::to_owned));
                s
            })
            .collect();
        Ok(
            json!({ "account": a, "people": people, "coverage": accounts::coverage(&roles), "signals": signals, "actions": actions, "history": history }),
        )
    };
    done("/api/abm/accounts/[id]", r.await)
}
/// PATCH /api/abm/accounts/{id} { tier?, owner?, opportunity? }
pub async fn account_patch(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    done(
        "/api/abm/accounts/[id]",
        accounts::update(&api.db, &m.company_id, &id40(&id), &b).await,
    )
}
/// DELETE /api/abm/accounts/{id}: off the list (open drafts stop).
pub async fn account_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let _ = body!(b);
    let r = accounts::remove(&api.db, &m.company_id, &id40(&id))
        .await
        .map(|_| json!({ "ok": true }));
    done("/api/abm/accounts/[id]", r)
}
/// POST /api/abm/accounts/{id}/find-people { role } (paid).
pub async fn find_people(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let role = gtm_areas::toolkit::js::string(&if b["role"].is_null() {
        json!("")
    } else {
        b["role"].clone()
    });
    done(
        "/api/abm/accounts/[id]/find-people",
        accounts::find_people(&api.db, &m.company_id, &m.user.id, &id40(&id), &role).await,
    )
}
/// POST /api/abm/accounts/{id}/people { name, title, email, role }
pub async fn add_person(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let r = accounts::add_person(&api.db, &m.company_id, &id40(&id), &b)
        .await
        .map(|p| json!({ "person": p }));
    done("/api/abm/accounts/[id]/people", r)
}
/// PATCH /api/abm/people/{id} { role?, dnc?, left? }
pub async fn person_patch(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let r = accounts::set_person(&api.db, &m.company_id, &id40(&id), &b)
        .await
        .map(|_| json!({ "ok": true }));
    done("/api/abm/people/[id]", r)
}
/// GET /api/abm/settings → { settings, members, prices? (not for members) }
pub async fn settings_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let r = async {
        let st = settings::get(&api.db, &m.company_id).await?;
        let members: Vec<Value> = sqlx::query_scalar(
            "select jsonb_build_object('email', email, 'name', name) from members where workspace_id::text = $1 order by name",
        )
        .bind(&m.company_id)
        .fetch_all(&api.db)
        .await
        .unwrap_or_default();
        let mut out = json!({ "settings": st, "members": members });
        // GTM Engineers staff see the price list for ABM's paid steps; customers never see credits.
        if super::public::is_staff(&api.db, &m.user.email).await {
            let prices: Vec<Value> = sqlx::query_scalar(
                "select json_build_object('action_key', action_key, 'label', label, 'credits', credits::float8, 'unit', unit) from price_list where agent = 'abm' order by action_key",
            )
            .fetch_all(&api.db)
            .await
            .unwrap_or_default();
            out["prices"] = json!(prices);
        }
        Ok(out)
    };
    done("/api/abm/settings", r.await)
}
/// POST /api/abm/settings: what the screen changed.
pub async fn settings_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let r = match settings::save(&api.db, &m.company_id, &b).await {
        Ok(Ok(s)) => Ok(json!({ "settings": s })),
        Ok(Err(words)) => abm::say(400, words),
        Err(e) => Err(e),
    };
    done("/api/abm/settings", r)
}
/// POST /api/abm/refresh: refresh signals now, on the worker.
pub async fn refresh(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let _ = body!(b);
    let co = &m.company_id;
    let r = abm::enqueue(
        &api.db,
        "abm_signals_refresh",
        json!({ "companyId": co, "userId": m.user.id }),
        Some(format!("abm_refresh:{co}")),
    )
    .await
    .map(|_| json!({ "queued": true }));
    done("/api/abm/refresh", r)
}
/// GET /api/abm/reports?kind=friday|monday
pub async fn reports_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let r = if q.get("kind").map(String::as_str) == Some("friday") {
        reports::friday(&api.db, &m.company_id, false).await
    } else {
        reports::what_moved(&api.db, &m.company_id).await
    };
    done("/api/abm/reports", r)
}
/// GET /api/abm/overview: setup state, Monday "what moved" and the Friday numbers.
pub async fn overview(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let (db, co) = (&api.db, &m.company_id);
    let r = async {
        let crm: bool = sqlx::query_scalar(
            "select exists (select 1 from connections where company_id::text = $1 and tool_key in ('hubspot','salesforce') and status = 'active')",
        )
        .bind(co)
        .fetch_one(db)
        .await
        .unwrap_or(false);
        let (o, monday, fri) = tokio::try_join!(
            reports::overview(db, co),
            reports::what_moved(db, co),
            reports::friday(db, co, crm)
        )?;
        let mut o = o;
        o["monday"] = monday;
        o["friday"] = fri;
        Ok(o)
    };
    done("/api/abm/overview", r.await)
}
