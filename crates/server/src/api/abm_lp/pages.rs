//! Pages and their versions: `/api/abm/lp/pages*` (list, one page's model, save, publish, versions per audience and
//! per company, write, brief, slug) and the gallery previews (`/api/abm/lp/designs/<key>/preview`,
//! `/api/abm/lp/templates/<key>/preview`).

use super::{MAX, Need, handle, html, member, not_found, qget};
use crate::api::Api;
use axum::{
    Router,
    body::Bytes,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, Method},
    response::Response,
    routing::{get, post, put},
};
use gtm_areas::abm_lp::{base, pages as P, proof, serve, stats};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};

pub fn add(mut r: Router<Api>, sw: &dyn Fn(&str) -> bool) -> Router<Api> {
    if sw("/api/abm/lp/pages") {
        r = r.route("/api/abm/lp/pages", get(list).post(create));
    }
    if sw("/api/abm/lp/pages/[id]") {
        r = r.route(
            "/api/abm/lp/pages/{id}",
            get(one).put(save).patch(save).delete(remove),
        );
    }
    if sw("/api/abm/lp/pages/[id]/approve-all") {
        r = r.route("/api/abm/lp/pages/{id}/approve-all", post(approve_all));
    }
    if sw("/api/abm/lp/pages/[id]/audience") {
        r = r.route(
            "/api/abm/lp/pages/{id}/audience",
            post(audience_add).put(audience_order),
        );
    }
    if sw("/api/abm/lp/pages/[id]/audience/[vid]") {
        r = r.route(
            "/api/abm/lp/pages/{id}/audience/{vid}",
            axum::routing::patch(audience_edit).delete(audience_remove),
        );
    }
    if sw("/api/abm/lp/pages/[id]/brief") {
        r = r.route("/api/abm/lp/pages/{id}/brief", post(brief));
    }
    if sw("/api/abm/lp/pages/[id]/publish") {
        r = r.route("/api/abm/lp/pages/{id}/publish", post(publish));
    }
    if sw("/api/abm/lp/pages/[id]/slug") {
        r = r.route("/api/abm/lp/pages/{id}/slug", get(slug));
    }
    if sw("/api/abm/lp/pages/[id]/versions/[accountId]") {
        r = r.route(
            "/api/abm/lp/pages/{id}/versions/{account}",
            put(company_version),
        );
    }
    if sw("/api/abm/lp/pages/[id]/write") {
        r = r.route("/api/abm/lp/pages/{id}/write", post(write));
    }
    if sw("/api/abm/lp/designs/[key]/preview") {
        r = r.route("/api/abm/lp/designs/{key}/preview", get(design_preview));
    }
    if sw("/api/abm/lp/templates/[key]/preview") {
        r = r.route("/api/abm/lp/templates/{key}/preview", get(template_preview));
    }
    r
}

/// `Array.isArray(x) ? x.slice(0, n).map(String) : undefined`.
fn ids(v: &Value, n: usize) -> Option<Vec<String>> {
    v.as_array()
        .map(|a| a.iter().take(n).map(base::js_str).collect())
}

async fn list(State(api): State<Api>, method: Method, headers: HeaderMap, body: Bytes) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            let pages = P::list_pages(&lp, &m.company_id).await?;
            let (brand, views) = tokio::join!(
                serve::brand_of(&lp, &m.company_id),
                stats::views_by_page(&lp, &m.company_id)
            );
            Ok(json!({ "pages": pages, "brand": brand, "views": views? }))
        },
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
    handle(
        &api,
        "/api/abm/lp/pages",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move { Ok(json!({ "page": P::create_page(&lp, &m.company_id, &b).await? })) },
    )
    .await
}

/// The whole page model on open (Node `GET /api/abm/lp/pages/[id]`).
async fn one(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/pages/[id]", &method, &headers, &body, Need::View, MAX, |m, _| async move {
        let co = m.company_id.as_str();
        let page = P::get_page(&lp, co, &id).await?;
        let versions = P::list_versions(&lp, co, &id).await?;
        let accounts = P::accounts_of(&lp, co).await?;
        let url = serve::base_url(&lp, co, &page).await?;
        let domain = serve::domain_of(&lp, co).await?;
        let forms = serve::forms_count(&lp, co, &id).await?;
        let brand = serve::brand_of(&lp, co).await;
        let stats0 = stats::page_stats(&lp, co, &id).await?;
        let proof = proof::usable_proof(&lp, co).await?;
        let ebooks = proof::list_ebooks(&lp, co).await?;
        let st = stats::with_meetings(&lp, co, stats0, &accounts).await?;
        let acc_ids: Vec<String> = accounts.iter().map(|a| base::js_str(&a["id"])).collect();
        let toks = base::tokens_for(&lp.db, &lp.env.tag_secret, co, &acc_ids).await?;
        let mut links = Map::new();
        for a in &acc_ids {
            links.insert(a.clone(), json!(format!("{url}?a={}", toks.get(a).map(base::js_str).unwrap_or_else(|| "undefined".into()))));
        }
        let accs: Vec<Value> = accounts
            .iter()
            .map(|a| {
                let mut o = a.as_object().cloned().unwrap_or_default();
                let n = o.remove("facts").and_then(|f| f.as_array().map(Vec::len)).unwrap_or(0);
                o.remove("emails");
                o.insert("facts".into(), json!(n));
                Value::Object(o)
            })
            .collect();
        let books: Map<String, Value> = ebooks.into_iter().map(|e| (base::js_str(&e["id"]), e)).collect();
        let mut out = json!({ "page": page, "versions": versions, "brand": brand, "stats": st, "accounts": accs, "url": url, "links": links,
            "domain": domain, "forms": forms, "proof": proof, "ebooks": books });
        if base::truthy(&page["site"]) {
            let tag = base::get_tag(&lp.db, co).await?;
            let h = url::Url::parse(&base::js_str(&page["site"]["url"])).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
            let allowed = tag["domains"].as_array().into_iter().flatten().map(base::js_str).any(|d| h == d || h.ends_with(&format!(".{d}")));
            out["tag"] = json!({ "seen": base::truthy(&tag["installedAt"]) || base::truthy(&tag["lastSeenAt"]), "personalize": tag["personalize"], "allowed": allowed });
        }
        Ok(out)
    })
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
    handle(&api, "/api/abm/lp/pages/[id]", &method, &headers, &body, Need::Edit, 400_000, |m, b| async move {
        Ok(json!({ "page": P::save_page(&lp, &m.company_id, &id, &b).await? }))
    })
    .await
}
async fn remove(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move {
            P::delete_page(&lp, &m.company_id, &id).await?;
            Ok(json!({ "ok": true }))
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
    handle(&api, "/api/abm/lp/pages/[id]/approve-all", &method, &headers, &body, Need::Edit, MAX, |m, b| async move {
        P::approve_all(&lp, &m.company_id, &id, ids(&b["accountIds"], 500)).await
    })
    .await
}
async fn audience_add(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience",
        &method,
        &headers,
        &body,
        Need::Edit,
        200_000,
        |m, b| async move { P::create_version(&lp, &m.company_id, &id, &b).await },
    )
    .await
}
async fn audience_order(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            let order = if b["order"].is_null() {
                json!([])
            } else {
                b["order"].clone()
            };
            P::reorder_versions(&lp, &m.company_id, &id, &order, &b["rev"]).await
        },
    )
    .await
}
async fn audience_edit(
    State(api): State<Api>,
    Path((id, vid)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience/[vid]",
        &method,
        &headers,
        &body,
        Need::Edit,
        200_000,
        |m, b| async move { P::update_version(&lp, &m.company_id, &id, &vid, &b).await },
    )
    .await
}
async fn audience_remove(
    State(api): State<Api>,
    Path((id, vid)): Path<(String, String)>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    // `Number(rev) || undefined`.
    let rev = qget(q.as_deref(), "rev")
        .map(|s| P::js_number(&json!(s)))
        .filter(|n| *n != 0.0 && !n.is_nan());
    let rev = rev.map_or(Value::Null, base::jnum);
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience/[vid]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move { P::delete_version(&lp, &m.company_id, &id, &vid, &rev).await },
    )
    .await
}
async fn brief(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/pages/[id]/brief", &method, &headers, &body, Need::Edit, MAX, |m, _| async move {
        Ok(json!({ "page": P::fill_from_brief(&lp, &m.company_id, &id).await? }))
    })
    .await
}
async fn publish(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/pages/[id]/publish", &method, &headers, &body, Need::Edit, MAX, |m, b| async move {
        Ok(json!({ "page": P::set_live(&lp, &m.company_id, &id, base::truthy(&b["live"])).await? }))
    })
    .await
}
async fn slug(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    let s = P::js_slice(&qget(q.as_deref(), "s").unwrap_or_default(), 100);
    handle(
        &api,
        "/api/abm/lp/pages/[id]/slug",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move { P::slug_check(&lp, &m.company_id, &id, &s).await },
    )
    .await
}
async fn company_version(
    State(api): State<Api>,
    Path((id, account)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/versions/[accountId]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            Ok(json!({ "version": P::edit_version(&lp, &m.company_id, &id, &account, &b).await? }))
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
        "/api/abm/lp/pages/[id]/write",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            P::start_writing(
                &lp,
                &m.company_id,
                &id,
                (base::truthy(&b["sample"]), base::truthy(&b["rest"])),
                ids(&b["accountIds"], 200),
            )
            .await
        },
    )
    .await
}

const PREVIEW_HEADERS: [(&str, &str); 3] = [
    ("x-robots-tag", "noindex"),
    ("cache-control", "private, max-age=60"),
    (
        "content-security-policy",
        "script-src 'none'; frame-ancestors 'self'",
    ),
];
/// A full-page design for this customer (any member of the company).
async fn design_preview(
    State(api): State<Api>,
    Path(key): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    let m = match member(&api, &headers, Need::NoAgent).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !L::designs::design_keys().contains(&key.as_str()) {
        return not_found();
    }
    let lp = &api.lp;
    let (seed, brand) = tokio::join!(
        P::seed_of(lp, &m.company_id),
        serve::brand_of(lp, &m.company_id)
    );
    let mut page = L::designs::from_design(
        &key,
        &seed,
        chrono::Utc::now().timestamp_millis(),
        qget(q.as_deref(), "brand").as_deref() == Some("1"),
    );
    page["id"] = json!("preview");
    page["slug"] = json!(key);
    if qget(q.as_deref(), "top").as_deref() == Some("1") {
        let ss = page["sections"].as_array().cloned().unwrap_or_default();
        let h = ss.iter().position(|s| s["kind"] == "hero").unwrap_or(0);
        page["sections"] = json!(ss.into_iter().take(h + 2).collect::<Vec<_>>());
    }
    html(
        serve::render_page(&page, &brand, &json!({ "values": null, "formAction": "#" })),
        &PREVIEW_HEADERS,
    )
}
/// A template for this customer (ABM view).
async fn template_preview(
    State(api): State<Api>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Response {
    let m = match member(&api, &headers, Need::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !L::lp::template_keys().contains(&key.as_str()) {
        return not_found();
    }
    let lp = &api.lp;
    let (seed, brand) = tokio::join!(
        P::seed_of(lp, &m.company_id),
        serve::brand_of(lp, &m.company_id)
    );
    let mut page = L::lp::from_template(&key, &seed, chrono::Utc::now().timestamp_millis());
    page["id"] = json!("preview");
    page["slug"] = json!(key);
    html(
        serve::render_page(&page, &brand, &json!({ "values": null, "formAction": "#" })),
        &PREVIEW_HEADERS,
    )
}
