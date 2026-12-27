//! Ads ↔ pages and 1:1 ads: `/api/abm/lp/pages/<id>/ads`, `/api/abm/lp/landing`, `/api/abm/lp/pages/<id>/crm`,
//! `/api/abm/oneads*`. Node: `app/api/abm/lp/{pages/[id]/ads,landing,pages/[id]/crm}`, `app/api/abm/oneads/**`.

use super::{MAX, Need, handle, member, not_found, qget};
use crate::api::Api;
use axum::{
    Router,
    body::Bytes,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use gtm_areas::abm_lp::{
    LpError, ads as A, ads_link as AL, base, crm, oneads as O, pages as P, serve,
};
use serde_json::{Map, Value, json};

pub fn add(mut r: Router<Api>, sw: &dyn Fn(&str) -> bool) -> Router<Api> {
    if sw("/api/abm/lp/pages/[id]/ads") {
        r = r.route("/api/abm/lp/pages/{id}/ads", get(board).post(change));
    }
    if sw("/api/abm/lp/landing") {
        r = r.route("/api/abm/lp/landing", get(landing).post(landing_set));
    }
    if sw("/api/abm/lp/pages/[id]/crm") {
        r = r.route("/api/abm/lp/pages/{id}/crm", post(to_crm));
    }
    if sw("/api/abm/oneads") {
        r = r.route("/api/abm/oneads", get(masters).post(create));
    }
    if sw("/api/abm/oneads/[id]") {
        r = r.route("/api/abm/oneads/{id}", get(one).put(save));
    }
    if sw("/api/abm/oneads/[id]/approve-all") {
        r = r.route("/api/abm/oneads/{id}/approve-all", post(approve_all));
    }
    if sw("/api/abm/oneads/[id]/picture") {
        r = r.route("/api/abm/oneads/{id}/picture", post(picture));
    }
    if sw("/api/abm/oneads/[id]/preview") {
        r = r.route("/api/abm/oneads/{id}/preview", get(preview));
    }
    if sw("/api/abm/oneads/[id]/versions/[accountId]") {
        r = r.route("/api/abm/oneads/{id}/versions/{account}", put(version));
    }
    if sw("/api/abm/oneads/[id]/write") {
        r = r.route("/api/abm/oneads/{id}/write", post(write));
    }
    r
}

/// `String(v ?? "").slice(0, n)`.
fn s(v: &Value, n: usize) -> String {
    P::js_slice(&base::js_str(v), n)
}

// ---- Ads → pages -----------------------------------------------------------------------------------------------------------
async fn board(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/ads",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move { A::ads_board(&lp, &m.company_id, &id).await },
    )
    .await
}
async fn change(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/ads",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            let b = if b.is_null() { json!({}) } else { b };
            A::change_ads(&lp, &m.company_id, &id, &b).await
        },
    )
    .await
}

// ---- the "Lands on" picker -------------------------------------------------------------------------------------------------
async fn landing(
    State(api): State<Api>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    let id = qget(q.as_deref(), "page").filter(|p| !p.is_empty());
    let acc = qget(q.as_deref(), "account")
        .map(|a| P::js_slice(&a, 60))
        .filter(|a| !a.is_empty());
    handle(
        &api,
        "/api/abm/lp/landing",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            let Some(id) = id else {
                return Ok(json!({ "pages": AL::landing_choices(&lp, &m.company_id).await? }));
            };
            let id = P::js_slice(&id, 60);
            let p = P::get_page(&lp, &m.company_id, &id).await?;
            let brand = serve::brand_of(&lp, &m.company_id).await;
            let vs = match &acc {
                Some(_) => P::list_versions(&lp, &m.company_id, &id).await?,
                None => vec![],
            };
            let company = acc
                .as_ref()
                .and_then(|a| vs.iter().find(|v| v["accountId"] == json!(a)))
                .map_or(Value::Null, |v| {
                    json!(if v["status"] == "approved" {
                        "approved"
                    } else {
                        "draft"
                    })
                });
            let mut page = Map::new();
            for k in [
                "id", "name", "status", "sections", "parts", "seo", "holdout",
            ] {
                // JSON drops a missing holdout / seo (undefined), keeps everything else.
                if let Some(v) = p.get(k) {
                    page.insert(k.into(), v.clone());
                }
            }
            page.insert(
                "versions".into(),
                if p["versions"].is_null() {
                    json!([])
                } else {
                    p["versions"].clone()
                },
            );
            Ok(json!({ "company": company, "page": page, "brand": brand }))
        },
    )
    .await
}
async fn landing_set(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/landing", &method, &headers, &body, Need::Edit, MAX, |m, b| async move {
        let co = &m.company_id;
        if base::truthy(&b["campaign"]) {
            let kind = if b["campaign"]["kind"] == "abm" { "abm" } else { "linkedin" };
            let target = b.get("target").cloned().unwrap_or(Value::Null);
            return AL::set_landing(&lp, co, &AL::CampaignRef { kind: kind.into(), id: s(&b["campaign"]["id"], 60) }, &target).await;
        }
        let opt = |v: &Value, n: usize| if base::truthy(v) { json!(s(v, n)) } else { Value::Null };
        if base::truthy(&b["link"]) {
            let l = &b["link"];
            let t = l.get("target").cloned().unwrap_or(Value::Null);
            let c = json!({ "name": s(&l["name"], 120), "id": s(&l["id"], 60), "accountId": opt(&l["accountId"], 60) });
            return Ok(json!({ "url": AL::link_for(&lp, co, &t, &c, None).await? }));
        }
        if base::truthy(&b["default"]) {
            let d = &b["default"];
            let c = json!({ "name": s(&d["name"], 120), "id": s(&d["id"], 60), "accountId": opt(&d["accountId"], 60), "industry": opt(&d["industry"], 80) });
            return Ok(json!({ "url": AL::default_landing(&lp, co, &c).await? }));
        }
        Err(LpError::new(400, "Pick the campaign"))
    })
    .await
}

// ---- Send to CRM ------------------------------------------------------------------------------------------------------------
async fn to_crm(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/crm",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            let ids = if b["accountIds"].is_array() {
                b["accountIds"].clone()
            } else {
                json!([])
            };
            crm::send_links_to_crm(&lp, &m.company_id, &id, &ids).await
        },
    )
    .await
}

// ---- 1:1 ads ---------------------------------------------------------------------------------------------------------------
async fn masters(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move { Ok(json!({ "masters": O::list_masters(&lp, &m.company_id).await? })) },
    )
    .await
}
async fn create(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/oneads", &method, &headers, &body, Need::Edit, MAX, |m, b| async move {
        Ok(json!({ "master": O::create_master(&lp, &m.company_id, &b).await? }))
    })
    .await
}
async fn one(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            let co = &m.company_id;
            let master = O::get_master(&lp, co, &id).await?;
            let versions = O::list_versions(&lp, co, &id).await?;
            let accounts: Vec<Value> = P::accounts_of(&lp, co)
                .await?
                .into_iter()
                .map(|mut a| {
                    let n = a["facts"].as_array().map_or(0, Vec::len);
                    if let Some(o) = a.as_object_mut() {
                        o.shift_remove("facts");
                        o.insert("facts".into(), json!(n));
                    }
                    a
                })
                .collect();
            Ok(json!({ "master": master, "versions": versions, "accounts": accounts }))
        },
    )
    .await
}
async fn save(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            Ok(json!({ "master": O::save_master(&lp, &m.company_id, &id, &b).await? }))
        },
    )
    .await
}
async fn approve_all(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]/approve-all",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move { O::approve_all(&lp, &m.company_id, &id).await },
    )
    .await
}
async fn picture(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]/picture",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move {
            Ok(json!({ "master": O::start_picture(&lp, &m.company_id, &m.user.id, &id).await? }))
        },
    )
    .await
}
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
    let account = qget(q.as_deref(), "account");
    let size = if qget(q.as_deref(), "size").as_deref() == Some("square") {
        "square"
    } else {
        "wide"
    };
    match O::preview(&api.lp, &m.company_id, &id, account.as_deref(), size).await {
        Ok(b) => (
            StatusCode::OK,
            [
                ("content-type", "image/jpeg"),
                ("cache-control", "private, no-store"),
            ],
            b,
        )
            .into_response(),
        Err(_) => not_found(),
    }
}
async fn version(
    State(api): State<Api>,
    Path((id, account)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]/versions/[accountId]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            Ok(json!({ "version": O::edit_version(&lp, &m.company_id, &id, &account, &b).await? }))
        },
    )
    .await
}
async fn write(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/oneads/[id]/write",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            let ids: Vec<String> = b["accountIds"]
                .as_array()
                .map(|a| a.iter().take(200).map(base::js_str).collect())
                .unwrap_or_default();
            O::write_versions(&lp, &m.company_id, &id, base::truthy(&b["rest"]), &ids).await
        },
    )
    .await
}
