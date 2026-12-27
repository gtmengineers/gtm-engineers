//! Social and Write (Node `app/api/social/comments`, `app/api/social/trending`, `app/api/social/trending/points`,
//! `app/api/write`). Members with Social access (Write: the agent that owns the format), from the app only for POST.
//! Also the helpers the swipe and infographics routes share: the origin check and the hourly limit.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::social::{comments, talking, trending};
use gtm_areas::write::format::{self, Source, WriteIn};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Node `requireMember(req, { agent })`: view for GET, edit otherwise.
pub(crate) async fn member_on(
    api: &Api,
    headers: &HeaderMap,
    agent: &str,
    method: &Method,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    let need = if method == Method::GET || method == Method::HEAD {
        Access::View
    } else {
        Access::Edit
    };
    m.require(agent, need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}

/// The request's own origin (Node `new URL(req.url).origin`): from the Host header.
fn request_origin(headers: &HeaderMap) -> String {
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    format!("{proto}://{host}")
}
/// Node `allowedOrigin` (`app/api/swipe/_shared.ts`): no Origin is fine only for GET; otherwise the app's own
/// address (APP_URL, else the request's) or the request's own origin.
pub(crate) fn allowed_origin(headers: &HeaderMap, method: &Method) -> bool {
    let Some(o) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
        return method == Method::GET;
    };
    let own = request_origin(headers);
    let app = std::env::var("APP_URL").unwrap_or_else(|_| own.clone());
    o == app.trim_end_matches('/') || o == own
}
pub(crate) fn refuse() -> Response {
    error(StatusCode::FORBIDDEN, "Not allowed from here")
}

/// Node's per-route `hits` map: true once a company goes over `per_hour` in the last hour (this process only).
pub(crate) struct Limiter(Mutex<HashMap<String, Vec<std::time::Instant>>>);
impl Limiter {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
    /// More than `per_hour` this hour, on a public server. Never in the app on a person's own computer.
    pub(crate) fn limited(&self, company: &str, per_hour: usize) -> bool {
        self.over(company, per_hour, gtm_areas::own_computer())
    }
    fn over(&self, company: &str, per_hour: usize, own: bool) -> bool {
        if own {
            return false;
        }
        let now = std::time::Instant::now();
        let mut m = self.0.lock().expect("limiter");
        let h = m.entry(company.to_owned()).or_default();
        h.retain(|t| now.duration_since(*t).as_secs() < 3600);
        h.push(now);
        h.len() > per_hour
    }
}

/// Node `req.json().catch(() => ({}))`.
fn body_or_empty(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}
fn internal(where_: &str, e: impl std::fmt::Display) -> Response {
    eprintln!("{where_}: {e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}

// ---- /api/social/comments ------------------------------------------------------------------------------------------
pub async fn comments_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match member_on(&api, &headers, "social", &Method::GET).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match comments::comment_picks(&api.social, &m.company_id).await {
        Ok(p) => Json(json!({ "picks": p })).into_response(),
        Err(e) => internal("/api/social/comments", e),
    }
}
pub async fn comments_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_or_empty(&body);
    let co = m.company_id.as_str();
    let r: Result<Response, sqlx::Error> = async {
        if b.get("post").is_some() {
            let action = b["action"]
                .as_str()
                .filter(|a| *a == "commented" || *a == "skipped");
            let (Some(post), Some(action)) = (b["post"].as_str(), action) else {
                return Ok(error(StatusCode::BAD_REQUEST, "Unknown request"));
            };
            return Ok(
                if comments::mark_seen(&api.social, co, post, action).await? {
                    Json(json!({ "ok": true })).into_response()
                } else {
                    error(
                        StatusCode::NOT_FOUND,
                        "That post isn't in your feed any more",
                    )
                },
            );
        }
        if !comments::make_picks(&api.social, co, &m.user.id).await? {
            return Ok(error(
                StatusCode::BAD_REQUEST,
                "Read posts on Viral posts first (at least 3 from LinkedIn this week)",
            ));
        }
        Ok(
            Json(json!({ "picks": comments::comment_picks(&api.social, co).await? }))
                .into_response(),
        )
    }
    .await;
    r.unwrap_or_else(|e| internal("/api/social/comments", e))
}

// ---- /api/social/trending ------------------------------------------------------------------------------------------
pub async fn trending_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member_on(&api, &headers, "social", &Method::GET).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let net = q
        .get("network")
        .map(String::as_str)
        .filter(|n| *n == "x" || *n == "linkedin");
    match trending::trending_feed(&api.social, &m.company_id, net).await {
        Ok(f) => Json(f).into_response(),
        Err(e) => internal("/api/social/trending", e),
    }
}
pub async fn trending_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_or_empty(&body);
    let topics: Option<Vec<String>> = b["topics"].as_array().map(|a| {
        a.iter()
            .map(|t| {
                gtm_areas::toolkit::js::slice(
                    gtm_areas::toolkit::js::trim(&gtm_areas::write::t(t)),
                    80,
                )
            })
            .filter(|t| !t.is_empty())
            .take(10)
            .collect()
    });
    let co = m.company_id.clone();
    let r =
        match trending::run_trending(&api.social, &co, Some(&m.user.id), topics.clone(), "asked")
            .await
        {
            Ok(r) => r,
            Err(e) => return internal("/api/social/trending", e),
        };
    let feed = match trending::trending_feed(&api.social, &co, None).await {
        Ok(f) => f,
        Err(e) => return internal("/api/social/trending", e),
    };
    // Fresh posts → talking points per topic, straight away (no data cost).
    if r.status == "done" {
        let list = topics.unwrap_or_else(|| {
            let mut seen: Vec<String> = vec![];
            for p in feed["posts"].as_array().into_iter().flatten() {
                let t = gtm_areas::write::t(&p["topic"]);
                if !seen.contains(&t) {
                    seen.push(t);
                }
            }
            seen
        });
        let (s, user) = (api.social.clone(), m.user.id.clone());
        tokio::spawn(gtm_engine::spend::carry(async move {
            for t in list {
                let _ = talking::make_points(&s, &co, &user, &t).await;
            }
        }));
    }
    let mut out = json!({ "status": r.status, "note": r.note });
    if let (Some(o), Some(f)) = (out.as_object_mut(), feed.as_object()) {
        for (k, v) in f {
            o.insert(k.clone(), v.clone());
        }
    }
    Json(out).into_response()
}

// ---- /api/social/trending/points -----------------------------------------------------------------------------------
pub async fn points_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match member_on(&api, &headers, "social", &Method::GET).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match talking::talking_points(&api.social, &m.company_id).await {
        Ok(t) => Json(json!({ "topics": t })).into_response(),
        Err(e) => internal("/api/social/trending/points", e),
    }
}
pub async fn points_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_or_empty(&body);
    let one = gtm_areas::toolkit::js::slice(
        gtm_areas::toolkit::js::trim(&gtm_areas::write::t(&b["topic"])),
        80,
    );
    let co = m.company_id.as_str();
    let r: Result<Response, sqlx::Error> = async {
        let topics: Vec<String> = if one.is_empty() {
            let all: Vec<String> = sqlx::query_scalar("select distinct topic from social_trending where company_id = $1::uuid")
                .bind(co)
                .fetch_all(&api.db)
                .await?;
            all.into_iter().take(10).collect()
        } else {
            vec![one.clone()]
        };
        let mut started = 0;
        for t in &topics {
            if talking::make_points(&api.social, co, &m.user.id, t).await? {
                started += 1;
            }
        }
        if started == 0 {
            return Ok(error(
                StatusCode::BAD_REQUEST,
                if one.is_empty() { "Read posts first" } else { "Read posts for this topic first (at least 3)" },
            ));
        }
        Ok(Json(json!({ "started": started, "topics": talking::talking_points(&api.social, co).await? })).into_response())
    }
    .await;
    r.unwrap_or_else(|e| internal("/api/social/trending/points", e))
}

// ---- /api/write ----------------------------------------------------------------------------------------------------
fn agent_of(format: &str) -> &'static str {
    match format {
        "short-video" => "creatives",
        "newsletter-section" | "newsletter-issue" => "newsletter",
        "blog-image" | "ai-prompts" => "search",
        "ad-groups" | "ad-group-names" | "rsa" => "ads",
        _ => "social",
    }
}
/// Node's `str`: control characters (but not newlines) to spaces, trimmed, cut.
fn str_of(v: &Value, max: usize) -> String {
    let s: String = gtm_areas::write::t(v)
        .chars()
        .map(|c| {
            if (c as u32) < 0x20 && c != '\n' || c == '\u{7f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    gtm_areas::toolkit::js::slice(gtm_areas::toolkit::js::trim(&s), max)
}
fn some(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}
pub async fn write_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let format = gtm_areas::write::t(&b["format"]);
    if !b.is_object() || !gtm_areas::write::skills::is_format(&format) {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let m = match member_on(&api, &headers, agent_of(&format), &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let s = if b["source"].is_null() {
        json!({})
    } else {
        b["source"].clone()
    };
    let kind = gtm_areas::write::t(&s["kind"]);
    let age = gtm_areas::toolkit::js::to_number(&s["ageHours"]);
    let source = Source {
        kind: if ["page", "post", "x", "idea", "text"].contains(&kind.as_str()) {
            kind
        } else {
            "text".into()
        },
        title: some(str_of(&s["title"], 300)),
        text: gtm_areas::write::t(&s["text"]),
        url: some(str_of(&s["url"], 500)),
        author: some(str_of(&s["author"], 120)),
        age_hours: age.is_finite().then_some(age),
    };
    if gtm_areas::toolkit::js::trim(&source.text).is_empty() {
        return error(StatusCode::BAD_REQUEST, "Nothing to write from");
    }
    let account = b["account"]
        .as_str()
        .filter(|a| *a == "page" || *a == "profile")
        .map(str::to_owned);
    let j = match format::start_write(
        api.social.ai.clone(),
        api.db.clone(),
        WriteIn {
            company: m.company_id.clone(),
            user: Some(m.user.id.clone()),
            format,
            source,
            account,
            extra: some(str_of(&b["extra"], usize::MAX)),
            edit: b["edit"] == true,
        },
    )
    .await
    {
        Ok(j) => j,
        Err(e) => {
            eprintln!("write job: {e}");
            return error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Couldn't start writing. Try again.",
            );
        }
    };
    Json(json!({ "job": j.id, "state": j.state })).into_response()
}
pub async fn write_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Some(j) = format::get_write(
        &api.db,
        q.get("job").map_or("", String::as_str),
        &m.company_id,
    )
    .await
    else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let mut out = json!({ "state": j.state });
    if let Some(e) = j.error {
        out["error"] = json!(e);
    }
    if let Some(r) = j.result {
        out["out"] = r.out;
        out["failed"] = json!(r.failed);
        out["facts"] = json!(r.facts);
    }
    Json(out).into_response()
}

pub(crate) static SWIPE_HITS: LazyLock<Limiter> = LazyLock::new(Limiter::new);
pub(crate) static ILLUSTRATE_HITS: LazyLock<Limiter> = LazyLock::new(Limiter::new);
pub(crate) static MAKE_HITS: LazyLock<Limiter> = LazyLock::new(Limiter::new);

// ---- /api/social/unschedule ----------------------------------------------------------------------------------------
/// POST {id}: take a LinkedIn post off the schedule in the stored copy at once (a ready page post goes back to drafts).
/// The browser then takes the newer copy; the worker never posts it after a yes here.
pub async fn unschedule(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match member_on(&api, &headers, "social", &Method::POST).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b = body_or_empty(&body);
    let id = b["id"].as_str().unwrap_or("").trim().to_owned();
    if id.is_empty() || id.len() > 100 {
        return error(StatusCode::BAD_REQUEST, "Which post?");
    }
    use gtm_areas::social::publish::{Unscheduled, unschedule as take_off};
    match take_off(&api.db, &m.company_id, &id, &m.user.email, chrono::Utc::now()).await {
        Ok(Unscheduled::Done(v)) => Json(json!({ "ok": true, "version": v })).into_response(),
        Ok(Unscheduled::Posting) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "It's going out on LinkedIn right now · check LinkedIn, then delete it there if you need to", "code": "posting" })),
        )
            .into_response(),
        // Not scheduled in the stored copy (e.g. approved a moment ago and not saved yet): the screen's own change wins.
        Ok(Unscheduled::NotScheduled) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "It isn't scheduled", "code": "not-scheduled" })),
        )
            .into_response(),
        Err(e) => internal("/api/social/unschedule", e),
    }
}

#[cfg(test)]
mod limiter_tests {
    #[test]
    fn hourly_limits_are_for_public_servers_only() {
        let l = super::Limiter::new();
        assert!((0..500).all(|_| !l.over("co", 30, true)));
        assert!((0..30).all(|_| !l.over("co", 30, false)));
        assert!(l.over("co", 30, false));
    }
}
