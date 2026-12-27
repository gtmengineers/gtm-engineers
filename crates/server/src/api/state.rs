//! `/api/state`: the company's shared documents (Node: `app/api/state/route.ts`). GET `?key=search|gtm|swipe` returns
//! the document and its version; PUT saves only if the version still matches, else 409 with the newer copy (the
//! screen then merges both sides). A brand change on `gtm` queues one rebuild of live pages, 3 s
//! after the last save (Node used an in-process timer that a restart lost; here it's a keyed job).

use super::{Api, error};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::HashMap;

const KEYS: [&str; 3] = ["search", "gtm", "swipe"];
const MAX_LEN: usize = 4_000_000;

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let key = q.get("key").map_or("", String::as_str);
    if !KEYS.contains(&key) {
        return error(StatusCode::BAD_REQUEST, "Unknown state");
    }
    let row =
        sqlx::query("select doc, version from company_state where company_id = $1 and key = $2")
            .bind(&m.company_id)
            .bind(key)
            .fetch_optional(&api.db)
            .await;
    match row {
        Ok(Some(r)) => Json(json!({ "doc": r.get::<Value, _>("doc"), "version": r.get::<i32, _>("version"), "company": m.company_id })).into_response(),
        Ok(None) => Json(json!({ "doc": null, "version": 0, "company": m.company_id })).into_response(),
        Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "Your workspace couldn't be loaded. Try again."),
    }
}

/// The brand fields hosted pages read, as one comparable value (Node: `brandKey`).
fn brand_key(b: Option<&Value>) -> Value {
    let f = |k: &str, d: Value| {
        b.and_then(|b| b.get(k))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(d)
    };
    json!([
        f("logoText", json!("")),
        f("logoUrl", json!("")),
        f("logoFile", json!("")),
        f("colors", json!([])),
        f("fonts", Value::Null),
        f("logoDarkUrl", json!("")),
        f("logoDarkFile", json!(""))
    ])
}

/// JavaScript `Number(x)` for the version field, as far as it matters here.
fn js_number(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => Some(0.0),
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) if s.trim().is_empty() => Some(0.0),
        Some(Value::String(s)) => s.trim().parse().ok(),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// Edit access on at least one agent (owners and admins always).
fn can_edit_any(m: &gtm_auth::member::Member) -> bool {
    use gtm_auth::member::{Access, Role};
    m.role != Role::Member || m.access.values().any(|a| *a >= Access::Edit)
}

/// States a post is in once someone approved it.
const APPROVED: [&str; 3] = ["scheduled", "ready", "posted"];
/// What a post goes out with: changing any of these on a scheduled post is approving the new version.
const CONTENT: [&str; 10] = [
    "text",
    "postAs",
    "slot",
    "account",
    "kind",
    "firstComment",
    "infographicId",
    "creativeId",
    "igOff",
    "state",
];

/// A post scheduled before pictures were kept with it: writing down the picture it goes out with changes nothing.
fn keeps_picture(stored: Option<&Value>, was: &Value, now: &Value) -> bool {
    was["picture"].is_null()
        && now["picture"]["ig"] == was["infographicId"]
        && stored.is_some_and(|d| {
            now["picture"]["keys"] == json!(gtm_areas::social::publish::current_keys(d, was))
        })
}

/// Who a scheduled post goes out as stays with it: a copy loaded before it was saved keeps the stored one, and moving
/// the post to someone else drops it (the new one is saved with this approval).
fn keep_post_authors(stored: Option<&Value>, doc: &mut Value) {
    let before = stored
        .and_then(|d| d.pointer("/social/posts"))
        .and_then(Value::as_array);
    for p in doc
        .pointer_mut("/social/posts")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let Some(was) = before
            .and_then(|b| b.iter().find(|x| x["id"] == p["id"]))
            .filter(|w| w["postAs"].is_object())
        else {
            continue;
        };
        let same = was["account"] == p["account"];
        if same && p["postAs"].is_null() {
            p["postAs"] = was["postAs"].clone();
        } else if !same
            && p["postAs"] == was["postAs"]
            && let Some(o) = p.as_object_mut()
        {
            o.shift_remove("postAs");
        }
    }
}

/// The id of the first post this save approves: one that becomes scheduled (or ready / posted) without having been,
/// or a scheduled one whose content changed. None when the save approves nothing.
pub fn approval_in(stored: Option<&Value>, after: &Value) -> Option<String> {
    let posts = |d: Option<&Value>| -> Vec<Value> {
        d.and_then(|d| d.pointer("/social/posts"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let before = posts(stored);
    let st = |p: &Value| p["state"].as_str().unwrap_or("").to_owned();
    for p in posts(Some(after)) {
        let now = st(&p);
        if !APPROVED.contains(&now.as_str()) {
            continue;
        }
        let was = before.iter().find(|x| x["id"] == p["id"]);
        let approved_before = was.is_some_and(|w| APPROVED.contains(&st(w).as_str()));
        if !approved_before {
            return Some(gtm_areas::toolkit::js::string(&p["id"]));
        }
        // ready → posted (the person posted a page post themselves) and the worker's own results are not approvals.
        if now == "scheduled"
            && let Some(w) = was
            && (CONTENT.iter().any(|k| w.get(*k) != p.get(*k))
                || (w.get("picture") != p.get("picture") && !keeps_picture(stored, w, &p)))
        {
            return Some(gtm_areas::toolkit::js::string(&p["id"]));
        }
    }
    None
}

pub async fn put(State(api): State<Api>, headers: HeaderMap, body: axum::body::Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let Ok(body) = serde_json::from_slice::<Value>(&body) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let key = match body.get("key") {
        Some(Value::String(s)) => s.clone(),
        None | Some(Value::Null) => String::new(),
        Some(other) => other.to_string(),
    };
    let doc = body.get("doc").filter(|d| d.is_object() || d.is_array());
    let (Some(doc), true) = (doc, KEYS.contains(&key.as_str())) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let mut doc = doc.clone();
    let mut raw = doc.to_string();
    if raw.encode_utf16().count() > MAX_LEN {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Workspace too large to save");
    }
    let saving = || {
        error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Couldn't save. Your changes are kept here and retried.",
        )
    };
    // A copy loaded for another company (switched since, e.g. in another tab) never overwrites this one.
    if let Some(Value::String(c)) = body.get("company")
        && !c.is_empty()
        && *c != m.company_id
    {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "conflict": true, "otherCompany": true })),
        )
            .into_response();
    }
    let Some(base) =
        js_number(body.get("version")).filter(|b| b.fract() == 0.0 && b.abs() < 2_147_483_648.0)
    else {
        return saving();
    };
    // Someone who can only look (a viewer) never changes the company's documents, whatever the screen sends.
    if !can_edit_any(&m) {
        return error(
            StatusCode::FORBIDDEN,
            "You can look but not change things here · ask an owner for edit access",
        );
    }
    // The two human reviews, checked against what is stored, so a request that skips the browser is refused too.
    if key == "search"
        && let Some(no) = super::search_routes::state_gate(&api, &m, &doc).await
    {
        return no;
    }
    // Scheduling a LinkedIn post (or changing one that's scheduled) is an approval: Social approve access, checked
    // here too, so a save that skips the screen can't schedule publishing.
    let mut filled = false;
    if key == "gtm" {
        let sent = doc.clone();
        let stored: Option<Value> = sqlx::query_scalar(
            "select doc from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(&m.company_id)
        .fetch_optional(&api.db)
        .await
        .ok()
        .flatten();
        keep_post_authors(stored.as_ref(), &mut doc);
        if let Some(post) = approval_in(stored.as_ref(), &doc)
            && m.require("social", gtm_auth::member::Access::Approve)
                .is_err()
        {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "You need approve access on Social to schedule or change a scheduled post", "post": post })),
            )
                .into_response();
        }
        // The approval keeps who the post goes out as: changing Post as later never moves it.
        use gtm_areas::social::publish as P;
        let missing = doc
            .pointer("/social/posts")
            .and_then(Value::as_array)
            .is_some_and(|a| {
                a.iter()
                    .any(|p| p["state"] == "scheduled" && P::saved_author(p).is_none())
            });
        if missing {
            let Ok(conns) = P::li_connections(&api.db, &m.company_id).await else {
                return saving();
            };
            let post_as = P::post_as_pref(&api.db, &m.company_id, &conns).await;
            P::save_authors(&mut doc, &conns, post_as.as_deref());
        }
        filled = doc != sent;
        if filled {
            raw = doc.to_string();
        }
    }
    let doc = &doc;
    let user = m.user.email.clone();
    #[allow(clippy::cast_possible_truncation)]
    let base = base as i32;
    let saved = if base == 0 {
        sqlx::query(
            "insert into company_state (company_id, key, doc, version, updated_by) values ($1, $2, $3::jsonb, 1, $4)
             on conflict (company_id, key) do nothing returning version, null::jsonb as old_brand",
        )
        .bind(&m.company_id)
        .bind(&key)
        .bind(&raw)
        .bind(&user)
        .fetch_optional(&api.db)
        .await
    } else {
        sqlx::query(
            "with old as (select doc->'creatives'->'brand' b from company_state where company_id = $1 and key = $2)
             update company_state set doc = $3::jsonb, version = version + 1, updated_at = now(), updated_by = $5
             where company_id = $1 and key = $2 and version = $4 returning version, (select b from old) old_brand",
        )
        .bind(&m.company_id)
        .bind(&key)
        .bind(&raw)
        .bind(base)
        .bind(&user)
        .fetch_optional(&api.db)
        .await
    };
    let saved = match saved {
        Ok(s) => s,
        Err(_) => return saving(),
    };
    if let Some(r) = saved {
        if key == "gtm" {
            let old: Option<Value> = r.get("old_brand");
            let new = doc.pointer("/creatives/brand");
            if brand_key(old.as_ref()) != brand_key(new) {
                let job =
                    gtm_jobs::NewJob::new("lp_brand_rebuild", json!({ "companyId": m.company_id }))
                        .key(format!("lp-brand:{}", m.company_id))
                        .run_at(chrono::Utc::now() + chrono::Duration::seconds(3));
                if let Err(e) = gtm_jobs::route::enqueue(&api.db, job, false).await {
                    eprintln!("lp brand rebuild: {e}");
                }
            }
            // LinkedIn posts waiting for approval keep one Work card each.
            if let Err(e) = super::search_routes::sync_post_needs(&api.db, &m.company_id, doc).await
            {
                eprintln!("post needs: {e}");
            }
        }
        let mut out = json!({ "version": r.get::<i32, _>("version") });
        // What was saved, when more was written down than the screen sent (who a post goes out as).
        if filled {
            out["doc"] = doc.clone();
        }
        return Json(out).into_response();
    }
    let cur =
        sqlx::query("select doc, version from company_state where company_id = $1 and key = $2")
            .bind(&m.company_id)
            .bind(&key)
            .fetch_optional(&api.db)
            .await;
    match cur {
        Ok(cur) => {
            let (doc, version) = cur.map_or((Value::Null, 0), |r| {
                (r.get("doc"), r.get::<i32, _>("version"))
            });
            (
                StatusCode::CONFLICT,
                Json(json!({ "conflict": true, "doc": doc, "version": version })),
            )
                .into_response()
        }
        Err(_) => saving(),
    }
}
