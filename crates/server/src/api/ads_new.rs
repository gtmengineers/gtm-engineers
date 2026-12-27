//! The newer Ads and Creatives routes (Node `app/api/ads/{library,meta,brand,set}`): the LinkedIn ad library, the Meta
//! view, Protect my brand name, and creative sets.

use super::ads_google::member_on;
use super::ads_keys::{HEX, s, some};
use super::origin::{allowed_origin, refuse};
use super::public::public_message;
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::ads::brand_watch;
use gtm_areas::ads::make::{self as m, BrandLook, Fonts};
use gtm_areas::gads::keys::provider;
use gtm_areas::gads::make::MakeAd;
use gtm_areas::toolkit::js;
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Real LinkedIn ads from well-known B2B companies, one list for every workspace (the app's own file, byte for byte).
static LIBRARY: &[u8] = include_bytes!("../../../../data/ad-library-linkedin.json");

/// GET /api/ads/library: members only (no agent check).
pub async fn library(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = api.member(&headers).await {
        return r;
    }
    let mut res = (StatusCode::OK, LIBRARY).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache"),
    );
    res
}

/// GET /api/ads/meta?range=7|30|90: the connection's state and every campaign in the picked ad account (read live).
pub async fn meta(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let mem = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let r = js::to_number(&json!(q.get("range").map_or("", String::as_str)));
    let range = if r == 7. || r == 90. { r as u32 } else { 30 };
    match gtm_areas::meta::overview::meta_overview(&api.meta, &mem.company_id, range).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(
            StatusCode::BAD_GATEWAY,
            &public_message(&e.message, "Couldn't read Meta Ads"),
        ),
    }
}

/// GET /api/ads/brand: who bids on your name, and your brand campaign if you have one.
pub async fn brand_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let mem = match member_on(&api, &headers, "ads", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match brand_watch::brand_view(&api.comp, &api.gads, &mem.company_id).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("ads brand {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load who bids on your name",
            )
        }
    }
}

/// POST /api/ads/brand {action: "check" | "plan"}: search Google for your name now (at cost, weekly from then on), or
/// a brand keyword plan in the keyword planner. Nothing spends on ads.
pub async fn brand_post(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let mem = match member_on(&api, &headers, "ads", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let co = &mem.company_id;
    let r = match b["action"].as_str() {
        Some("check") => brand_watch::check_now(&api.comp, co, &mem.user.id)
            .await
            .map(|c| json!({ "check": c })),
        Some("plan") => brand_watch::brand_plan(&api.comp, &api.gads, co, &mem.user.id)
            .await
            .map(|id| json!({ "planId": id })),
        _ => return error(StatusCode::BAD_REQUEST, "Unknown request"),
    };
    // Wallet refusals (402) don't happen here: credits are off on this server.
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(
            StatusCode::BAD_REQUEST,
            &public_message(&e, "Couldn't do that"),
        ),
    }
}

/// Sets per company in the last hour (the route's own limit, apart from Make an ad's).
static SET_HITS: LazyLock<Mutex<HashMap<String, Vec<i64>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
const SET_PER_HOUR: usize = 10;
const SET_MAX: usize = 42;
fn set_limited(company: &str) -> bool {
    if gtm_areas::own_computer() {
        return false;
    }
    let t = chrono::Utc::now().timestamp_millis();
    let mut hits = SET_HITS.lock().expect("set limiter");
    let h = hits.entry(company.to_owned()).or_default();
    h.retain(|x| *x > t - 3_600_000);
    h.push(t);
    h.len() > SET_PER_HOUR
}

/// POST /api/ads/set: one Make an ad picture per variant × size; answers the job ids (each read with GET
/// /api/ads/make?job=). Paid on the customer's own image key, or at cost (the wallet check is off on this server).
pub async fn set_post(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let mem = match member_on(&api, &headers, "creatives", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if !js::truthy(&b) {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let headline = s(&b["headline"], 90);
    if headline.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Add a message");
    }
    if set_limited(&mem.company_id) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "That's a lot of sets in an hour. Try again a little later.",
        );
    }
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut sizes: Vec<&'static m::Size> = vec![];
    for z in list(&b["sizes"]) {
        if let Some(size) = m::size(&js::string(&z))
            && !sizes.iter().any(|x| x.id == size.id)
        {
            sizes.push(size);
        }
    }
    let angles: Vec<String> = list(&b["angles"]).iter().map(|a| s(a, 140)).collect();
    let angles = if angles.is_empty() {
        vec![String::new()]
    } else {
        angles
    };
    let br = if b["brand"].is_null() {
        json!({})
    } else {
        b["brand"].clone()
    };
    let fonts = if br["fonts"].is_null() {
        json!({})
    } else {
        br["fonts"].clone()
    };
    let pay = provider(&b["pay"]);
    let own_key = match pay {
        Some(p) => api.gads.get_key(&mem.company_id, p).await.ok().flatten(),
        None => None,
    };
    if let Some(p) = pay
        && own_key.is_none()
    {
        return error(
            StatusCode::BAD_REQUEST,
            &format!(
                "Connect your {} key in Settings › Pictures first",
                if p == "fal" { "fal" } else { "Higgsfield" }
            ),
        );
    }
    if sizes.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Pick where it runs");
    }
    // On a public server only; in the app any number, made in batches.
    if !gtm_areas::own_computer() && angles.len() * sizes.len() > SET_MAX {
        return error(
            StatusCode::BAD_REQUEST,
            &format!("That's more than {SET_MAX} pictures · pick fewer variants or channels"),
        );
    }
    let brand = BrandLook {
        name: some(s(&br["name"], 60)).unwrap_or_else(|| "the brand".into()),
        colors: list(&br["colors"])
            .iter()
            .map(|c| s(c, 7))
            .filter(|c| HEX.is_match(c))
            .take(6)
            .collect(),
        fonts: Fonts {
            head: s(&fonts["head"], 60),
            body: s(&fonts["body"], 60),
        },
        tone: some(s(&br["tone"], 200)),
    };
    let brief = s(&b["brief"], 600);
    let cta = some(s(&b["cta"], 30));
    let own = pay.zip(own_key.clone()).map(|(p, k)| (p.to_owned(), k));
    let mut jobs = vec![];
    for (v, angle) in angles.iter().enumerate() {
        for size in &sizes {
            let a = js::trim(angle);
            let parts: Vec<String> = [
                js::trim(&brief).to_owned(),
                if a.is_empty() {
                    String::new()
                } else {
                    format!("Lead with this angle: {a}.")
                },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
            let joined = parts.join(" ");
            let job = api
                .gads
                .start_ad(
                    &api.ads,
                    MakeAd {
                        company: mem.company_id.clone(),
                        video: false,
                        size,
                        versions: 1.,
                        headline: headline.clone(),
                        sub: None,
                        cta: cta.clone(),
                        brief: if joined.is_empty() {
                            headline.clone()
                        } else {
                            joined
                        },
                        motion: None,
                        brand: brand.clone(),
                        ref_key: None,
                        show_name: false,
                        own: own.clone(),
                        user: Some(mem.user.id.clone()),
                    },
                )
                .await;
            jobs.push(json!({ "job": job.id, "size": size.id, "variant": v }));
        }
    }
    let live = own_key.is_some() || api.gads.data_connected_for(&mem.company_id);
    Json(json!({ "jobs": jobs, "live": live })).into_response()
}
