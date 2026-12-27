//! PR & Media (Node `app/api/pr/*`): the press desk, journalist requests, angles, journalists and lists, pitches,
//! podcasts, guest posts, listings, coverage, overview and settings. Members with PR access; approving and sending
//! need approve access. `/api/pr/inbox/webhook` is public: the mail service signs it (HMAC of "{ts}.{body}").

use super::Api;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::pr::{
    PrError, R, angles, answers, coverage, digests, guest_posts, inbox, journalists, listings,
    mail, overview, pitches, podcasts, settings,
    util::{js_number, slice16, txt},
};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

type Q = Query<HashMap<String, String>>;

fn status(n: u16) -> StatusCode {
    StatusCode::from_u16(n).unwrap_or(StatusCode::SERVICE_UNAVAILABLE)
}
fn reply(status_code: StatusCode, body: Value) -> Response {
    (status_code, Json(body)).into_response()
}
fn err(n: u16, msg: &str) -> Response {
    reply(status(n), json!({ "error": msg }))
}

async fn member(api: &Api, headers: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("pr", need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}

/// Node's `handle`: the body as JSON (empty → {}; the first 50,000 characters), our errors in plain words.
fn body_of(b: &Bytes) -> Result<Value, Response> {
    let t = String::from_utf8_lossy(b);
    if t.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&slice16(&t, 50_000)).map_err(|_| err(400, "Bad request"))
}
fn done(path: &str, r: R<Value>) -> Response {
    match r {
        Ok(v) => reply(StatusCode::OK, v),
        Err(e) if e.status > 0 => {
            let mut b = json!({ "error": e.message });
            if !e.code.is_empty() {
                b["code"] = json!(e.code);
            }
            reply(status(e.status), b)
        }
        Err(e) => {
            eprintln!("pr route {path}: {}", e.message);
            err(503, "That didn't work. Try again in a minute.")
        }
    }
}
/// `str(v, n)`: text cut to n, else "".
fn s(v: &Value, n: usize) -> String {
    v.as_str().map(|x| slice16(x, n)).unwrap_or_default()
}

macro_rules! guard {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
}

// ---- the press desk and requests ------------------------------------------------------------------------------------

async fn desk_view(api: &Api, company: &str) -> R<Value> {
    let d = mail::get_desk(&api.pr, company).await?;
    Ok(json!({
        "address": d.as_ref().map(|d| d["address"].clone()),
        "paused": d.as_ref().is_some_and(|d| gtm_areas::pr::util::truthy(&d["suspended"])),
        "ready": api.pr.mail.configured(),
        "sources": digests::SOURCES.iter().map(|s| json!({ "source": s.0, "signup": s.2 })).collect::<Vec<_>>(),
        "mail": if d.is_some() { json!(inbox::desk_mail(&api.pr, company).await?) } else { json!([]) },
    }))
}
pub async fn desk_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    match desk_view(&api, &m.company_id).await {
        Ok(v) => reply(StatusCode::OK, v),
        Err(_) => err(503, "Couldn't load that. Try again."),
    }
}
pub async fn desk_post(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let name = if m.company_name.is_empty() {
        "Our team"
    } else {
        &m.company_name
    };
    match mail::setup_desk(&api.pr, &m.company_id, name).await {
        Ok(_) => match desk_view(&api, &m.company_id).await {
            Ok(v) => reply(StatusCode::OK, v),
            Err(_) => err(
                503,
                "Couldn't set up the press desk. Try again in a minute.",
            ),
        },
        Err(e) if e.code == "not_configured" => err(
            409,
            "The press desk isn't available yet · ask your GTM Engineers team",
        ),
        Err(e) => {
            eprintln!("pr desk setup: {}", e.message);
            err(
                503,
                "Couldn't set up the press desk. Try again in a minute.",
            )
        }
    }
}

pub async fn requests_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let v = q.get("view").map_or("", String::as_str);
    let view = if inbox::VIEWS.contains(&v) { v } else { "fit" };
    let r: R<Value> = async {
        let rs = inbox::list_requests(&api.pr, &m.company_id, view).await?;
        let n = inbox::counts(&api.pr, &m.company_id).await?;
        let profile = settings::profile_for(&api.pr, &m.company_id).await?;
        let requests: Vec<Value> = rs
            .into_iter()
            .map(|mut r| {
                if r["status"] == "drafted" && gtm_areas::pr::util::truthy(&r["answer"]) {
                    let to = if r["canReply"] == true { "x" } else { "" };
                    r["flags"] = json!(answers::check_answer(&txt(&r["answer"]), &profile, Some(to)));
                }
                r
            })
            .collect();
        Ok(json!({ "requests": requests, "counts": n, "spokesperson": !profile.spokesperson.email.is_empty() }))
    }
    .await;
    match r {
        Ok(v) => reply(StatusCode::OK, v),
        Err(_) => err(503, "Couldn't load requests. Try again."),
    }
}
pub async fn request_draft(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    match answers::request_draft(&api.pr, &m.company_id, &m.user.id, &slice16(&id, 40)).await {
        Ok(v) => reply(StatusCode::OK, v),
        Err(e) if e.status > 0 => err(e.status, &e.message),
        Err(_) => err(503, "Couldn't start that. Try again in a minute."),
    }
}
pub async fn request_send(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Approve).await);
    let t = String::from_utf8_lossy(&body);
    let Ok(b) = serde_json::from_str::<Value>(if t.is_empty() { "{}" } else { &t }) else {
        return err(400, "Bad request");
    };
    match answers::approve_and_send(
        &api.pr,
        &m.company_id,
        &slice16(&id, 40),
        b["answer"].as_str(),
        b["anyway"] == true,
    )
    .await
    {
        Ok((mut row, already)) => {
            if already {
                row["already"] = json!(true);
            }
            reply(StatusCode::OK, row)
        }
        Err(e) if e.status > 0 => {
            let mut b = json!({ "error": e.message });
            if !e.code.is_empty() {
                b["code"] = json!(e.code);
            }
            reply(status(e.status), b)
        }
        Err(e) => {
            eprintln!("pr send: {}", e.message);
            err(503, "That didn't send. Try again in a few minutes.")
        }
    }
}
pub async fn request_skip(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let t = String::from_utf8_lossy(&body);
    let Ok(b) = serde_json::from_str::<Value>(if t.is_empty() { "{}" } else { &t }) else {
        return err(400, "Bad request");
    };
    match answers::skip(&api.pr, &m.company_id, &slice16(&id, 40), b["undo"] == true).await {
        Ok(v) => reply(StatusCode::OK, v),
        Err(e) if e.status > 0 => err(e.status, &e.message),
        Err(_) => err(503, "Couldn't do that. Try again."),
    }
}

pub async fn settings_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    match settings::get_settings(&api.pr, &m.company_id).await {
        Ok(v) => reply(StatusCode::OK, v),
        Err(_) => err(503, "Couldn't load that. Try again."),
    }
}
pub async fn settings_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let Ok(b) = serde_json::from_str::<Value>(&slice16(&String::from_utf8_lossy(&body), 20_000))
    else {
        return err(400, "Bad request");
    };
    match settings::save_settings(&api.pr, &m.company_id, &b).await {
        Ok(Ok(v)) => reply(StatusCode::OK, v),
        Ok(Err(e)) => err(400, &e),
        Err(_) => err(503, "Couldn't save that. Try again."),
    }
}

/// The mail service's events. No session: the signature on the raw body is the check.
pub async fn webhook(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let raw = String::from_utf8_lossy(&body).into_owned();
    if gtm_areas::pr::util::len16(&raw) > 2_000_000 {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            [("content-type", "text/plain;charset=UTF-8")],
            "Too large",
        )
            .into_response();
    }
    let h = |k: &str| headers.get(k).and_then(|v| v.to_str().ok());
    if !api
        .pr
        .mail
        .verify_webhook(&raw, h("x-timestamp"), h("x-signature"), api.pr.now_ms())
    {
        return (
            StatusCode::UNAUTHORIZED,
            [("content-type", "text/plain;charset=UTF-8")],
            "Bad signature",
        )
            .into_response();
    }
    let Ok(evt) = serde_json::from_str::<Value>(&raw) else {
        return (
            StatusCode::BAD_REQUEST,
            [("content-type", "text/plain;charset=UTF-8")],
            "Bad body",
        )
            .into_response();
    };
    let Some(e) = mail::parse_event(&evt, api.pr.now_ms()) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    if let Err(err) = inbox::handle_inbound(&api.pr, &e).await {
        eprintln!("pr inbound: {}", err.message);
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [("content-type", "text/plain;charset=UTF-8")],
            "Try again",
        )
            .into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

// ---- outreach -------------------------------------------------------------------------------------------------------

pub async fn angles_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async {
        Ok(
            json!({ "angles": angles::list_angles(&api.pr, &m.company_id, false).await?, "lastScan": angles::last_scan(&api.pr, &m.company_id).await, "scan": angles::last_scan_result(&api.pr, &m.company_id).await, "reach": angles::reach(&api.pr, &m.company_id).await? }),
        )
    };
    done("/api/pr/angles", r.await)
}
pub async fn angles_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let r = async {
        match b["action"].as_str() {
            Some("redraft") => Ok(json!({ "redrafting": angles::redraft(pr, co, uid).await? })),
            Some("add") => angles::add_angle(pr, co, uid, &b).await,
            // Known at once (already read today, no topics) comes back now; the rest shows in GET's `scan`.
            _ => angles::ask_scan(pr, co, uid, b["all"] == true).await,
        }
    };
    done("/api/pr/angles", r.await)
}
pub async fn angle_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let r = async {
        angles::dismiss_angle(
            &api.pr,
            &m.company_id,
            &id,
            gtm_areas::pr::util::truthy(&b["undo"]),
        )
        .await?;
        Ok(json!({ "ok": true }))
    };
    done("/api/pr/angles/[id]", r.await)
}

pub async fn coverage_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    done(
        "/api/pr/coverage",
        coverage::list_coverage(&api.pr, &m.company_id).await,
    )
}
pub async fn coverage_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let r = async {
        match b["action"].as_str() {
            Some("share") => coverage::share_coverage(pr, co, &s(&b["id"], 40), uid).await,
            Some("add") => {
                coverage::add_coverage(pr, co, &s(&b["url"], 600), &s(&b["title"], 300)).await?;
                coverage::list_coverage(pr, co).await
            }
            _ => {
                coverage::start_coverage(pr, co, uid).await?;
                Ok(json!({ "started": true }))
            }
        }
    };
    done("/api/pr/coverage", r.await)
}

pub async fn dont_pitch_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async {
        Ok(json!({ "list": journalists::dont_pitch_list(&api.pr, &m.company_id).await? }))
    };
    done("/api/pr/dont-pitch", r.await)
}
pub async fn dont_pitch_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let r = async {
        if gtm_areas::pr::util::truthy(&b["remove"]) {
            journalists::remove_dont_pitch(&api.pr, &m.company_id, &s(&b["remove"], 200)).await?;
        } else {
            journalists::add_dont_pitch(&api.pr, &m.company_id, &s(&b["add"], 200), "Added by you")
                .await?;
        }
        Ok(json!({ "list": journalists::dont_pitch_list(&api.pr, &m.company_id).await? }))
    };
    done("/api/pr/dont-pitch", r.await)
}

pub async fn guest_posts_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async {
        Ok(json!({ "sites": guest_posts::list_guest_posts(&api.pr, &m.company_id).await? }))
    };
    done("/api/pr/guest-posts", r.await)
}
pub async fn guest_posts_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let r = async {
        let (st, sites) = guest_posts::find_guest_posts(
            &api.pr,
            &m.company_id,
            &m.user.id,
            &s(&b["topic"], 80),
            b["more"] == true,
        )
        .await?;
        Ok(json!({ "status": st, "sites": sites }))
    };
    done("/api/pr/guest-posts", r.await)
}
pub async fn guest_post_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let r = async {
        match b["action"].as_str() {
            Some("editor") => guest_posts::set_editor(pr, co, &id, &s(&b["name"], 120)).await,
            Some("ideas") => guest_posts::ask_ideas(pr, co, uid, &id).await,
            Some("pitch") => guest_posts::pitch_editor(pr, co, uid, &id).await,
            Some("draft") => {
                let n = js_number(&b["chosen"]);
                let chosen = (n.is_finite() && n.fract() == 0.).then_some(n as i64);
                guest_posts::write_draft(pr, co, uid, &id, chosen).await
            }
            Some("live") => guest_posts::set_live(pr, co, uid, &id, &s(&b["url"], 500)).await,
            Some("check") => guest_posts::check_link(pr, co, uid, &id).await,
            Some("score") => {
                Ok(json!({ "score": guest_posts::score_draft(pr, co, uid, &id).await? }))
            }
            Some("state")
                if b["state"]
                    .as_str()
                    .is_some_and(|x| ["skipped", "idea", "accepted"].contains(&x)) =>
            {
                guest_posts::set_guest_state(pr, co, &id, &txt(&b["state"])).await?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(PrError::new(400, "Unknown action")),
        }
    };
    done("/api/pr/guest-posts/[id]", r.await)
}

pub async fn journalists_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async {
        let query = slice16(q.get("q").map_or("", String::as_str), 80);
        Ok(json!({
            "journalists": journalists::list_journalists(&api.pr, &m.company_id, q.get("list").map(String::as_str), &query).await?,
            "lists": journalists::lists(&api.pr, &m.company_id).await?,
        }))
    };
    done("/api/pr/journalists", r.await)
}
pub async fn journalists_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let r = async {
        let (st, js) = journalists::find_journalists(
            &api.pr,
            &m.company_id,
            &m.user.id,
            &s(&b["topic"], 80),
            b["more"] == true,
        )
        .await?;
        Ok(json!({ "status": st, "journalists": js }))
    };
    done("/api/pr/journalists", r.await)
}
pub async fn journalist_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    done(
        "/api/pr/journalists/[id]",
        journalists::get_journalist(&api.pr, &m.company_id, &id).await,
    )
}
pub async fn journalist_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    done(
        "/api/pr/journalists/[id]",
        journalists::update_journalist(&api.pr, &m.company_id, &id, &b).await,
    )
}
pub async fn journalist_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Approve).await);
    let _ = guard!(body_of(&body));
    done(
        "/api/pr/journalists/[id]",
        journalists::erase_journalist(&api.pr, &m.company_id, &id).await,
    )
}
pub async fn journalist_email(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let _ = guard!(body_of(&body));
    done(
        "/api/pr/journalists/[id]/email",
        journalists::find_journalist_email(&api.pr, &m.company_id, &m.user.id, &id).await,
    )
}

pub async fn listings_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    done(
        "/api/pr/listings",
        listings::get_listings(&api.pr, &m.company_id).await,
    )
}
pub async fn listings_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let st = b["state"].as_str().unwrap_or("");
    let r = async {
        match b["action"].as_str() {
            Some("reviews") => {
                listings::check_reviews(pr, co, uid).await?;
            }
            Some("ask") => listings::draft_ask(pr, co, uid).await?,
            Some("askEdit") => {
                listings::edit_ask(pr, co, &s(&b["text"], 2000)).await?;
            }
            Some("best") => return listings::find_best_lists(pr, co, uid).await,
            Some("pitchAuthor") => {
                return listings::pitch_author(pr, co, uid, &s(&b["id"], 40)).await;
            }
            Some("listState") => {
                if !["idea", "listed", "skipped"].contains(&st) {
                    return Err(PrError::new(400, "Bad state"));
                }
                listings::set_list_state(pr, co, &s(&b["id"], 40), st).await?;
            }
            Some("ph") => {
                listings::toggle_ph(pr, co, &s(&b["step"], 200)).await?;
            }
            Some("award") => {
                if !["idea", "entered", "skipped"].contains(&st) {
                    return Err(PrError::new(400, "Bad state"));
                }
                listings::set_award(pr, co, &s(&b["id"], 80), st).await?;
            }
            _ => return Err(PrError::new(400, "Unknown action")),
        }
        listings::get_listings(pr, co).await
    };
    done("/api/pr/listings", r.await)
}

pub async fn lists_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async { Ok(json!({ "lists": journalists::lists(&api.pr, &m.company_id).await? })) };
    done("/api/pr/lists", r.await)
}
pub async fn lists_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co) = (&api.pr, m.company_id.as_str());
    let r = async {
        match b["action"].as_str() {
            Some("remove") => {
                journalists::remove_from_list(pr, co, &s(&b["listId"], 40), &s(&b["id"], 40))
                    .await?
            }
            Some("notes") => {
                journalists::set_list_notes(pr, co, &s(&b["listId"], 40), &s(&b["notes"], 4000))
                    .await?
            }
            _ => {
                let ids: Vec<String> = b["ids"]
                    .as_array()
                    .map(|a| a.iter().map(|x| s(x, 40)).collect())
                    .unwrap_or_default();
                let list = s(&b["listId"], 40);
                let id = journalists::add_to_list(
                    pr,
                    co,
                    Some(list.as_str()).filter(|x| !x.is_empty()),
                    &s(&b["name"], 80),
                    &ids,
                )
                .await?;
                return Ok(json!({ "listId": id, "lists": journalists::lists(pr, co).await? }));
            }
        }
        Ok(json!({ "lists": journalists::lists(pr, co).await? }))
    };
    done("/api/pr/lists", r.await)
}

pub async fn overview_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    done(
        "/api/pr/overview",
        overview::overview(&api.pr, &m.company_id).await,
    )
}

pub async fn pitches_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r = async {
        Ok(
            json!({ "pitches": pitches::list_pitches(&api.pr, &m.company_id, q.get("kind").map_or("", String::as_str)).await? }),
        )
    };
    done("/api/pr/pitches", r.await)
}
pub async fn pitches_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let opt = |v: String| if v.is_empty() { Value::Null } else { json!(v) };
    let o = json!({
        "angleId": opt(s(&b["angleId"], 40)), "kind": opt(s(&b["kind"], 10)), "listId": opt(s(&b["listId"], 40)),
        "journalistIds": b["ids"].as_array().map(|a| a.iter().map(|x| s(x, 40)).collect::<Vec<_>>()), "title": opt(s(&b["title"], 120)),
    });
    let r = async {
        Ok(json!({ "id": pitches::create_pitch(&api.pr, &m.company_id, &m.user.id, &o).await? }))
    };
    done("/api/pr/pitches", r.await)
}
pub async fn pitch_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    done(
        "/api/pr/pitches/[id]",
        pitches::get_pitch(&api.pr, &m.company_id, &id).await,
    )
}
pub async fn pitch_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let action = b["action"].as_str().unwrap_or("");
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let msg = s(&b["msgId"], 40);
    // "Send anyway": they saw the warnings.
    let anyway = b["anyway"] == true;
    let needs_approve = ["approve", "send", "followupSend", "competitorOk"].contains(&action)
        || (action == "edit" && b["competitorOk"].is_boolean());
    let r = async {
        if needs_approve && m.require("pr", Access::Approve).is_err() {
            return Err(PrError::new(
                403,
                "You can edit here but not send. Ask an owner or admin.",
            ));
        }
        match action {
            "edit" => pitches::edit_pitch(pr, co, &id, &b).await,
            "opening" => pitches::edit_opening(pr, co, &id, &msg, &s(&b["text"], 5000)).await,
            "approve" => pitches::approve_msg(pr, co, &id, &msg, anyway).await,
            "unapprove" => pitches::unapprove_msg(pr, co, &id, &msg).await,
            "drop" => pitches::drop_msg(pr, co, &id, &msg).await,
            "send" => pitches::send_pitch(pr, co, &id).await,
            "redraft" => {
                pitches::redraft_pitch(pr, co, uid, &id).await?;
                pitches::get_pitch(pr, co, &id).await
            }
            "replied" => {
                pitches::mark_replied(pr, co, &id, &msg, gtm_areas::pr::util::truthy(&b["undo"]))
                    .await
            }
            "followup" => pitches::draft_follow_up(pr, co, &id, &msg, anyway).await,
            "followupSend" => {
                pitches::send_follow_up(pr, co, &id, &msg, b["text"].as_str(), anyway).await
            }
            _ => Err(PrError::new(400, "Unknown action")),
        }
    };
    done("/api/pr/pitches/[id]", r.await)
}

pub async fn podcasts_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = guard!(member(&api, &headers, Access::View).await);
    let r =
        async { Ok(json!({ "podcasts": podcasts::list_podcasts(&api.pr, &m.company_id).await? })) };
    done("/api/pr/podcasts", r.await)
}
pub async fn podcasts_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let r = async {
        let (st, ps) = podcasts::find_podcasts(
            &api.pr,
            &m.company_id,
            &m.user.id,
            &s(&b["topic"], 80),
            b["more"] == true,
        )
        .await?;
        Ok(json!({ "status": st, "podcasts": ps }))
    };
    done("/api/pr/podcasts", r.await)
}
pub async fn podcast_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let m = guard!(member(&api, &headers, Access::Edit).await);
    let b = guard!(body_of(&body));
    let (pr, co, uid) = (&api.pr, m.company_id.as_str(), m.user.id.as_str());
    let r = async {
        match b["action"].as_str() {
            Some("host") => {
                podcasts::set_host(pr, co, &id, &s(&b["name"], 120), &s(&b["domain"], 200)).await
            }
            Some("pitch") => podcasts::pitch_host(pr, co, uid, &id).await,
            Some("state")
                if b["state"]
                    .as_str()
                    .is_some_and(|x| ["booked", "skipped", "idea"].contains(&x)) =>
            {
                podcasts::set_podcast_state(pr, co, &id, &txt(&b["state"])).await?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(PrError::new(400, "Unknown action")),
        }
    };
    done("/api/pr/podcasts/[id]", r.await)
}

/// Every PR route, mounted when `contracts/routes.csv` switches it (or all of them in tests).
pub fn mount(mut r: axum::Router<Api>, on: &[&str], every: bool) -> axum::Router<Api> {
    use axum::routing::{get, post};
    let has = |p: &str| every || on.contains(&p);
    let routes: Vec<(&str, &str, axum::routing::MethodRouter<Api>)> = vec![
        (
            "/api/pr/angles",
            "/api/pr/angles",
            get(angles_get).post(angles_post),
        ),
        (
            "/api/pr/angles/[id]",
            "/api/pr/angles/{id}",
            post(angle_post),
        ),
        (
            "/api/pr/coverage",
            "/api/pr/coverage",
            get(coverage_get).post(coverage_post),
        ),
        (
            "/api/pr/desk",
            "/api/pr/desk",
            get(desk_get).post(desk_post),
        ),
        (
            "/api/pr/dont-pitch",
            "/api/pr/dont-pitch",
            get(dont_pitch_get).post(dont_pitch_post),
        ),
        (
            "/api/pr/guest-posts",
            "/api/pr/guest-posts",
            get(guest_posts_get).post(guest_posts_post),
        ),
        (
            "/api/pr/guest-posts/[id]",
            "/api/pr/guest-posts/{id}",
            post(guest_post_post),
        ),
        (
            "/api/pr/inbox/webhook",
            "/api/pr/inbox/webhook",
            post(webhook),
        ),
        (
            "/api/pr/journalists",
            "/api/pr/journalists",
            get(journalists_get).post(journalists_post),
        ),
        (
            "/api/pr/journalists/[id]",
            "/api/pr/journalists/{id}",
            get(journalist_get)
                .post(journalist_post)
                .delete(journalist_delete),
        ),
        (
            "/api/pr/journalists/[id]/email",
            "/api/pr/journalists/{id}/email",
            post(journalist_email),
        ),
        (
            "/api/pr/listings",
            "/api/pr/listings",
            get(listings_get).post(listings_post),
        ),
        (
            "/api/pr/lists",
            "/api/pr/lists",
            get(lists_get).post(lists_post),
        ),
        ("/api/pr/overview", "/api/pr/overview", get(overview_get)),
        (
            "/api/pr/pitches",
            "/api/pr/pitches",
            get(pitches_get).post(pitches_post),
        ),
        (
            "/api/pr/pitches/[id]",
            "/api/pr/pitches/{id}",
            get(pitch_get).post(pitch_post),
        ),
        (
            "/api/pr/podcasts",
            "/api/pr/podcasts",
            get(podcasts_get).post(podcasts_post),
        ),
        (
            "/api/pr/podcasts/[id]",
            "/api/pr/podcasts/{id}",
            post(podcast_post),
        ),
        ("/api/pr/requests", "/api/pr/requests", get(requests_get)),
        (
            "/api/pr/requests/[id]/draft",
            "/api/pr/requests/{id}/draft",
            post(request_draft),
        ),
        (
            "/api/pr/requests/[id]/send",
            "/api/pr/requests/{id}/send",
            post(request_send),
        ),
        (
            "/api/pr/requests/[id]/skip",
            "/api/pr/requests/{id}/skip",
            post(request_skip),
        ),
        (
            "/api/pr/settings",
            "/api/pr/settings",
            get(settings_get).post(settings_post),
        ),
    ];
    for (node, path, m) in routes {
        if has(node) {
            r = r.route(path, m);
        }
    }
    r
}
