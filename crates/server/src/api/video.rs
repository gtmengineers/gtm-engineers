//! Video as recipes: the screens' routes. The work itself is `gtm_areas::video`: a job folder per video,
//! run by the customer's own Claude Code or Codex.
//!
//!   GET  /api/video[?kind=]            the company's videos, and whether their AI can make videos here
//!   POST /api/video                    start one (footage kinds answer the upload's piece size)
//!   POST /api/video/{id}/upload?part=  one piece of the recording, in order
//!   GET  /api/video/{id}               one video: stage, progress, the plan to approve, the clips to review
//!   POST /api/video/{id}               { action }: approve_plan · change · approve_clip · unapprove_clip · retry · delete
//!   GET  /api/video/{id}/file?f=       a finished clip, its cover, a still (byte ranges, for the player)
//!   GET/POST /api/ads/presenter        presenters (the customer's own people) and presenter videos
//!   GET/POST/DELETE /api/video/keys    the company's own speech key (ElevenLabs, OpenAI): last four only ever shown
use super::data::company_session;
use super::origin::{allowed_origin, refuse};
use super::{Api, error};
use axum::{
    Json,
    body::Body,
    extract::{FromRequest, Multipart, Path, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::video::{self, Video};
use gtm_auth::own::Role;
use serde_json::{Value, json};
use std::collections::HashMap;

fn fail((code, msg): video::Fail) -> Response {
    error(
        StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
        &msg,
    )
}

pub async fn list(
    State(api): State<Api>,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let v = Video::from_env(api.db.clone());
    let kind = q
        .get("kind")
        .map(String::as_str)
        .filter(|k| video::KINDS.contains(k));
    let pay = v.pay(&s.company_id).await.map(|p| p.0);
    Json(json!({ "videos": v.list(&s.company_id, kind).await, "ai": v.ai().await, "pay": pay }))
        .into_response()
}

pub async fn create(
    State(api): State<Api>,
    method: Method,
    h: HeaderMap,
    Json(b): Json<Value>,
) -> Response {
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match Video::from_env(api.db.clone())
        .create(&s.company_id, &s.user.id, &b)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}

pub async fn upload(
    State(api): State<Api>,
    method: Method,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    body: Body,
) -> Response {
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Ok(bytes) = axum::body::to_bytes(body, video::PART_BYTES as usize + 1).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "That piece is too big");
    };
    let part = q.get("part").and_then(|p| p.parse().ok()).unwrap_or(0);
    match Video::from_env(api.db.clone())
        .upload(&s.company_id, &id, part, &bytes)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}

pub async fn one(State(api): State<Api>, h: HeaderMap, Path(id): Path<String>) -> Response {
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let v = Video::from_env(api.db.clone());
    match v.get(&s.company_id, &id).await {
        Some(mut j) => {
            j["ai"] = v.ai().await;
            j["pay"] = json!(v.pay(&s.company_id).await.map(|p| p.0));
            Json(j).into_response()
        }
        None => error(StatusCode::NOT_FOUND, "Video not found"),
    }
}

pub async fn act(
    State(api): State<Api>,
    method: Method,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Value>,
) -> Response {
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match Video::from_env(api.db.clone())
        .act(&s.company_id, &id, &b)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}

/// The company's own speech keys: which are in (last four characters only).
pub async fn keys_get(State(api): State<Api>, h: HeaderMap) -> Response {
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    Json(json!({ "keys": video::hear_keys(&api.db, &s.company_id).await })).into_response()
}

/// `{provider, key}`: checked for free, then kept sealed as `key:<provider>`.
pub async fn keys_post(
    State(api): State<Api>,
    method: Method,
    h: HeaderMap,
    Json(b): Json<Value>,
) -> Response {
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(p) = video::HEAR
        .into_iter()
        .find(|p| b["provider"].as_str() == Some(p))
    else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let key = b["key"].as_str().unwrap_or("").trim();
    if !(16..=300).contains(&key.len())
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.:-".contains(c))
    {
        return error(StatusCode::BAD_REQUEST, "Paste the whole key");
    }
    if let Err(why) = video::check_hear_key(p, key, None).await {
        return error(StatusCode::BAD_REQUEST, &why);
    }
    if gtm_connections::keys::secrets::put(&api.db, &s.company_id, &format!("key:{p}"), Some(key))
        .await
        .is_err()
    {
        return error(
            StatusCode::BAD_REQUEST,
            "The key couldn't be saved · try again",
        );
    }
    Json(json!({ "keys": video::hear_keys(&api.db, &s.company_id).await })).into_response()
}

pub async fn keys_delete(
    State(api): State<Api>,
    method: Method,
    h: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(p) = video::HEAR
        .into_iter()
        .find(|p| q.get("provider").map(String::as_str) == Some(p))
    else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    if gtm_connections::keys::secrets::put(&api.db, &s.company_id, &format!("key:{p}"), None)
        .await
        .is_err()
    {
        return error(
            StatusCode::BAD_REQUEST,
            "The key couldn't be removed · try again",
        );
    }
    Json(json!({ "keys": video::hear_keys(&api.db, &s.company_id).await })).into_response()
}

/// "bytes=a-b" against a file of `len` bytes.
pub fn byte_range(spec: &str, len: u64) -> Option<(u64, u64)> {
    let r = spec.trim().strip_prefix("bytes=")?;
    let (a, b) = r.split_once('-')?;
    if len == 0 || r.contains(',') {
        return None;
    }
    let (from, to) = match (a.trim(), b.trim()) {
        ("", n) => {
            let n: u64 = n.parse().ok()?;
            (len.saturating_sub(n.max(1)), len - 1)
        }
        (a, "") => (a.parse().ok()?, len - 1),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len - 1)),
    };
    (from <= to && from < len).then_some((from, to))
}

pub async fn file(
    State(api): State<Api>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let f = q.get("f").map_or("", String::as_str);
    let Some(path) = Video::from_env(api.db.clone()).file(&s.company_id, &id, f) else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let ty = if f.ends_with(".mp4") {
        "video/mp4"
    } else {
        "image/jpeg"
    };
    let range = h
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|r| byte_range(r, len));
    let (from, to, status) = match range {
        Some(Some((a, b))) => (a, b, StatusCode::PARTIAL_CONTENT),
        Some(None) => {
            return (
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{len}"))],
            )
                .into_response();
        }
        None => (0, len.saturating_sub(1), StatusCode::OK),
    };
    // A player asks in pieces; never hold more than 4 MB of a clip in memory for one answer.
    let to = to.min(from + 4 * 1024 * 1024 - 1);
    let status = if status == StatusCode::OK && to + 1 < len {
        StatusCode::PARTIAL_CONTENT
    } else {
        status
    };
    let mut buf = vec![0u8; (to + 1 - from) as usize];
    if len == 0
        || file.seek(std::io::SeekFrom::Start(from)).await.is_err()
        || file.read_exact(&mut buf).await.is_err()
    {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let mut res = (
        status,
        [
            (header::CONTENT_TYPE, ty.to_owned()),
            (header::ACCEPT_RANGES, "bytes".to_owned()),
            (header::CACHE_CONTROL, "private, max-age=3600".to_owned()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        ],
        buf,
    )
        .into_response();
    if status == StatusCode::PARTIAL_CONTENT
        && let Ok(v) = format!("bytes {from}-{to}/{len}").parse()
    {
        res.headers_mut().insert(header::CONTENT_RANGE, v);
    }
    if q.contains_key("download")
        && let Ok(v) = format!("attachment; filename=\"{}\"", f.replace('/', "-")).parse()
    {
        res.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    res
}

// ---- presenters -------------------------------------------------------------------------------------------------

async fn presenters(api: &Api, company: &str) -> Vec<Value> {
    sqlx::query_as::<_, (String, String, Option<String>, String, String)>(
        "select id::text, name, persona, still_key, source from presenters where company_id::text = $1 order by created_at desc limit 60",
    )
    .bind(company)
    .fetch_all(&api.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(id, name, persona, still_key, source)| json!({ "id": id, "name": name, "persona": persona, "still_key": still_key, "source": source }))
    .collect()
}

pub async fn presenter_get(State(api): State<Api>, h: HeaderMap) -> Response {
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let v = Video::from_env(api.db.clone());
    Json(json!({
        "presenters": presenters(&api, &s.company_id).await,
        "videos": v.list(&s.company_id, Some("presenter")).await,
        "ai": v.ai().await,
        "pay": v.pay(&s.company_id).await.map(|p| p.0),
    }))
    .into_response()
}

/// POST JSON { action: "presenter", persona, setting?, name? }: a made-up presenter, its photo made on the company's
/// own fal or Higgsfield key. POST multipart (photo, name, consent): the customer's own person, with who gave
/// permission.
pub async fn presenter_post(State(api): State<Api>, req: Request) -> Response {
    let (method, h) = (req.method().clone(), req.headers().clone());
    if !allowed_origin(&method, &h) {
        return refuse();
    }
    let s = match company_session(&api, &h, Role::Editor).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let multipart = h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("multipart/form-data"));
    if !multipart {
        let Ok(Json(b)) = Json::<Value>::from_request(req, &api).await else {
            return error(StatusCode::BAD_REQUEST, "Unknown request");
        };
        if b["action"] != "presenter" {
            return error(StatusCode::BAD_REQUEST, "Unknown request");
        }
        let text = |k: &str| b[k].as_str().unwrap_or("").to_owned();
        return match Video::from_env(api.db.clone())
            .make_presenter(
                &s.company_id,
                &s.user.email,
                &text("persona"),
                &text("setting"),
                &text("name"),
            )
            .await
        {
            Ok(p) => Json(p).into_response(),
            Err(e) => fail(e),
        };
    }
    let form = Multipart::from_request(req, &api).await;
    let Ok(mut form) = form else {
        return error(StatusCode::BAD_REQUEST, "Upload a photo under 12 MB");
    };
    let (mut photo, mut name, mut consent) = (Vec::new(), String::new(), String::new());
    while let Ok(Some(f)) = form.next_field().await {
        match f.name().unwrap_or("") {
            "photo" => photo = f.bytes().await.map(|b| b.to_vec()).unwrap_or_default(),
            "name" => name = f.text().await.unwrap_or_default(),
            "consent" => consent = f.text().await.unwrap_or_default(),
            _ => {}
        }
    }
    let name: String = name.trim().chars().take(60).collect();
    let consent: String = consent.trim().chars().take(300).collect();
    if photo.is_empty() || photo.len() > 12_000_000 {
        return error(StatusCode::BAD_REQUEST, "Upload a photo under 12 MB");
    }
    if consent.len() < 10 {
        return error(StatusCode::BAD_REQUEST, "Say who gave permission, and when");
    }
    // Stored as a JPEG at most 1080 wide (what the picture model wants; also drops the photo's hidden details).
    let Some(jpg) = video::presenter_jpeg(&photo) else {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Use a PNG or JPG");
    };
    let id = uuid::Uuid::new_v4().to_string();
    let key = format!(
        "{}presenters/{id}.jpg",
        gtm_areas::ads::make::ad_prefix(&s.company_id)
    );
    if api.ads.files.put(&key, &jpg, "image/jpeg").await.is_err() {
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The photo couldn't be saved",
        );
    }
    let r = sqlx::query("insert into presenters (id, company_id, name, still_key, source, consent, created_by) values ($1::uuid, $2::uuid, $3, $4, 'customer', $5, $6)")
        .bind(&id)
        .bind(&s.company_id)
        .bind(if name.is_empty() { "Presenter" } else { &name })
        .bind(&key)
        .bind(&consent)
        .bind(&s.user.email)
        .execute(&api.db)
        .await;
    match r {
        Ok(_) => Json(json!({ "id": id })).into_response(),
        Err(_) => error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The presenter couldn't be saved",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::byte_range;

    #[test]
    fn byte_ranges_as_players_ask() {
        assert_eq!(byte_range("bytes=0-", 100), Some((0, 99)));
        assert_eq!(byte_range("bytes=0-1", 100), Some((0, 1)));
        assert_eq!(byte_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(byte_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(byte_range("bytes=100-", 100), None);
        assert_eq!(byte_range("bytes=5-2", 100), None);
        assert_eq!(byte_range("bytes=0-1,5-6", 100), None);
        assert_eq!(byte_range("items=0-1", 100), None);
        assert_eq!(byte_range("bytes=0-", 0), None);
    }
}
