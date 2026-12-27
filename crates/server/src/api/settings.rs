//! Settings › Providers and Company › Brand logo (Node `app/api/providers`, `app/api/brand/logo`,
//! `app/api/brand/logo/public`).

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Multipart, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::toolkit::{TOOLS, providers};
use gtm_auth::member::Role;
use serde_json::{Value, json};
use std::collections::HashMap;

/// Jobs inside the agents' own steps (Outbound enrichment) that More tools doesn't have.
const STEP_JOBS: &[(&str, &str, &str)] = &[
    ("treg.people.email.find", "Work email", "outbound"),
    (
        "treg.people.email.verify",
        "Check an email works",
        "outbound",
    ),
    ("treg.people.search", "Find people", "outbound"),
    ("treg.companies.search", "Find companies", "outbound"),
    ("treg.companies.similar", "Similar companies", "outbound"),
    ("treg.companies.news", "Company news", "outbound"),
    ("treg.companies.jobs.search", "Companies hiring", "outbound"),
    (
        "treg.linkedin.user.profile",
        "A person's LinkedIn profile",
        "outbound",
    ),
    (
        "treg.linkedin.user.posts",
        "A person's LinkedIn posts",
        "outbound",
    ),
    ("treg.web.extract", "Read a web page", "outbound"),
    (
        "treg.web.extract.structured",
        "Read facts from a web page",
        "outbound",
    ),
    ("treg.google.serp.organic", "Google results", "outbound"),
    (
        "treg.google.serp.maps",
        "Businesses on Google Maps",
        "outbound",
    ),
    (
        "treg.instagram.search.users",
        "Find Instagram accounts",
        "outbound",
    ),
    ("treg.x.user.posts", "An account's X posts", "outbound"),
    ("treg.x.post.comments", "Comments on an X post", "outbound"),
];

/// Owners and admins set the defaults, and so does GTM Engineers staff.
async fn can_set(api: &Api, m: &gtm_auth::member::Member) -> bool {
    matches!(m.role, Role::Owner | Role::Admin)
        || super::public::is_staff(&api.db, &m.user.email).await
}

/// GET /api/providers: every job with more than one provider, who uses it, the choices and the company's default.
pub async fn providers_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let prefs = providers::prefs_of(&api.db, &m.company_id).await;
    // job → (name, tools, agents), in first-seen order
    let mut jobs: Vec<(String, String, Vec<String>, Vec<String>)> = vec![];
    let mut add = |endpoint: &str, name: &str, tool: Option<&str>, agent: &str| {
        let Some(job) = providers::job_of(endpoint) else {
            return;
        };
        if providers::choices_now(endpoint).is_empty() {
            return;
        }
        let i = match jobs.iter().position(|j| j.0 == job) {
            Some(i) => i,
            None => {
                jobs.push((job.to_owned(), name.to_owned(), vec![], vec![]));
                jobs.len() - 1
            }
        };
        if let Some(t) = tool {
            jobs[i].2.push(t.to_owned());
        }
        if !jobs[i].3.iter().any(|a| a == agent) {
            jobs[i].3.push(agent.to_owned());
        }
    };
    for t in TOOLS.iter() {
        add(&t.endpoint, &t.name, Some(&t.name), &t.agent);
    }
    for (endpoint, name, agent) in STEP_JOBS {
        add(endpoint, name, None, agent);
    }
    jobs.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then_with(|| a.1.cmp(&b.1))
    });
    let jobs: Vec<Value> = jobs
        .into_iter()
        .map(|(job, name, tools, agents)| {
            let choices = providers::choices_now(&format!("treg.{job}"));
            let pref = prefs.get(&job).map_or(Value::Null, |p| json!(p));
            json!({ "job": job, "name": name, "tools": tools, "agents": agents, "choices": choices, "pref": pref })
        })
        .collect();
    Json(json!({ "canSet": can_set(&api, &m).await, "jobs": jobs })).into_response()
}

/// POST /api/providers {job, provider | null | "best", fallback?}: owners and admins set the default.
pub async fn providers_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !can_set(&api, &m).await {
        return error(StatusCode::FORBIDDEN, "Owners and admins set the defaults");
    }
    let b: Value = serde_json::from_slice(&b).unwrap_or_else(|_| json!({}));
    let text = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let job = text(&b["job"]);
    let choices = providers::choices_now(&format!("treg.{job}"));
    if choices.is_empty() {
        return error(StatusCode::BAD_REQUEST, "That job has one provider");
    }
    let provider = match &b["provider"] {
        Value::Null => None,
        Value::String(s) if s == "best" => None,
        v => Some(text(v)),
    };
    // Node: a missing provider is "" (not best pick), which no choice matches but which is stored as is.
    let provider = if b.get("provider").is_none() {
        Some(String::new())
    } else {
        provider
    };
    if let Some(p) = provider.as_deref().filter(|p| !p.is_empty())
        && !choices.iter().any(|c| c.provider == p)
    {
        return error(StatusCode::BAD_REQUEST, "Not a provider for that job");
    }
    let by = if m.user.name.is_empty() {
        m.user.email.clone()
    } else {
        m.user.name.clone()
    };
    let r = sqlx::query(
        "insert into provider_prefs (company_id, job, provider, fallback, set_by, updated_at) values ($1::uuid,$2,$3,coalesce($4,true),$5,now())
         on conflict (company_id, job) do update set provider = $3, fallback = coalesce($4, provider_prefs.fallback), set_by = $5, updated_at = now()",
    )
    .bind(&m.company_id)
    .bind(&job)
    .bind(provider)
    .bind(b["fallback"].as_bool())
    .bind(by)
    .execute(&api.db)
    .await;
    match r {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => {
            eprintln!("/api/providers: {e}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
        }
    }
}

// ---- Brand logo ----

const MAX: usize = 2_000_000;

fn co(id: &str) -> String {
    let s: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if s.is_empty() { "x".into() } else { s }
}

fn image_type(k: &str) -> &'static str {
    match k.rsplit('.').next().unwrap_or("") {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

/// Node `sameOrigin`: no Origin, or our own (the request's, or APP_URL).
fn same_origin(api: &Api, headers: &HeaderMap) -> bool {
    let Some(o) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    o == format!("{proto}://{host}")
        || (!api.app_url.is_empty() && o == api.app_url.trim_end_matches('/'))
}

/// POST /api/brand/logo (form, `file`): one PNG, JPEG or WebP under 2 MB, stored with the other uploads.
pub async fn logo_post(
    State(api): State<Api>,
    headers: HeaderMap,
    form: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    if !same_origin(&api, &headers) {
        return error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    // Not a form (the app's formData() throwing): after the sign-in check, as the app does.
    let Ok(mut form) = form else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let mut file: Option<Vec<u8>> = None;
    loop {
        match form.next_field().await {
            Ok(Some(f)) => {
                if f.name() == Some("file") && f.file_name().is_some() {
                    match f.bytes().await {
                        Ok(b) => {
                            file = Some(b.to_vec());
                            break;
                        }
                        Err(_) => return error(StatusCode::BAD_REQUEST, "Bad request"),
                    }
                }
            }
            Ok(None) => break,
            Err(_) => return error(StatusCode::BAD_REQUEST, "Bad request"),
        }
    }
    let Some(bytes) = file else {
        return error(StatusCode::BAD_REQUEST, "Pick a file");
    };
    if bytes.len() > MAX {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "That logo is over 2 MB");
    }
    let Some((ext, ty)) = gtm_files::sniff_image(&bytes) else {
        return error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Use a PNG, JPG, WebP or SVG",
        );
    };
    let files = &api.ads.files;
    if !files.ready() {
        return error(StatusCode::SERVICE_UNAVAILABLE, "Uploads aren't set up yet");
    }
    let id: String = uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(12)
        .collect();
    let key = format!("brand/{}/logo-{id}.{ext}", co(&m.company_id));
    if let Err(e) = files.put(&key, &bytes, ty).await {
        let msg: String = format!("{e:?}").chars().take(60).collect();
        eprintln!("[brand] logo not stored: {msg}");
        return error(
            StatusCode::BAD_GATEWAY,
            "Couldn't save the logo. Try again.",
        );
    }
    Json(json!({ "key": key })).into_response()
}

async fn serve(api: &Api, k: &str, cache_signed: &str, cache_local: &str) -> Response {
    let files = &api.ads.files;
    if let Some(url) = files.signed_url(k) {
        return (
            StatusCode::FOUND,
            [
                (header::LOCATION, url),
                (header::CACHE_CONTROL, cache_signed.to_owned()),
            ],
        )
            .into_response();
    }
    let Some(b) = files.read_local(k).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    (
        [
            (header::CONTENT_TYPE, image_type(k)),
            (header::CACHE_CONTROL, cache_local),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        b,
    )
        .into_response()
}

/// GET /api/brand/logo?k=: members of that company only.
pub async fn logo_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let k = q.get("k").map_or("", String::as_str);
    if !gtm_files::safe_key(k) || !k.starts_with(&format!("brand/{}/", co(&m.company_id))) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    serve(
        &api,
        k,
        "private, max-age=3000",
        "private, max-age=31536000, immutable",
    )
    .await
}

/// GET /api/brand/logo/public?k=: logos are public by nature; only `brand/<company>/logo-….(png|jpg|webp)`.
pub async fn logo_public(
    State(api): State<Api>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let k = q.get("k").map_or("", String::as_str);
    let ok = gtm_files::safe_key(k)
        && k.strip_prefix("brand/")
            .and_then(|r| r.split_once("/logo-"))
            .is_some_and(|(company, file)| {
                !company.is_empty()
                    && company
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                    && file.split_once('.').is_some_and(|(id, ext)| {
                        !id.is_empty()
                            && id
                                .chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                            && matches!(ext, "png" | "jpg" | "webp")
                    })
            });
    if !ok {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    serve(&api, k, "public, max-age=600", "public, max-age=86400").await
}
