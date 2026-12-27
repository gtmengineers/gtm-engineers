//! The proof library, ebooks, Make-version jobs and link previews: `/api/abm/proof*`, `/api/abm/lp/ebooks*`,
//! `/api/abm/lp/jobs/<id>`, `/api/abm/lp/pages/<id>/audience/<vid>/{make,change}`, `/api/abm/lp/pages/<id>/share`,
//! the public `/api/lp/share/<co>/<file>` and the ebook reader `/a/<asset>/<edition>`. Node: `app/api/abm/proof/**`,
//! `app/api/abm/lp/{ebooks,jobs}/**`, `app/api/abm/lp/pages/[id]/{audience/[vid]/{make,change},share}`,
//! `app/api/lp/share/[co]/[file]`, `app/a/[asset]/[edition]`.

use super::{MAX, Need, fail, handle, json_err, member, not_found, qget, qhas};
use crate::api::Api;
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, FromRequest, Multipart, Path, RawQuery, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use gtm_areas::abm_lp::{base, make as J, pages as P, proof as F, serve, share};
use serde_json::{Value, json};

pub fn add(mut r: Router<Api>, sw: &dyn Fn(&str) -> bool) -> Router<Api> {
    if sw("/api/abm/proof") {
        r = r.route("/api/abm/proof", get(proof_list).post(proof_create));
    }
    if sw("/api/abm/proof/[id]") {
        r = r.route(
            "/api/abm/proof/{id}",
            patch(proof_update).delete(proof_delete),
        );
    }
    if sw("/api/abm/lp/ebooks") {
        r = r.route("/api/abm/lp/ebooks", get(ebook_list).post(ebook_create));
    }
    if sw("/api/abm/lp/ebooks/[id]") {
        r = r.route(
            "/api/abm/lp/ebooks/{id}",
            get(ebook_get).patch(ebook_update).delete(ebook_delete),
        );
    }
    if sw("/api/abm/lp/ebooks/[id]/preview") {
        r = r.route("/api/abm/lp/ebooks/{id}/preview", get(ebook_preview));
    }
    if sw("/api/abm/lp/ebooks/[id]/pdf") {
        r = r.route("/api/abm/lp/ebooks/{id}/pdf", get(ebook_pdf));
    }
    if sw("/api/abm/lp/jobs/[jobId]") {
        r = r.route("/api/abm/lp/jobs/{job}", get(job_get).post(job_post));
    }
    if sw("/api/abm/lp/pages/[id]/audience/[vid]/make") {
        r = r.route(
            "/api/abm/lp/pages/{id}/audience/{vid}/make",
            get(make_list).post(make_start),
        );
    }
    if sw("/api/abm/lp/pages/[id]/audience/[vid]/change") {
        r = r.route(
            "/api/abm/lp/pages/{id}/audience/{vid}/change",
            post(change_start),
        );
    }
    if sw("/api/abm/lp/pages/[id]/share") {
        // Room for a 5 MB picture plus the form around it (bigger bodies fail as a bad form).
        r = r.route(
            "/api/abm/lp/pages/{id}/share",
            get(share_get)
                .post(share_post)
                .layer(DefaultBodyLimit::max(12_000_000)),
        );
    }
    if sw("/api/lp/share/[co]/[file]") {
        r = r.route("/api/lp/share/{co}/{file}", get(share_public));
    }
    if sw("/a/[asset]/[edition]") {
        r = r.route("/a/{asset}/{edition}", get(reader));
    }
    r
}

// ---- proof --------------------------------------------------------------------------------------------------------------
async fn proof_list(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/proof",
        &method,
        &headers,
        &body,
        Need::NoAgent,
        MAX,
        |m, _| async move {
            let items = F::list_proof(&lp, &m.company_id).await?;
            let ebooks: Vec<Value> = F::list_ebooks(&lp, &m.company_id)
                .await?
                .iter()
                .map(|e| {
                    let eds: Vec<Value> = e["editions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|x| {
                            let mut o = serde_json::Map::new();
                            for k in ["id", "name", "industries", "versionIds"] {
                                if let Some(v) = x.get(k) {
                                    o.insert(k.into(), v.clone());
                                }
                            }
                            Value::Object(o)
                        })
                        .collect();
                    json!({ "id": e["id"], "title": e["title"], "editions": eds })
                })
                .collect();
            Ok(json!({ "items": items, "ebooks": ebooks }))
        },
    )
    .await
}
async fn proof_create(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/proof",
        &method,
        &headers,
        &body,
        Need::NoAgent,
        50_000,
        |m, b| async move {
            if base::truthy(&b["import"]) {
                return F::import_proof(&lp, &m.company_id, &base::js_str(&b["import"]), &b["url"])
                    .await;
            }
            let b = if b.is_null() { json!({}) } else { b };
            Ok(json!({ "item": F::create_proof(&lp, &m.company_id, &b, "manual").await? }))
        },
    )
    .await
}
async fn proof_update(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/proof/[id]",
        &method,
        &headers,
        &body,
        Need::NoAgent,
        50_000,
        |m, b| async move {
            let b = if b.is_null() { json!({}) } else { b };
            Ok(json!({ "item": F::update_proof(&lp, &m.company_id, &id, &b).await? }))
        },
    )
    .await
}
async fn proof_delete(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/proof/[id]",
        &method,
        &headers,
        &body,
        Need::NoAgent,
        MAX,
        |m, _| async move { F::delete_proof(&lp, &m.company_id, &id).await },
    )
    .await
}

// ---- ebooks -------------------------------------------------------------------------------------------------------------
async fn ebook_list(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/ebooks",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move { Ok(json!({ "ebooks": F::list_ebooks(&lp, &m.company_id).await? })) },
    )
    .await
}
async fn ebook_create(
    State(api): State<Api>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/ebooks",
        &method,
        &headers,
        &body,
        Need::Edit,
        200_000,
        |m, b| async move {
            let b = if b.is_null() { json!({}) } else { b };
            Ok(json!({ "ebook": F::create_ebook(&lp, &m.company_id, &b).await? }))
        },
    )
    .await
}
async fn ebook_get(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    let editor = qhas(q.as_deref(), "editor");
    handle(
        &api,
        "/api/abm/lp/ebooks/[id]",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            if editor {
                return F::ebook_editor_model(&lp, &m.company_id, &id).await;
            }
            Ok(json!({ "ebook": F::get_ebook(&lp, &m.company_id, &id).await? }))
        },
    )
    .await
}
async fn ebook_update(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/ebooks/[id]",
        &method,
        &headers,
        &body,
        Need::Edit,
        200_000,
        |m, b| async move {
            let b = if b.is_null() { json!({}) } else { b };
            Ok(json!({ "ebook": F::update_ebook(&lp, &m.company_id, &id, &b).await? }))
        },
    )
    .await
}
async fn ebook_delete(
    State(api): State<Api>,
    Path(id): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/ebooks/[id]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, _| async move { F::delete_ebook(&lp, &m.company_id, &id).await },
    )
    .await
}
/// A signed-in preview of an edition (fresh, no PDF). Anything wrong is a plain 404.
async fn ebook_preview(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    let m = match member(&api, &headers, Need::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let ed = qget(q.as_deref(), "edition").unwrap_or_else(|| "base".into());
    match F::preview_ebook(&api.lp, &m.company_id, &id, &ed).await {
        Ok(html) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::HeaderName::from_static("x-robots-tag"), "noindex"),
                (header::CACHE_CONTROL, "no-store"),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "script-src 'unsafe-inline'; frame-ancestors 'self'",
                ),
            ],
            html,
        )
            .into_response(),
        Err(_) => not_found(),
    }
}
/// The editor's "Download PDF": built fresh, never stored.
async fn ebook_pdf(
    State(api): State<Api>,
    Path(id): Path<String>,
    RawQuery(q): RawQuery,
    headers: HeaderMap,
) -> Response {
    let m = match member(&api, &headers, Need::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let ed = qget(q.as_deref(), "edition").unwrap_or_else(|| "base".into());
    match F::preview_ebook_pdf(&api.lp, &m.company_id, &id, &ed).await {
        Ok((bytes, name)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/pdf".to_owned()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("inline; filename=\"{name}.pdf\""),
                ),
                (
                    header::HeaderName::from_static("x-robots-tag"),
                    "noindex".to_owned(),
                ),
                (header::CACHE_CONTROL, "no-store".to_owned()),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => not_found(),
    }
}

// ---- jobs ---------------------------------------------------------------------------------------------------------------
async fn job_get(
    State(api): State<Api>,
    Path(job): Path<String>,
    RawQuery(q): RawQuery,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    let after = qget(q.as_deref(), "after");
    handle(
        &api,
        "/api/abm/lp/jobs/[jobId]",
        &method,
        &headers,
        &body,
        Need::View,
        MAX,
        |m, _| async move {
            Ok(json!({ "job": J::wait_job(&lp, &m.company_id, &job, after.as_deref()).await? }))
        },
    )
    .await
}
async fn job_post(
    State(api): State<Api>,
    Path(job): Path<String>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/jobs/[jobId]",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move {
            if !base::truthy(&b["undo"]) {
                return Ok(json!({ "job": J::get_job(&lp, &m.company_id, &job).await? }));
            }
            let mut r = J::undo_job(&lp, &m.company_id, &job).await?;
            r["job"] = J::get_job(&lp, &m.company_id, &job).await?;
            Ok(r)
        },
    )
    .await
}
async fn make_list(
    State(api): State<Api>,
    Path((id, vid)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(&api, "/api/abm/lp/pages/[id]/audience/[vid]/make", &method, &headers, &body, Need::View, MAX, |m, _| async move {
        Ok(json!({ "jobs": J::list_jobs(&lp, &m.company_id, &id, &vid).await? }))
    })
    .await
}
async fn make_start(
    State(api): State<Api>,
    Path((id, vid)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience/[vid]/make",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move { J::start_make(&lp, &m.company_id, &id, &vid, &b).await },
    )
    .await
}
async fn change_start(
    State(api): State<Api>,
    Path((id, vid)): Path<(String, String)>,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let lp = api.lp.clone();
    handle(
        &api,
        "/api/abm/lp/pages/[id]/audience/[vid]/change",
        &method,
        &headers,
        &body,
        Need::Edit,
        MAX,
        |m, b| async move { J::start_change(&lp, &m.company_id, &id, &vid, &b).await },
    )
    .await
}

// ---- link previews ------------------------------------------------------------------------------------------------------
/// The page's auto picture as publish would draw it (the editor's preview).
async fn share_get(State(api): State<Api>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let m = match member(&api, &headers, Need::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let lp = &api.lp;
    let page = match P::get_page(lp, &m.company_id, &id).await {
        Ok(p) => p,
        Err(e) if !e.is_internal() => return fail("/api/abm/lp/pages/[id]/share", e),
        Err(e) => {
            eprintln!("lp share preview {}", e.message);
            return json_err(500, "Couldn't draw the picture");
        }
    };
    let brand = serve::brand_of(lp, &m.company_id).await;
    let site = match serve::domain_of(lp, &m.company_id).await {
        Ok(d) => serve::site_of(&d),
        Err(e) => {
            eprintln!("lp share preview {}", e.message);
            return json_err(500, "Couldn't draw the picture");
        }
    };
    let where_ = if base::truthy(&site) {
        format!(
            "{}{}",
            base::js_str(&site["host"]),
            base::js_str(&site["prefix"])
        )
    } else {
        base::js_str(&brand["name"])
    };
    let png = share::draw_share(lp, &share::share_input(&page, &brand, &where_)).await;
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "private, max-age=60"),
        ],
        png,
    )
        .into_response()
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
/// Upload the page's own link picture (form field `file`) → `{ key }`.
async fn share_post(State(api): State<Api>, headers: HeaderMap, req: Request) -> Response {
    if !same_origin(&api, &headers) {
        return json_err(403, "Not allowed from here");
    }
    let m = match member(&api, &headers, Need::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Ok(mut form) = Multipart::from_request(req, &()).await else {
        return json_err(400, "Bad request");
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
                        Err(_) => return json_err(400, "Bad request"),
                    }
                }
            }
            Ok(None) => break,
            Err(_) => return json_err(400, "Bad request"),
        }
    }
    let Some(bytes) = file else {
        return json_err(400, "Pick a picture");
    };
    if bytes.len() > 5_000_000 {
        return json_err(413, "That picture is over 5 MB");
    }
    if !api.lp.files.ready() {
        return json_err(503, "Uploads aren't set up yet");
    }
    match share::upload_share(&api.lp, &m.company_id, &bytes).await {
        Ok(key) => axum::Json(json!({ "key": key })).into_response(),
        Err(e) => {
            let msg = if e.message.starts_with("Use ") {
                e.message.as_str()
            } else {
                "Couldn't save the picture. Try again."
            };
            json_err(415, msg)
        }
    }
}
/// A stored link picture (public; LinkedIn, Slack and the rest fetch it).
async fn share_public(
    State(api): State<Api>,
    Path((co, file)): Path<(String, String)>,
) -> Response {
    let co_ok = (1..=64).contains(&co.len())
        && co
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
    // ^(a|up)-[a-z0-9]{8,40}\.(png|jpg|webp)$
    let file_ok = {
        let rest = file
            .strip_prefix("a-")
            .or_else(|| file.strip_prefix("up-"))
            .unwrap_or("");
        let (stem, ext) = rest.rsplit_once('.').unwrap_or(("", ""));
        matches!(ext, "png" | "jpg" | "webp")
            && (8..=40).contains(&stem.len())
            && stem
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    if !co_ok || !file_ok {
        return not_found();
    }
    let Some(b) = share::read_share(&api.lp, &format!("lp-share/{co}/{file}")).await else {
        let mut r = not_found();
        r.headers_mut().insert(
            header::CACHE_CONTROL,
            "public, max-age=60".parse().expect("h"),
        );
        return r;
    };
    let ty = match file.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        _ => "image/webp",
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, ty),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        ],
        b,
    )
        .into_response()
}
/// The ebook reader (public, signed link): the edition's HTML, or `&pdf=1` its PDF.
async fn reader(
    State(api): State<Api>,
    Path((asset, edition)): Path<(String, String)>,
    RawQuery(q): RawQuery,
) -> Response {
    let t = qget(q.as_deref(), "t");
    let pdf = qhas(q.as_deref(), "pdf");
    match F::serve_ebook(&api.lp, &asset, &edition, t.as_deref(), pdf).await {
        Ok((status, hs, body)) => {
            let mut r =
                (StatusCode::from_u16(status).unwrap_or(StatusCode::OK), body).into_response();
            for (k, v) in hs {
                if let (Ok(k), Ok(v)) = (header::HeaderName::from_bytes(k.as_bytes()), v.parse()) {
                    r.headers_mut().insert(k, v);
                }
            }
            r
        }
        Err(e) => {
            eprintln!("ebook reader {}", e.message);
            (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
        }
    }
}
