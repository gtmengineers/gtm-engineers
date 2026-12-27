//! Search writing and publishing routes. Contract ownership stays on Node until replay.
use super::Api;
use axum::{
    body::Bytes,
    extract::{FromRequest, Multipart, Query, Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::search::{
    ask, plan_import as import, publish as p, publish_detect as detect, s, str_max,
    white_paper as wp,
};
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
    send(status, json!({"error":msg}))
}
async fn member(api: &Api, headers: &HeaderMap, access: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("search", access).map_err(|e| {
        send(
            e.status,
            serde_json::from_str(&e.body()).unwrap_or_default(),
        )
    })?;
    Ok(m)
}
macro_rules! signed {
    ($api:expr,$h:expr,$need:expr) => {
        match member(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn tool_error(e: gtm_areas::search::gsc::ToolError) -> Response {
    let shown = super::public::public_message(&e.message, super::public::PLAIN_ERROR);
    send(e.status(), json!({"error":shown,"code":e.code}))
}
fn json_empty(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or(json!({}))
}
pub async fn ask_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed!(api, headers, Access::View);
    match ask::get(&api.search, &m.company_id).await {
        Ok(v) => send(200, v),
        Err(e) => {
            eprintln!("ask get: {e}");
            err(503, "Couldn't load Ask AI. Try again.")
        }
    }
}
pub async fn ask_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Edit);
    let b = json_empty(&body);
    if gtm_areas::toolkit::js::truthy(&b["rewrite"]) {
        let search = api.search.clone();
        tokio::spawn(gtm_engine::spend::carry(async move {
            if let Err(e) = ask::write_read(&search, &m.company_id).await {
                eprintln!("ask read: {e:?}");
            }
        }));
        return send(200, json!({"ok":true}));
    }
    let r = if gtm_areas::toolkit::js::truthy(&b["answers"]) {
        let a = &b["answers"];
        ask::answers(
            &api.search,
            &m.company_id,
            &m.user.email,
            &gtm_areas::toolkit::js::string(a.get("msg").unwrap_or(&json!("undefined"))),
            a["items"].as_array().map(Vec::as_slice).unwrap_or(&[]),
        )
        .await
        .map(|messages| json!({"messages":messages}))
    } else if gtm_areas::toolkit::js::truthy(&b["decide"]) {
        let d = &b["decide"];
        let string = |k: &str| {
            d.get(k)
                .map(gtm_areas::toolkit::js::string)
                .unwrap_or("undefined".into())
        };
        ask::decide(
            &api.search,
            &m.company_id,
            &string("msg"),
            &string("action"),
            if d["status"] == "done" {
                "done"
            } else {
                "declined"
            },
        )
        .await
    } else {
        let text = s(&b["message"]).trim().to_owned();
        if text.is_empty() {
            return err(400, "Type a question first");
        }
        ask::ask(&api.search, &m.company_id, &m.user.email, &text)
            .await
            .map(|messages| json!({"messages":messages}))
    };
    match r {
        Ok(v) => send(200, v),
        Err(e) => {
            eprintln!("ask post: {e}");
            err(503, "That didn't work. Try again.")
        }
    }
}
pub async fn publish(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Approve);
    if String::from_utf8_lossy(&body).encode_utf16().count() > 1_000_000 {
        return err(413, "The page is too long to send at once");
    }
    let Ok(mut b) = serde_json::from_slice::<Value>(&body) else {
        return err(400, "Bad request");
    };
    // A preview writes nothing; publishing needs approve rights and an approved draft (the app's review gate).
    let preview = b["preview"] == json!(true);
    if !preview && let Some(no) = super::search_routes::publish_gate(&api, &m, &b).await {
        return no;
    }
    let kind = s(&b["kind"]);
    if ["github", "webflow"].contains(&kind.as_str())
        && !(gtm_areas::toolkit::js::truthy(&b["settings"]["target"]["found"])
            && b["settings"]["target"]["kind"] == kind)
        && let Some(t) = p::saved_target(&api.search, &m.company_id, &kind).await
    {
        if !b["settings"].is_object() {
            b["settings"] = json!({});
        }
        b["settings"]["target"] = t;
    }
    let input = match p::parse_input(&b) {
        Ok(v) => v,
        Err(msg) => {
            if !preview {
                keep(&api, &m.company_id, &b, Err(&msg)).await;
            }
            return err(400, &msg);
        }
    };
    if preview {
        return match p::preview(&api.search, &m.company_id, &input).await {
            Ok(v) => send(200, json!({ "preview": v })),
            Err(e) => tool_error(e),
        };
    }
    match p::publish(&api.search, &api.ig.files, &m.company_id, &input).await {
        Ok(result) => {
            keep(&api, &m.company_id, &b, Ok(&result)).await;
            send(200, json!({"result":result}))
        }
        Err(e) => {
            let shown = super::public::public_message(&e.message, super::public::PLAIN_ERROR);
            keep(&api, &m.company_id, &b, Err(&shown)).await;
            tool_error(e)
        }
    }
}
/// What came of it, on the page itself: the tab that asked may be closed, and its own copy is replaced by the server's.
/// It used to stay "Publishing…" there with the pull request open.
async fn keep(api: &Api, company: &str, asked: &Value, r: Result<&Value, &str>) {
    use gtm_areas::b::search_act::article;
    let id = s(&asked["pageId"]);
    let kept = super::actions::articles::edit(api, company, |e, st| {
        match r {
            Ok(v) => article::sent(e, st, &id, asked, v),
            Err(why) => article::not_sent(e, st, &id, &s(&asked["kind"]), why),
        }
        Ok(())
    })
    .await;
    if kept.is_err() {
        eprintln!("search publish: what came of {id} wasn't kept");
    }
}
pub async fn detect_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed!(api, headers, Access::View);
    let kind = q.get("kind").map(String::as_str).unwrap_or("");
    if !["github", "webflow"].contains(&kind) {
        return err(400, "Pick GitHub or Webflow");
    }
    let target = p::saved_target(&api.search, &m.company_id, kind).await;
    let mut out = json!({"target":target});
    if kind == "github" {
        let v:Option<String>=sqlx::query_scalar("select prefs->>'publish_merger' from connections where company_id::text=$1 and tool_key='github'").bind(&m.company_id).fetch_optional(&api.db).await.ok().flatten().flatten();
        out["merger"] = json!(p::clean_merger(&json!(v.unwrap_or_default())).unwrap_or_default());
    }
    send(200, out)
}
pub async fn detect_patch(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Approve);
    let b = json_empty(&body);
    let Some(merger) = p::clean_merger(&b["merger"]) else {
        return err(400, "Use an email or a GitHub name, up to 120 characters");
    };
    match sqlx::query("update connections set prefs=coalesce(prefs,'{}'::jsonb)||jsonb_build_object('publish_merger',$2::text) where company_id::text=$1 and tool_key='github'").bind(&m.company_id).bind(&merger).execute(&api.db).await{Ok(r) if r.rows_affected()>0=>send(200,json!({"merger":merger})),Ok(_)=>send(409,json!({"error":"Connect GitHub first","code":"not_connected"})),Err(e)=>{eprintln!("search publish merger: {e}");err(502,"Couldn't save that. Try again")}}
}
pub async fn detect_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Approve);
    let Ok(mut b) = serde_json::from_slice::<Value>(&body) else {
        return err(400, "Bad request");
    };
    let kind = s(&b["kind"]);
    if !["github", "webflow"].contains(&kind.as_str()) {
        return err(400, "Pick GitHub or Webflow");
    }
    let domain = gtm_areas::search::clean_domain(&str_max(&b["domain"], 200));
    let repo = str_max(&b["repo"], 200);
    let folder = str_max(&b["folder"], 200).trim_matches('/').to_owned();
    let branch = str_max(&b["branch"], 100);
    if !repo.is_empty() && !p::repo_ok(&repo) {
        return err(400, "Pick a repository like owner/name");
    }
    if !folder.is_empty() && (p::traversal(&folder) || !p::matches(r"^[\w./ -]+$", &folder)) {
        return err(400, "Pick a folder inside the repository");
    }
    if !branch.is_empty() && (!p::matches(r"^[\w./-]+$", &branch) || branch.contains("..")) {
        return err(400, "Pick a branch from the list");
    }
    // A null/primitive has already failed kind validation; only write checked fields into the object.
    b["repo"] = json!(repo);
    b["folder"] = json!(folder);
    b["branch"] = json!(branch);
    for k in ["siteId", "collectionId"] {
        b[k] = json!(str_max(&b[k], 60));
    }
    let target = if kind == "github" {
        detect::github(&api.search, &m.company_id, &domain, &b).await
    } else {
        detect::webflow(&api.search, &m.company_id, &domain, &b).await
    };
    match target {
        Ok(mut target) => {
            if target["found"] == true {
                // A GitHub place says when it was saved.
                let at = (target["kind"] == "github").then(|| {
                    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                });
                if let Some(at) = &at {
                    target["savedAt"] = json!(at);
                }
                match p::save_target(&api.search, &m.company_id, &target).await {
                    Ok(true) => {}
                    Ok(false) => {
                        if let Some(o) = target.as_object_mut().filter(|_| at.is_some()) {
                            o.remove("savedAt");
                        }
                    }
                    Err(e) => {
                        eprintln!("search publish save: {e}");
                        if let Some(o) = target.as_object_mut().filter(|_| at.is_some()) {
                            o.remove("savedAt");
                        }
                    }
                }
            }
            send(200, json!({"target":target}))
        }
        Err(e) => tool_error(e),
    }
}
pub async fn github(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = signed!(api, headers, Access::View);
    let repo = q.get("repo").map(|s| s.trim()).unwrap_or("");
    if !repo.is_empty() {
        if !p::repo_ok(repo) {
            return err(400, "Pick a repository like owner/name");
        }
        return match detect::branches(&api.search, &m.company_id, repo).await {
            Ok(v) => send(200, v),
            Err(e) => tool_error(e),
        };
    }
    match detect::repos(
        &api.search,
        &m.company_id,
        q.get("fresh").is_some_and(|x| x == "1"),
    )
    .await
    {
        Ok(repos) => send(
            200,
            json!({"repos":repos.iter().map(|r|json!({"full":r["full"],"private":r["private"],"pushed":r["pushed"],"branch":r["branch"]})).collect::<Vec<_>>()}),
        ),
        Err(e) => tool_error(e),
    }
}
pub async fn white_paper(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed!(api, headers, Access::Edit);
    let b = json_empty(&body);
    let text = s(&b["text"]);
    if text.trim().encode_utf16().count() < 200 {
        return err(
            400,
            "Write the white paper first: there's nothing to put in the PDF yet.",
        );
    }
    match wp::create(&api.lp, &m.company_id, &text, &s(&b["title"])).await {
        Ok(v) => send(200, v),
        Err(e) => err(
            400,
            &super::public::public_message(&e.message, "Couldn't make the download. Try again."),
        ),
    }
}
pub async fn plan_import(State(api): State<Api>, headers: HeaderMap, req: Request) -> Response {
    let m = signed!(api, headers, Access::Edit);
    let _ = m;
    let r: Result<(Vec<import::ReadPlan>, Vec<Value>), (u16, Value)> = async {
        let error = |msg: &str| {
            let shown = super::public::public_message(msg, "That didn't work. Try again.");
            (400, json!({"error":shown}))
        };
        let mut reads = vec![];
        let mut not_read: Vec<Value> = vec![];
        if headers
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .contains("multipart/form-data")
        {
            let mut form = Multipart::from_request(req, &api)
                .await
                .map_err(|e| error(&e.to_string()))?;
            while let Some(f) = form.next_field().await.map_err(|e| error(&e.to_string()))? {
                if f.name() != Some("file") || f.file_name().is_none() {
                    continue;
                }
                let name = f.file_name().unwrap_or("").to_owned();
                let bytes = f.bytes().await.map_err(|e| error(&e.to_string()))?;
                // One file that can't be read never stops the others: it's named with its reason.
                let read = if bytes.len() > 15 * 1024 * 1024 {
                    Err("it's over 15 MB".to_owned())
                } else {
                    import::read_file(&name, &bytes)
                };
                match read {
                    Ok(r) => reads.push(r),
                    Err(e) => not_read.push(json!({ "name": name, "why": super::public::public_message(&e, "it couldn't be opened") })),
                }
            }
            if reads.is_empty() {
                return Err(match not_read.as_slice() {
                    [] => error("Pick a file"),
                    [one] => error(&format!("{}: {}", s(&one["name"]), s(&one["why"]))),
                    all => (400, json!({ "error": "None of those files could be read", "notRead": all })),
                });
            }
        } else {
            let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024)
                .await
                .map_err(|e| error(&e.to_string()))?;
            let b = json_empty(&bytes);
            if let Some(link) = b["link"].as_str().filter(|s| !s.trim().is_empty()) {
                reads.push(import::read_link(link).await.map_err(|e| error(&e))?);
            } else if let Some(text) = b["text"].as_str().filter(|s| !s.trim().is_empty()) {
                reads.push(import::ReadPlan {
                    text: gtm_areas::toolkit::js::slice(text, 200000),
                    images: vec![],
                    label: "pasted text".into(),
                });
            } else {
                return Err(error("Upload a file, paste a link, or paste the plan"));
            }
        }
        Ok((reads, not_read))
    }
    .await;
    match r {
        Ok((reads, mut not_read)) => match import::extract_all(&api.search, reads).await {
            Ok(mut v) => {
                if let Some(more) = v["notRead"].as_array() {
                    not_read.extend(more.iter().cloned());
                }
                v["notRead"] = json!(not_read);
                send(200, v)
            }
            Err((status, v)) => send(status, v),
        },
        Err((status, v)) => send(status, v),
    }
}

/// The most one request may carry: 10 files of 15 MB each, plus the form around them. The screen sends more files than
/// that ten at a time.
pub const PLAN_IMPORT_MAX: usize = 10 * 15 * 1024 * 1024 + 1024 * 1024;
