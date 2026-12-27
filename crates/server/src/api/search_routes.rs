//! The chat-first app's newer Search routes: ask the AIs now (`/api/search/ai-probe`), a published page's pull request
//! (`/api/search/publish/pr`), the test page (`/api/search/publish/test`), asking a teammate to approve
//! (`/api/search/review-ask`) and the WordPress sign-in (`/api/search/wordpress`). Also the review gates the older
//! routes and `/api/state` call (the app's lib/server/review-gate.ts) and the LinkedIn post cards a `gtm` save keeps
//! in step (the app's `syncPostNeeds`).

use super::Api;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::search::{
    Ctx, gsc::ToolError, probe, publish as p, review_gate as gate, wordpress as wp,
};
use gtm_areas::toolkit::js;
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

fn send(status: u16, v: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        axum::Json(v),
    )
        .into_response()
}
fn err(status: u16, msg: &str) -> Response {
    send(status, json!({ "error": msg }))
}
async fn member(api: &Api, headers: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("search", need).map_err(|e| {
        send(
            e.status,
            serde_json::from_str(&e.body()).unwrap_or_default(),
        )
    })?;
    Ok(m)
}
macro_rules! signed {
    ($api:expr, $h:expr, $need:expr) => {
        match member(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
/// The app's `levelOn(m, "search")` in words.
pub fn search_level(m: &Member) -> &'static str {
    match m.level_on("search") {
        Access::None => "none",
        Access::View => "view",
        Access::Edit => "edit",
        Access::Approve => "approve",
    }
}
/// A tool error as the publish routes answer it. The message is ours (never a supplier's words), so it is shown.
fn tool_error(e: &ToolError) -> Response {
    if let Some(d) = &e.detail {
        eprintln!("search publish {} {d}", e.code);
    }
    send(
        e.status(),
        json!({ "error": super::public::public_message(&e.message, super::public::PLAIN_ERROR), "code": e.code }),
    )
}
fn refused(r: &gate::Refused) -> Response {
    send(403, r.body())
}
async fn search_doc(api: &Api, company: &str) -> Option<Value> {
    api.search.doc(company).await.ok().filter(Value::is_object)
}

/// The draft gate for `/api/search/jobs`: Some(403) when the outline still waits for approval.
pub async fn job_gate(api: &Api, company: &str, raw: &[u8]) -> Option<Response> {
    let b: Value = serde_json::from_slice(raw).ok()?;
    if b["kind"] != "draft" {
        return None;
    }
    let r = match &b["ref"] {
        Value::Null => String::new(),
        v => js::slice(&js::string(v), 200),
    };
    let doc = search_doc(api, company).await;
    gate::check_job_gate(doc.as_ref(), "draft", &r)
        .err()
        .map(|e| refused(&e))
}
/// The publish gate for `/api/search/publish` (not for a preview).
pub async fn publish_gate(api: &Api, m: &Member, b: &Value) -> Option<Response> {
    let page = match &b["pageId"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    let doc = search_doc(api, &m.company_id).await;
    gate::check_publish_gate(doc.as_ref(), &page, search_level(m))
        .err()
        .map(|e| refused(&e))
}
/// The write gate on `/api/state` key "search": what the save changes, checked against the stored copy.
pub async fn state_gate(api: &Api, m: &Member, after: &Value) -> Option<Response> {
    let stored: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten()
    .filter(Value::is_object);
    gate::check_state_write(stored.as_ref(), Some(after), search_level(m))
        .err()
        .map(|e| refused(&e))
}

/// LinkedIn posts waiting for approval, one Work card each, kept in step with the saved `gtm` doc: a post that's
/// approved, posted or deleted moves its card to Done.
pub async fn sync_post_needs(
    db: &gtm_db::PgPool,
    company: &str,
    doc: &Value,
) -> Result<(), sqlx::Error> {
    let posts: Vec<&Value> = doc["social"]["posts"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let text = |v: &Value| {
        if js::truthy(v) {
            Some(js::string(v))
        } else {
            None
        }
    };
    for p in posts.iter().filter(|p| p["state"] == "review") {
        let id = js::tpl(&p["id"]);
        let sub: Vec<String> = ["day", "date", "time"]
            .iter()
            .filter_map(|k| text(&p[*k]))
            .collect();
        let sub = (!sub.is_empty()).then(|| sub.join(" "));
        let title = format!(
            "Approve post: {}",
            text(&p["title"]).unwrap_or_else(|| "Untitled".into())
        );
        let primary = json!({ "label": "Open post", "open": format!("post:{id}") }).to_string();
        let fresh: bool = sqlx::query_scalar(
            "insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, done_at, action, alt_action)
               values ($1::uuid, $2, 'linkedin', 'needs', null, $3, $4, $5::jsonb, null, null, 'gtm', null, null, null)
               on conflict (company_id, id) do update set agent = excluded.agent, grp = excluded.grp, urgent = excluded.urgent, title = excluded.title, sub = excluded.sub,
                 primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, who = excluded.who, source = excluded.source, done_at = excluded.done_at,
                 action = coalesce(excluded.action, needs_attention.action), alt_action = coalesce(excluded.alt_action, needs_attention.alt_action)
               returning (xmax = 0 or needs_attention.grp = 'done') as fresh",
        )
        .bind(company)
        .bind(format!("linkedin:approve:{id}"))
        .bind(&title)
        .bind(sub)
        .bind(primary)
        .fetch_one(db)
        .await?;
        if fresh {
            crate::slack::to_slack(db, company, "slack.need", &format!("linkedin:approve:{id}"))
                .await;
        }
    }
    let open: Vec<String> = sqlx::query_scalar(
        "select id from needs_attention where company_id = $1::uuid and id like 'linkedin:approve:%' and grp <> 'done'",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    for id in open {
        let p = posts
            .iter()
            .find(|x| format!("linkedin:approve:{}", js::tpl(&x["id"])) == id);
        let sub = match p.map(|p| p["state"].as_str().unwrap_or("")) {
            Some("review") => continue,
            None => "Deleted",
            Some("posted") => "Posted",
            Some("scheduled" | "ready") => "Approved",
            Some(_) => "Moved back to draft",
        };
        let moved = sqlx::query("update needs_attention set grp = 'done', done_at = now(), urgent = null, primary_action = null, secondary_action = null, sub = coalesce($3, sub) where company_id = $1::uuid and id = $2 and grp <> 'done'")
            .bind(company)
            .bind(&id)
            .bind(sub)
            .execute(db)
            .await?
            .rows_affected();
        if moved > 0 {
            crate::slack::to_slack(db, company, "slack.needDone", &id).await;
        }
    }
    Ok(())
}

// ---- /api/search/ai-probe ---------------------------------------------------------------------------------------------

pub async fn ai_probe_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed!(api, headers, Access::View);
    match probe::list(&api.search, &m.company_id).await {
        Ok(v) => send(200, v),
        Err(e) => {
            eprintln!("ai-probe list {e}");
            err(503, "Couldn't load. Try again.")
        }
    }
}
pub async fn ai_probe_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Edit);
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let question = b["question"].as_str().unwrap_or("");
    let engines: Vec<String> = b["engines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    match probe::probe(
        &api.search,
        &Ctx::new(&m.company_id, &m.user.id),
        question,
        &engines,
    )
    .await
    {
        Ok(v) => send(200, v),
        Err(probe::ProbeError::Check(msg)) => err(400, &msg),
        Err(probe::ProbeError::Other(e)) => {
            eprintln!("ai-probe {e}");
            err(500, "That didn't work this time. Try again.")
        }
    }
}

// ---- /api/search/publish/pr and /test ---------------------------------------------------------------------------------

pub async fn publish_pr(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed!(api, headers, Access::View);
    let Some(r) = p::pr_ref(q.get("url").map_or("", String::as_str)) else {
        return err(400, "That isn't a GitHub pull request link");
    };
    match p::pr_status(&api.search, &m.company_id, &r).await {
        Ok(status) => send(200, json!({ "status": status, "number": r.2 })),
        Err(e) => tool_error(&e),
    }
}
pub async fn publish_test(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed!(api, headers, Access::Approve);
    let Some(t) = p::saved_target(&api.search, &m.company_id, "github")
        .await
        .filter(|t| t["kind"] == "github")
    else {
        return send(
            409,
            json!({ "error": "Choose where pages go first", "code": "no_target" }),
        );
    };
    match p::send_test_page(&api.search, &m.company_id, &t).await {
        Ok(v) => send(200, v),
        Err(e) => tool_error(&e),
    }
}

// ---- /api/search/wordpress --------------------------------------------------------------------------------------------

pub async fn wordpress_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed!(api, headers, Access::View);
    send(
        200,
        json!({ "wordpress": wp::status(&api.search, &m.company_id).await }),
    )
}
pub async fn wordpress_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Approve);
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let f = |k: &str| match &b[k] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    match wp::connect(
        &api.search,
        &m.company_id,
        &f("site"),
        &f("user"),
        &f("password"),
    )
    .await
    {
        Ok(v) => send(200, json!({ "wordpress": v })),
        Err(e) => err(
            if e.code == "not_configured" { 503 } else { 400 },
            &e.message,
        ),
    }
}
pub async fn wordpress_delete(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed!(api, headers, Access::Approve);
    if let Err(e) = wp::disconnect(&api.search, &m.company_id).await {
        eprintln!("wordpress disconnect {e}");
        return err(500, "Internal Server Error");
    }
    send(200, json!({ "wordpress": null }))
}

// ---- /api/search/review-ask -------------------------------------------------------------------------------------------

const REMIND_MS: i64 = 60 * 60_000;

/// The email, in plain words.
fn review_email(
    what: &str,
    title: &str,
    page_url: &str,
    who: &str,
    company: &str,
    join: Option<&str>,
    remind: bool,
) -> (String, String) {
    let subject = format!(
        "{}Approve the {what} for “{title}”",
        if remind { "Reminder: " } else { "" }
    );
    let mut lines = vec![
        format!(
            "{who} asked you to approve the {what} for “{title}”{}.",
            if company.is_empty() {
                String::new()
            } else {
                format!(" ({company})")
            }
        ),
        String::new(),
        if what == "outline" {
            "Nothing is written until the outline is approved. Approve it, or say what to change."
                .into()
        } else {
            "It isn't published until the draft is approved. Approve it, or comment on what to change.".into()
        },
        String::new(),
    ];
    match join {
        Some(j) => lines.extend([
            "You're not on the team yet, so this invites you, with the right to approve Search pages:".into(),
            format!("1. Join: {j}"),
            format!("2. Then open the page: {page_url}"),
        ]),
        None => lines.push(format!("Open the page: {page_url}")),
    }
    lines.extend([String::new(), "GTM Engineers".into()]);
    (subject, lines.join("\n"))
}
fn uri_component(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub async fn review_ask(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Edit);
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let text = |k: &str| match &b[k] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    let page_id = js::slice(&text("pageId"), 80);
    let what = if b["what"] == "draft" {
        "draft"
    } else {
        "outline"
    };
    let origin = match super::own_signin::link_origin(&headers) {
        Ok(o) => o.trim_end_matches('/').to_owned(),
        Err(e) => return send(400, json!({ "ok": false, "error": e.message })),
    };
    let (ws, db) = (m.company_id.as_str(), &api.db);
    let no = |msg: &str| send(400, json!({ "ok": false, "error": msg }));
    let email = gtm_areas::access::norm_email(&text("email"));
    if !gtm_areas::access::valid_email(&email) {
        return no("That email doesn't look right");
    }
    if page_id.is_empty() {
        return no("Which page?");
    }
    let me = gtm_areas::access::norm_email(&m.user.email);
    if email == me {
        return no("That's you. Approve it yourself, or pick a teammate.");
    }
    let r: Result<Response, String> = async {
        let last: Option<(chrono::DateTime<chrono::Utc>, Option<String>)> = sqlx::query_as(
            "select sent_at, email_error from review_asks where workspace_id = $1::uuid and page_id = $2 and what = $3 and email = $4 order by sent_at desc limit 1",
        )
        .bind(ws).bind(&page_id).bind(what).bind(&email)
        .fetch_optional(db).await.map_err(|e| e.to_string())?;
        let now = chrono::Utc::now();
        if let Some((at, None)) = &last
            && (now - *at).num_milliseconds() < REMIND_MS
        {
            let next = (*at + chrono::Duration::milliseconds(REMIND_MS)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            return Ok(send(400, json!({ "ok": false, "error": "You can remind them once an hour", "nextAt": next })));
        }
        let members = gtm_areas::access::list_members(db, ws).await.map_err(team_error)?;
        let member = members.iter().find(|x| gtm_areas::access::norm_email(x["email"].as_str().unwrap_or("")) == email);
        let mut token = None;
        match member {
            None => {
                token = Some(
                    gtm_areas::access::invite_email(db, ws, &email, "member", None, &json!({ "search": "approve" }), &m.user.email)
                        .await
                        .map_err(team_error)?,
                );
            }
            Some(x) if x["role"] == "member" && x["access"]["search"] != "approve" => {
                let mut access = if x["access"].is_object() { x["access"].clone() } else { json!({}) };
                access["search"] = json!("approve");
                let patch = gtm_areas::access::Patch { access: Some(access), ..Default::default() };
                gtm_areas::access::update_member(db, ws, &email, &patch).await.map_err(team_error)?;
            }
            Some(_) => {}
        }
        let join = token.as_ref().map(|t| format!("{origin}/join?t={}", uri_component(t)));
        let page_url = format!("{origin}/content/{}", uri_component(&page_id));
        let name = &m.user.name;
        let local = m.user.email.split('@').next().unwrap_or("");
        let who = if !name.is_empty() && name.to_lowercase() != local { name.clone() } else { m.user.email.clone() };
        let title = js::slice(&text("title"), 140);
        let remind = matches!(&last, Some((_, None)));
        let (subject, body) = review_email(what, if title.is_empty() { "a page" } else { &title }, &page_url, &who, &m.company_name, join.as_deref(), remind);
        // One email per ask: a second click before this one is recorded is the same ask.
        let before = last.as_ref().map_or_else(|| "first".to_owned(), |(at, _)| at.to_rfc3339());
        let once = gtm_areas::b::mail::Once {
            company: ws,
            kind: "email.review",
            target: &format!("{page_id}:{what}:{email}"),
            rev: &before,
            who: gtm_db::effects::Who::approval(None, format!("review:{me}")),
        };
        let error = gtm_areas::b::mail::send_once_said(db, &once, std::slice::from_ref(&email), &subject, &body).await.err();
        if let Some(t) = &token {
            sqlx::query("update invites set email_error = $3 where workspace_id = $1::uuid and token_hash = $2")
                .bind(ws).bind(gtm_areas::access::hash_token(t)).bind(error.as_ref().map(|e| js::slice(e, 300)))
                .execute(db).await.map_err(|e| e.to_string())?;
        }
        let sent: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
            "insert into review_asks (workspace_id, page_id, what, email, asked_by, invited, email_error, sent_at) values ($1::uuid, $2, $3, $4, $5, $6, $7, to_timestamp($8 / 1000.0)) returning sent_at",
        )
        .bind(ws).bind(&page_id).bind(what).bind(&email).bind(&me).bind(token.is_some()).bind(&error)
        .bind(now.timestamp_millis() as f64)
        .fetch_one(db).await.map_err(|e| e.to_string())?;
        let mut out = json!({ "ok": true, "email": email, "sentAt": sent.to_rfc3339_opts(chrono::SecondsFormat::Millis, true), "invited": token.is_some() });
        if let Some(e) = error {
            out["error"] = json!(e);
        }
        Ok(send(200, out))
    }
    .await;
    r.unwrap_or_else(|e| send(400, json!({ "ok": false, "error": e })))
}
fn team_error(e: gtm_areas::access::TeamError) -> String {
    match e {
        gtm_areas::access::TeamError::Say(m) => m,
        gtm_areas::access::TeamError::Db(e) => e.to_string(),
    }
}
