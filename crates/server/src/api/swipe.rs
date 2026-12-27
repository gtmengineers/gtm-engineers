//! Swipe files (Node `app/api/swipe/save`, `app/api/swipe/inbox`, `app/api/swipe/file`). `save` is what the app and
//! the Chrome extension call: signed-in members, from the app only (the origin check), 150 saves an hour per company.

use super::social::{SWIPE_HITS, allowed_origin, refuse};
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::swipe::{self, TagInput, clean, limits};
use serde_json::{Value, json};
use std::collections::HashMap;

const MAX_SHOT: usize = 5_000_000;
const PER_HOUR: usize = 150;

/// One part of a multipart form: (name, file name if it is a file, bytes).
pub(crate) type Part = (String, Option<String>, Vec<u8>);
/// The form's parts, or None when the body isn't a well-formed multipart form (Node: `formData()` throws).
pub(crate) fn parts(headers: &HeaderMap, body: &[u8]) -> Option<Vec<Part>> {
    let ct = headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    if !ct.to_ascii_lowercase().starts_with("multipart/form-data") {
        return None;
    }
    let b = ct
        .split(';')
        .map(str::trim)
        .find_map(|p| p.strip_prefix("boundary="))?
        .trim_matches('"');
    let delim = format!("--{b}");
    let find = |hay: &[u8], needle: &[u8], from: usize| -> Option<usize> {
        hay.get(from..)?
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| p + from)
    };
    let mut out = vec![];
    let mut at = find(body, delim.as_bytes(), 0)? + delim.len();
    loop {
        if body.get(at..at + 2) == Some(b"--") {
            return Some(out);
        }
        at += 2; // CRLF after the boundary
        let head_end = find(body, b"\r\n\r\n", at)?;
        let head = std::str::from_utf8(&body[at..head_end]).ok()?;
        let next = find(body, format!("\r\n{delim}").as_bytes(), head_end + 4)?;
        let data = body[head_end + 4..next].to_vec();
        let disp = head
            .lines()
            .find(|l| l.to_ascii_lowercase().starts_with("content-disposition:"))?;
        let field = |k: &str| -> Option<String> {
            disp.split(';')
                .map(str::trim)
                .find_map(|p| p.strip_prefix(&format!("{k}=")))
                .map(|v| v.trim_matches('"').to_owned())
        };
        out.push((field("name")?, field("filename"), data));
        at = next + 2 + delim.len();
    }
}

fn dim(v: &Value) -> Option<i64> {
    let n = gtm_areas::toolkit::js::round(gtm_areas::toolkit::js::to_number(v));
    (n > 0. && n < 20000.).then_some(n as i64)
}
fn company_dir(company: &str) -> String {
    company
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

pub async fn save(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if SWIPE_HITS.limited(&m.company_id, PER_HOUR) {
        return error(
            StatusCode::TOO_MANY_REQUESTS,
            "That's a lot of saves in an hour. Try again a little later.",
        );
    }
    let Some(form) = parts(&headers, &body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let get = |n: &str| form.iter().find(|p| p.0 == n);
    let Some(raw_meta) = get("meta")
        .filter(|p| p.1.is_none())
        .and_then(|p| String::from_utf8(p.2.clone()).ok())
    else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    // Room for the longest text and note, with quotes and line breaks escaped.
    if gtm_areas::write::len16(&raw_meta) > 400_000 {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    }
    let Ok(meta) = serde_json::from_str::<Value>(&raw_meta) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let selection = clean(&meta["selection"], limits::TEXT);
    let folder = clean(&meta["folder"], limits::FOLDER);
    let input = json!({
        "url": meta["url"], "title": clean(&meta["title"], limits::TITLE), "text": selection,
        "note": clean(&meta["note"], limits::NOTE), "folder": if folder.is_empty() { "-".into() } else { folder },
    });
    let c = match swipe::clean_input(&input) {
        Ok(c) => c,
        Err(why) => return error(StatusCode::BAD_REQUEST, &why),
    };
    let hint = meta["type"]
        .as_str()
        .filter(|t| swipe::is_type(t))
        .map(str::to_owned);
    let id = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
    let files = &api.ig.files;
    let (mut shot, mut picture) = (None::<String>, "none");
    if let Some((_, Some(_), bytes)) = get("shot") {
        if bytes.len() > MAX_SHOT {
            return error(StatusCode::PAYLOAD_TOO_LARGE, "That picture is over 5 MB");
        }
        let Some((ext, ty)) = gtm_files::sniff_image(bytes) else {
            return error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Only JPEG, PNG or WebP pictures",
            );
        };
        if files.ready() {
            let key = format!("swipe/{}/{id}.{ext}", company_dir(&m.company_id));
            match files.put(&key, bytes, ty).await {
                Ok(()) => {
                    shot = Some(key);
                    picture = "saved";
                }
                Err(e) => {
                    eprintln!(
                        "[swipe] picture not stored: {}",
                        gtm_areas::toolkit::js::slice(&e.to_string(), 60)
                    );
                    picture = "failed";
                }
            }
        } else {
            picture = "off";
        }
    }
    // An ad's video, from the ad site's own media server only, up to 60 MB. Never fails the save.
    let mut video = None::<String>;
    let vurl = meta["video"]
        .as_str()
        .map(|v| gtm_areas::toolkit::js::slice(v, 2000))
        .unwrap_or_default();
    if !vurl.is_empty() && files.ready() {
        match fetch_video(&vurl, &m.company_id, &id, files).await {
            Ok(v) => video = v,
            Err(e) => eprintln!(
                "[swipe] video not stored: {}",
                gtm_areas::toolkit::js::slice(&e, 60)
            ),
        }
    }
    let also: Vec<String> = meta["also"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| clean(x, limits::FOLDER))
                .filter(|x| !x.is_empty())
                .take(5)
                .collect()
        })
        .unwrap_or_default();
    let context = clean(&meta["context"], 4000);
    let desc = clean(&meta["desc"], 600);
    let t = swipe::auto_tag(
        &TagInput {
            url: gtm_areas::write::t(&c["url"]),
            title: gtm_areas::write::t(&c["title"]),
            text: Some(if context.is_empty() {
                selection
            } else {
                context
            }),
            desc: Some(desc),
            hint,
        },
        &m.company_id,
        api.ig.maker.providers.as_ref(),
    )
    .await;
    let tags: Vec<String> = std::iter::once(t.platform.clone())
        .chain(t.tags.clone())
        .filter(|x| !x.is_empty() && x != "Web")
        .collect();
    let mut item = json!({
        "id": id, "folder": if c["folder"] == "-" { json!("") } else { c["folder"].clone() }, "type": t.kind,
        "title": c["title"], "url": c["url"],
    });
    let o = item.as_object_mut().expect("object");
    for k in ["text", "note"] {
        if let Some(v) = c.get(k) {
            o.insert(k.into(), v.clone());
        }
    }
    o.insert("tags".into(), json!(tags));
    o.insert("auto".into(), json!(true));
    if !t.why.is_empty() {
        o.insert("why".into(), json!(t.why));
    }
    let by = if m.user.name.is_empty() {
        m.user.email.clone()
    } else {
        m.user.name.clone()
    };
    o.insert("by".into(), json!(by));
    o.insert("at".into(), json!(chrono::Utc::now().timestamp_millis()));
    // A paste in the app says so; everything else came from our Chrome extension.
    o.insert(
        "source".into(),
        json!(if meta["source"] == "app" {
            "app"
        } else {
            "extension"
        }),
    );
    if let Some(s) = &shot {
        o.insert("shot".into(), json!(s));
        if let Some(w) = dim(&meta["w"]) {
            o.insert("shotW".into(), json!(w));
        }
        if let Some(h) = dim(&meta["h"]) {
            o.insert("shotH".into(), json!(h));
        }
    }
    if !also.is_empty() {
        o.insert("also".into(), json!(also));
    }
    if let Some(v) = &video {
        o.insert("video".into(), json!(v));
    }
    if let Err(e) = swipe::add_to_inbox(&api.db, &m.company_id, &item).await {
        eprintln!("/api/swipe/save: {e}");
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
    }
    Json(json!({ "video": video.is_some(), "ok": true, "id": id, "type": t.kind, "tags": tags, "why": t.why, "picture": picture }))
        .into_response()
}

async fn fetch_video(
    vurl: &str,
    company: &str,
    id: &str,
    files: &gtm_files::Store,
) -> Result<Option<String>, String> {
    let u = url::Url::parse(vurl).map_err(|e| e.to_string())?;
    let host_ok = regex::Regex::new(
        r"(?i)(^|\.)(fbcdn\.net|cdninstagram\.com|licdn\.com|tiktokcdn(-[a-z]+)?\.com|tiktokcdn\.com|byteoversea\.com|ibyteimg\.com)$",
    )
    .expect("re");
    if u.scheme() != "https" || !host_ok.is_match(u.host_str().unwrap_or("")) {
        return Ok(None);
    }
    const MAX: usize = 60 * 1024 * 1024;
    let r = gtm_providers::http_builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?
        .get(u)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let ty = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let len: usize = r
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if !r.status().is_success()
        || !(ty.starts_with("video/mp4") || ty.starts_with("video/webm"))
        || len > MAX
    {
        return Ok(None);
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MAX {
        return Ok(None);
    }
    let ext = if ty.contains("webm") { "webm" } else { "mp4" };
    let key = format!("swipe/{}/{id}.{ext}", company_dir(company));
    files
        .put(
            &key,
            &bytes,
            if ext == "webm" {
                "video/webm"
            } else {
                "video/mp4"
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(key))
}

pub async fn inbox_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match swipe::read_inbox(&api.db, &m.company_id).await {
        Ok(items) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "items": items })),
        )
            .into_response(),
        Err(_) => Json(json!({ "items": [] })).into_response(),
    }
}
pub async fn inbox_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&headers, &Method::POST) {
        return refuse();
    }
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Ok(b) = serde_json::from_slice::<Value>(&body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let ok = regex::Regex::new("^[a-z0-9]{1,40}$").expect("re");
    let ids: Vec<String> = b["ack"]
        .as_array()
        .into_iter()
        .flatten()
        .map(gtm_areas::toolkit::js::string)
        .filter(|x| ok.is_match(x))
        .take(200)
        .collect();
    if let Err(e) = swipe::clear_inbox(&api.db, &m.company_id, &ids).await {
        eprintln!("/api/swipe/inbox: {e}");
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
    }
    Json(json!({ "ok": true })).into_response()
}

/// A saved picture, for members of the company that saved it.
pub async fn file(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let k = q.get("k").map_or("", String::as_str);
    if !gtm_files::safe_key(k) || !k.starts_with(&format!("swipe/{}/", company_dir(&m.company_id)))
    {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    serve(
        &api.ig.files,
        k,
        |ext| {
            match ext {
                "jpg" => "image/jpeg",
                "png" => "image/png",
                "webp" => "image/webp",
                "mp4" => "video/mp4",
                "webm" => "video/webm",
                _ => "application/octet-stream",
            }
            .into()
        },
        None,
    )
    .await
}

/// R2 answers through a signed link; without R2 the bytes come from the local folder.
pub(crate) async fn serve(
    files: &gtm_files::Store,
    k: &str,
    ty: impl Fn(&str) -> String,
    attachment: Option<&str>,
) -> Response {
    if let Some(url) = files.signed_url(k) {
        return (
            StatusCode::FOUND,
            [
                (header::LOCATION, url),
                (header::CACHE_CONTROL, "private, max-age=3000".into()),
            ],
        )
            .into_response();
    }
    let Some(bytes) = files.read_local(k).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let mut r = (
        [
            (header::CONTENT_TYPE, ty(k.rsplit('.').next().unwrap_or(""))),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable".into(),
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        ],
        bytes,
    )
        .into_response();
    if let Some(a) = attachment {
        r.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            header::HeaderValue::from_str(a).expect("header"),
        );
    }
    r
}
