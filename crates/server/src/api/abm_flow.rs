//! ABM flows: `/api/abm/flow*`, `/api/abm/mail`, `/api/abm/hooks/mail/{app}/{token}`, `/api/abm/mailbox`,
//! `/api/abm/email-campaigns`. Also the ABM route wrapper (Node `pipeline/abm/http.ts` handle) the LinkedIn routes use.

use super::{Api, error};
use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_flow::{email, mailbox, store, sync::kick};
use gtm_areas::abm_linkedin::{Fail, R};
use gtm_auth::member::{Access, Member, default_need};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(super) fn auth_err(e: gtm_auth::member::AuthError) -> Response {
    let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
    (status, [("content-type", "application/json")], e.body()).into_response()
}

/// Signed in, in an approved company, with `need` on ABM (Node `requireMember({ agent: "abm", level })`).
pub(super) async fn abm_member(
    api: &Api,
    headers: &HeaderMap,
    need: Access,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("abm", need).map_err(auth_err)?;
    Ok(m)
}

/// Node `handle`: the member, then the JSON body (over `max` → 413 "Too large", bad JSON → 400 "Bad request").
pub(super) async fn prep(
    api: &Api,
    headers: &HeaderMap,
    body: Option<&[u8]>,
    need: Access,
    max: usize,
) -> Result<(Member, Value), Response> {
    let m = abm_member(api, headers, need).await?;
    let b = match body {
        None => json!({}),
        Some(b) if b.len() > max => return Err(error(StatusCode::PAYLOAD_TOO_LARGE, "Too large")),
        Some([]) => json!({}),
        Some(b) => match serde_json::from_slice::<Value>(b) {
            Ok(v) => v,
            Err(_) => return Err(error(StatusCode::BAD_REQUEST, "Bad request")),
        },
    };
    Ok((m, b))
}

/// Node `handle`'s answer: the value, AbmError → its status `{ error, code? }`, LinkedIn's refusal → 422/429
/// "LinkedIn said: …", anything else → a calm 503 (details only in our logs).
pub(super) fn done(path: &str, r: R<Value>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(Fail::Abm {
            status,
            message,
            code,
        }) => {
            let mut b = json!({ "error": message });
            if !code.is_empty() {
                b["code"] = json!(code);
            }
            (
                StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
                Json(b),
            )
                .into_response()
        }
        Err(Fail::LinkedIn {
            status, message, ..
        }) => error(
            if status == 429 {
                StatusCode::TOO_MANY_REQUESTS
            } else {
                StatusCode::UNPROCESSABLE_ENTITY
            },
            &format!("LinkedIn said: {message}"),
        ),
        Err(Fail::Other(e)) => {
            eprintln!("abm route {path} {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "That didn't work. Try again in a minute.",
            )
        }
    }
}

fn flow_of(api: &Api) -> gtm_areas::abm_flow::linkedin::Flow<'_> {
    gtm_areas::abm_flow::linkedin::Flow {
        li: &api.abm_li,
        store: &api.ads.files,
    }
}

/// GET /api/abm/flow: the document and its version (an empty one, version 0, before the first save).
pub async fn flow_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/flow",
        async {
            let (doc, version) = store::load(&api.db, &m.company_id).await?;
            Ok(if version == 0 {
                let lead = if m.user.name.is_empty() {
                    "You"
                } else {
                    &m.user.name
                };
                json!({ "doc": store::empty_flow(lead), "version": 0 })
            } else {
                json!({ "doc": doc, "version": version })
            })
        }
        .await,
    )
}

/// PUT /api/abm/flow { doc, version }: saved if nobody saved since; 409 otherwise.
pub async fn flow_put(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, 4_000_000).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/flow",
        async {
            let doc = &b["doc"];
            if !doc.is_object() || doc["v"] != 1 {
                return Err(Fail::abm(400, "That isn't an ABM document"));
            }
            if !super::public::can_build_plays(&api, &headers, &m).await {
                let (cur, _) = store::load(&api.db, &m.company_id).await?;
                if let Some(why) = gtm_areas::abm_flow::graph::customer_play_change(Some(&cur), doc)
                {
                    return Err(Fail::code(403, why, "not_builder"));
                }
            }
            let version = {
                let v = gtm_areas::abm_linkedin::util::js_num(&b["version"]);
                if v.is_finite() { v.trunc() as i64 } else { 0 }
            };
            match store::save(&api.db, &m.company_id, doc, version).await {
                Ok(v) => {
                    kick(&api.db, &m.company_id).await;
                    Ok(json!({ "version": v }))
                }
                Err(store::SaveError::Conflict) => Err(Fail::code(
                    409,
                    "Changed somewhere else · reloaded",
                    "conflict",
                )),
                Err(store::SaveError::Db(e)) => Err(e.into()),
            }
        }
        .await,
    )
}

const MAX_PICTURE: usize = 5 * 1024 * 1024;

/// POST /api/abm/flow/upload (the picture's bytes): kept full size for LinkedIn; read back through /api/ads/file.
pub async fn flow_upload(State(api): State<Api>, headers: HeaderMap, body: Body) -> Response {
    let m = match abm_member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let len = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    if len > MAX_PICTURE as f64 {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Keep the picture under 5 MB");
    }
    let bytes = match axum::body::to_bytes(body, MAX_PICTURE + 1).await {
        Ok(b) => b,
        Err(_) => return error(StatusCode::PAYLOAD_TOO_LARGE, "Keep the picture under 5 MB"),
    };
    if bytes.is_empty() {
        return error(StatusCode::BAD_REQUEST, "No picture");
    }
    if bytes.len() > MAX_PICTURE {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Keep the picture under 5 MB");
    }
    let Some((ext, ty)) = gtm_files::sniff_image(&bytes) else {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Use a PNG or JPG");
    };
    let key = format!(
        "{}up-{}.{ext}",
        gtm_areas::ads::make::ad_prefix(&m.company_id),
        gtm_areas::abm_linkedin::util::rand_bytes::<9>()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    if let Err(e) = api.ads.files.put(&key, &bytes, ty).await {
        return super::public::public_error(StatusCode::SERVICE_UNAVAILABLE, &e.to_string());
    }
    Json(json!({ "url": format!("/api/ads/file?k={}", gtm_areas::abm_linkedin::util::encode_uri_component(&key)) })).into_response()
}

/// POST /api/abm/flow/campaigns/{id}/linkedin { action }: draft (edit), companies / start / pause / resume (approve).
pub async fn flow_campaign_linkedin(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let action = serde_json::from_slice::<Value>(&body)
        .ok()
        .map(|b| {
            if b["action"].is_null() {
                String::new()
            } else {
                gtm_areas::abm_linkedin::util::js_str(&b["action"])
            }
        })
        .unwrap_or_default();
    let need = match action.as_str() {
        "draft" => Access::Edit,
        "companies" | "start" | "pause" | "resume" => Access::Approve,
        _ => Access::View,
    };
    let (m, _) = match prep(&api, &headers, Some(&body), need, 100_000).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let id = gtm_areas::abm_linkedin::util::cut(&id, 60);
    let f = flow_of(&api);
    let co = &m.company_id;
    let r = match action.as_str() {
        "draft" => f.push_draft(co, &id).await,
        "companies" => f.update_companies(co, &id).await,
        "start" => f.start(co, &id).await,
        "pause" => f.set_paused(co, &id, true).await,
        "resume" => f.set_paused(co, &id, false).await,
        _ => Err(Fail::abm(
            400,
            "Pick draft, start, pause, resume or companies",
        )),
    };
    done(
        "/api/abm/flow/campaigns/linkedin",
        r.map(|l| json!({ "linkedin": l })),
    )
}

/// GET /api/abm/mailbox: who has a mailbox connected. POST { disconnect }, else connect { box }.
pub async fn mailbox_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done("/api/abm/mailbox", async {
        // The app's composioReady(): a shared key, or each company's own (the default).
        let ready = (std::env::var("COMPOSIO_SHARED").as_deref() == Ok("yes")
            && std::env::var("COMPOSIO_API_KEY").is_ok_and(|v| !v.is_empty()))
            || std::env::var("COMPOSIO_PER_COMPANY").as_deref() != Ok("no");
        Ok(json!({ "mailboxes": mailbox::mailboxes(&api.db, &m.company_id).await?, "me": m.user.email, "ready": ready, "replies": "manual" }))
    }
    .await)
}
/// GET /api/abm/mailbox/callback: back from the mailbox sign-in. Check the person's account is active, then return to
/// ABM Settings.
pub async fn mailbox_callback(State(api): State<Api>, headers: HeaderMap) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let status = match mailbox::refresh_mailbox(&api.db, &m.company_id, &m.user.email).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("abm mailbox callback {e}");
            "failed"
        }
    };
    let app = std::env::var("APP_URL")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|_| "http://localhost:3300".into());
    let app = app.trim_end_matches('/');
    let to = format!(
        "{app}/abm/settings?mailbox={}#mailbox",
        if status == "active" {
            "connected"
        } else {
            "failed"
        }
    );
    (StatusCode::SEE_OTHER, [(axum::http::header::LOCATION, to)]).into_response()
}
pub async fn mailbox_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, 100_000).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let t = gtm_areas::abm_linkedin::util::truthy;
    done(
        "/api/abm/mailbox",
        async {
            if t(&b["disconnect"]) {
                mailbox::disconnect_mailbox(&api.db, &m.company_id, &m.user.email).await?;
                return Ok(
                    json!({ "mailboxes": mailbox::mailboxes(&api.db, &m.company_id).await? }),
                );
            }
            // { box: "gmail" | "outlook" }; Gmail unless Outlook is asked for.
            let provider = if b["box"] == "outlook" {
                "outlook"
            } else {
                "gmail"
            };
            mailbox::connect_mailbox(&api.db, &m.company_id, &m.user.email, provider).await
        }
        .await,
    )
}

/// GET /api/abm/email-campaigns: the customer's Instantly / Smartlead campaigns.
pub async fn email_campaigns(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require("abm", default_need("GET")) {
        return auth_err(e);
    }
    let mut tools = email::email_tools(&api.db, &api.abm_mail.http, &m.company_id).await;
    // A tool that couldn't be read says so in our words, never the library's or the supplier's.
    for t in &mut tools {
        if let Some(e) = t.get("error").and_then(Value::as_str) {
            let shown = super::public::public_message(e, "Couldn't read the campaigns");
            t["error"] = json!(shown);
        }
    }
    Json(json!({ "tools": tools })).into_response()
}

/// GET /api/abm/mail: gift choices (?app=snappy: Snappy's campaigns, else Goody's), or ?hooks=1: the webhook links.
pub async fn mail_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require("outbound", default_need("GET")) {
        return auth_err(e);
    }
    if q.get("hooks").is_some_and(|v| !v.is_empty()) {
        return match api.abm_mail.mail_hook_urls(&m.company_id).await {
            Ok(h) => Json(json!({ "hooks": h })).into_response(),
            Err(e) => {
                eprintln!("/api/abm/mail hooks {e}");
                error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
            }
        };
    }
    let app = if q.get("app").map(String::as_str) == Some("snappy") {
        "snappy"
    } else {
        "goody"
    };
    let gifts = api
        .abm_mail
        .gift_options(&m.company_id, app)
        .await
        .unwrap_or_default();
    Json(json!({ "gifts": gifts })).into_response()
}

/// POST /api/abm/mail { app, api_key } | { app, disconnect } | { app, webhook_secret }.
pub async fn mail_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require("outbound", Access::Edit) {
        return auth_err(e);
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or(json!({}));
    let app = b["app"]
        .as_str()
        .filter(|a| gtm_areas::abm_flow::mail::MAIL_APPS.contains(a));
    let Some(app) = app else {
        return error(StatusCode::BAD_REQUEST, "Pick a mail tool");
    };
    let mail = &api.abm_mail;
    let ws = &m.company_id;
    let r: Result<Value, String> = async {
        if gtm_areas::abm_linkedin::util::truthy(&b["disconnect"]) {
            mail.disconnect_mail(ws, app)
                .await
                .map_err(|e| e.to_string())?;
            return Ok(json!({ "ok": true }));
        }
        if b.get("webhook_secret").is_some() {
            let v = if b["webhook_secret"].is_null() {
                String::new()
            } else {
                gtm_areas::abm_linkedin::util::js_str(&b["webhook_secret"])
            };
            let v = v.trim();
            mail.set_mail_signing(ws, app, (!v.is_empty()).then_some(v))
                .await?;
            return Ok(json!({ "signed": !v.is_empty() }));
        }
        let key = if b["api_key"].is_null() {
            String::new()
        } else {
            gtm_areas::abm_linkedin::util::js_str(&b["api_key"])
        };
        Ok(json!({ "mode": mail.connect_mail(ws, app, &key).await? }))
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e),
    }
}

/// POST /api/abm/hooks/mail/{app}/{token}: a mail tool's delivery event (public; the token names the company).
pub async fn mail_hook(
    State(api): State<Api>,
    headers: HeaderMap,
    Path((app, token)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    if !gtm_areas::abm_flow::mail::MAIL_APPS.contains(&app.as_str()) {
        return error(StatusCode::NOT_FOUND, "Unknown webhook");
    }
    let ws = match api.abm_mail.workspace_for_token(&token).await {
        Ok(Some(ws)) => ws,
        Ok(None) => return error(StatusCode::NOT_FOUND, "Unknown webhook"),
        Err(e) => {
            eprintln!("abm mail hook {e}");
            return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
        }
    };
    let raw = String::from_utf8_lossy(&body).into_owned();
    let get = |k: &str| {
        headers
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    match api.abm_mail.receive_mail_hook(&ws, &app, &raw, &get).await {
        Ok((status, b)) => (
            StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
            Json(b),
        )
            .into_response(),
        Err(e) => {
            eprintln!("abm mail hook {}", e.message());
            error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
        }
    }
}
