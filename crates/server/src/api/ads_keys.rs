//! Make an ad and the customer's own image/video keys (Node `app/api/ads/make`, `app/api/ads/keys`).

use super::ads_google::member_on;
use super::origin::{allowed_origin, refuse};
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::ads::make::{self as m, BrandLook, Fonts};
use gtm_areas::gads::keys::provider;
use gtm_areas::gads::make::MakeAd;
use gtm_areas::toolkit::js;
use gtm_auth::member::Access;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

/// The app's `publicError(e, 400)`: our own words, else the plain line.
fn err400(e: String) -> Response {
    super::public::public_error(StatusCode::BAD_REQUEST, &e)
}
fn body_of(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}
async fn status_or(api: &Api, company: &str) -> Response {
    match api.gads.key_status(company).await {
        Ok(mut v) => {
            // The data key makes pictures too when there's no picture key (Settings › Pictures says so).
            v["dataKey"] = json!(api.gads.pictures_on_data_key(company));
            Json(v).into_response()
        }
        Err(e) => err400(e),
    }
}

pub async fn keys_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match member_on(&api, &headers, "creatives", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    status_or(&api, &m.company_id).await
}

pub async fn keys_post(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "creatives", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let p = provider(&b["provider"]);
    let key = js::trim(&if b["key"].is_null() {
        String::new()
    } else {
        js::string(&b["key"])
    })
    .to_owned();
    let n = key.encode_utf16().count();
    if p.is_none() || !(16..=300).contains(&n) || key.chars().any(js::is_ws) {
        return error(
            StatusCode::BAD_REQUEST,
            if p == Some("higgsfield") {
                "Paste the key ID and secret"
            } else {
                "Paste the whole key"
            },
        );
    }
    let p = p.unwrap_or("fal");
    if let Err(why) = api.gads.check_key(p, &key).await {
        return error(StatusCode::BAD_REQUEST, &why);
    }
    match api.gads.put_key(&m.company_id, p, &key).await {
        Ok(()) => status_or(&api, &m.company_id).await,
        Err(e) => err400(e),
    }
}

pub async fn keys_patch(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "creatives", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_of(&body);
    let pay = if b["pay"] == "credits" {
        Some("credits")
    } else {
        provider(&b["pay"])
    };
    let Some(pay) = pay else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    match api.gads.set_pay(&m.company_id, pay).await {
        Ok(()) => status_or(&api, &m.company_id).await,
        Err(e) => err400(e),
    }
}

pub async fn keys_delete(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !allowed_origin(&method, &headers) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "creatives", Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Some(p) = q.get("provider").and_then(|s| provider(&json!(s))) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    match api.gads.remove_key(&m.company_id, p).await {
        Ok(()) => status_or(&api, &m.company_id).await,
        Err(e) => err400(e),
    }
}

static CTRL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x00-\x1F\x7F]").expect("re"));
pub(crate) static HEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#[0-9a-fA-F]{6}$").expect("re"));
/// `String(v ?? "").replace(control characters, " ").trim().slice(0, max)`.
pub(crate) fn s(v: &Value, max: usize) -> String {
    let raw = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    js::slice(js::trim(&CTRL.replace_all(&raw, " ")), max)
}
pub(crate) fn some(v: String) -> Option<String> {
    (!v.is_empty()).then_some(v)
}

pub async fn make_post(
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
    if api.gads.ad_limited(&mem.company_id) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "That's a lot of ads in an hour. Try again a little later.",
        );
    }
    let b = body_of(&body);
    if b.is_null() {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let headline = s(&b["headline"], 500);
    let brief = s(&b["brief"], 10_000);
    if brief.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Say what the ad is about");
    }
    let size = m::size(&if b["size"].is_null() {
        String::new()
    } else {
        js::string(&b["size"])
    })
    .or_else(|| m::size("li-1x1"))
    .expect("li-1x1 exists");
    let ref_key = s(&b["refKey"], 200);
    let ref_key = (!ref_key.is_empty()
        && (ref_key.starts_with("adlib/") || ref_key.starts_with(&m::ad_prefix(&mem.company_id))))
    .then_some(ref_key);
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
    let versions = js::to_number(&b["versions"]);
    let colors: Vec<String> = br["colors"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|c| s(c, 7))
        .filter(|c| HEX.is_match(c))
        .take(6)
        .collect();
    let brand = BrandLook {
        name: some(s(&br["name"], 60)).unwrap_or_else(|| "the brand".into()),
        colors,
        fonts: Fonts {
            head: s(&fonts["head"], 60),
            body: s(&fonts["body"], 60),
        },
        tone: some(s(&br["tone"], 200)),
    };
    let live = own_key.is_some() || api.gads.data_connected_for(&mem.company_id);
    let job = api
        .gads
        .start_ad(
            &api.ads,
            MakeAd {
                company: mem.company_id.clone(),
                video: b["kind"] == "video",
                size,
                versions: if versions.is_nan() || versions == 0. {
                    2.
                } else {
                    versions
                },
                headline,
                sub: some(s(&b["sub"], 140)),
                cta: some(s(&b["cta"], 200)),
                brief,
                motion: some(s(&b["motion"], 2000)),
                brand,
                ref_key,
                show_name: b["showName"] == true,
                own: pay.zip(own_key).map(|(p, k)| (p.to_owned(), k)),
                user: Some(mem.user.id.clone()),
            },
        )
        .await;
    Json(json!({ "job": job.id, "live": live, "pay": job.pay })).into_response()
}

pub async fn make_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let mem = match member_on(&api, &headers, "creatives", Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let id = q.get("job").map_or("", String::as_str);
    let Some(j) = api
        .gads
        .get_ad_job(id)
        .await
        .filter(|j| j.company == mem.company_id)
    else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let end = j
        .done_at
        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
    Json(json!({ "state": j.state, "kind": j.kind, "size": j.size, "versions": j.versions, "seconds": js::jnum(js::round((end - j.started_at) as f64 / 1000.)) }))
        .into_response()
}
