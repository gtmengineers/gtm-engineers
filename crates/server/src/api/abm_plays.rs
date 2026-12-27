//! ABM plays, programs, assets, visitor-ID products, the ABM tables and signal plays (Node `app/api/abm/{plays,
//! actions,programs,assets,providers,table,signals}` on `pipeline/abm/http.ts`). Same handling as `abm.rs`: signed in
//! with the access the route needs; body over 100,000 (the table: 5,000,000) → 413 "Too large", bad JSON → 400 "Bad
//! request"; ABM's own errors → their status and words; anything else → 503.
use super::Api;
use super::abm::{body, done, err, guard, id40};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use gtm_areas::abm::{
    self, Error, assets, plays, programs, providers, signal_plays, signals, table,
};
use gtm_areas::toolkit::js;
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;

macro_rules! member {
    ($api:expr, $headers:expr, $level:expr) => {
        match guard(&$api, &$headers, $level).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
macro_rules! body {
    ($b:expr) => {
        match body(&$b) {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
}
fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}

/// GET /api/abm/plays
pub async fn plays_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    done(
        "/api/abm/plays",
        plays::plays_view(&api.db, &m.company_id).await,
    )
}

/// POST /api/abm/actions/{id} { do: send | skip | replied | done | retry }
pub async fn action_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let aid = id40(&id);
    let co = &m.company_id;
    let r = match b["do"].as_str() {
        Some("send") => {
            if m.level_on("abm") != Access::Approve {
                abm::say(
                    403,
                    "You can edit here but not send. Ask an owner or admin.",
                )
            } else {
                let edit = json!({ "subject": b["subject"], "body": b["body"], "to": b["to"] });
                plays::approve_and_send(&api.db, co, &aid, &edit).await
            }
        }
        Some("skip") => plays::skip_action(&api.db, co, &aid).await,
        Some("replied") => plays::mark_replied(&api.db, co, &aid, "manual").await,
        Some("done") => plays::done_task(&api.db, co, &aid).await,
        Some("retry") => plays::redraft(&api.db, co, &aid)
            .await
            .map(|_| json!({ "ok": true })),
        _ => abm::say(400, "Bad request"),
    };
    done("/api/abm/actions/[id]", r)
}

/// GET /api/abm/programs?account=
pub async fn programs_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let acc = q.get("account").filter(|a| !a.is_empty()).map(|a| id40(a));
    let r = programs::list(&api.db, &m.company_id, acc.as_deref())
        .await
        .map(|p| json!({ "programs": p }));
    done("/api/abm/programs", r)
}
/// POST /api/abm/programs { accountId | accountIds | entityIds, template }
pub async fn programs_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let b = if b.is_null() { json!({}) } else { b };
    done(
        "/api/abm/programs",
        programs::create(&api.db, &m.company_id, &m.user.email, &b).await,
    )
}
/// GET /api/abm/programs/{id}
pub async fn program_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    done(
        "/api/abm/programs/[id]",
        programs::get(&api.db, &m.company_id, &id40(&id)).await,
    )
}
/// POST /api/abm/programs/{id} { do: approve | pause | resume | check-done | end, outcome }
pub async fn program_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let pid = id40(&id);
    let co = &m.company_id;
    let r = match b["do"].as_str() {
        Some("approve") => {
            if m.require("abm", Access::Approve).is_err() {
                abm::say(
                    403,
                    "You can edit here but not approve. Ask an owner or admin.",
                )
            } else {
                programs::approve(&api.abm, co, &m.user.email, &pid).await
            }
        }
        Some("end") => programs::end(&api.db, co, &pid, &b["outcome"]).await,
        Some(w @ ("pause" | "resume" | "check-done")) => {
            programs::set_state(&api.abm, co, &pid, w).await
        }
        _ => abm::say(400, "Bad request"),
    };
    done("/api/abm/programs/[id]", r)
}
/// POST /api/abm/programs/{id}/touches { channel, personId, due, title, owner }
pub async fn touches_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let b = if b.is_null() { json!({}) } else { b };
    done(
        "/api/abm/programs/[id]/touches",
        programs::add_touch(&api.abm, &m.company_id, &id40(&id), &b).await,
    )
}
/// PATCH /api/abm/programs/{id}/touches/{touchId}
pub async fn touch_patch(
    State(api): State<Api>,
    headers: HeaderMap,
    Path((id, touch)): Path<(String, String)>,
    b: Bytes,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let b = if b.is_null() { json!({}) } else { b };
    done(
        "/api/abm/programs/[id]/touches/[touchId]",
        programs::edit_touch(&api.abm, &m.company_id, &id40(&id), &id40(&touch), &b).await,
    )
}

/// The draft runs after the answer (Node `void runAssetDraft(...)`).
fn draft_later(api: &Api, company: &str, user: &str, id: &str) {
    let (c, co, u, id) = (
        api.abm.clone(),
        company.to_owned(),
        user.to_owned(),
        id.to_owned(),
    );
    tokio::spawn(gtm_engine::spend::carry(async move {
        if let Err(e) = assets::run_asset_draft(&c, &co, &u, &id).await {
            eprintln!("abm asset draft {id}: {e}");
        }
    }));
}
/// GET /api/abm/assets?account=
pub async fn assets_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let r = match q.get("account").filter(|a| !a.is_empty()) {
        None => abm::say(400, "Pick an account"),
        Some(a) => assets::list_assets(&api.db, &m.company_id, &id40(a))
            .await
            .map(|a| json!({ "assets": a })),
    };
    done("/api/abm/assets", r)
}
/// POST /api/abm/assets { accountId, kind }
pub async fn assets_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let r = assets::create_asset(
        &api.db,
        &m.company_id,
        &id40(&s(&b["accountId"])),
        &s(&b["kind"]),
    )
    .await
    .map(|(a, created)| {
        if created {
            draft_later(&api, &m.company_id, &m.user.id, &s(&a["id"]));
        }
        a
    });
    done("/api/abm/assets", r)
}
/// POST /api/abm/assets/{id} { action: edit | approve | redraft }
pub async fn asset_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    b: Bytes,
) -> Response {
    let peek: Value = serde_json::from_slice(&b).unwrap_or(json!({}));
    let level = if peek["action"] == "approve" {
        Access::Approve
    } else {
        Access::Edit
    };
    let m = member!(api, headers, level);
    let b = body!(b);
    let id = id40(&id);
    let co = &m.company_id;
    let r = match b["action"].as_str() {
        Some("edit") => {
            let blocks: Option<Vec<(String, String)>> = b["blocks"].as_array().map(|a| {
                a.iter()
                    .take(60)
                    .map(|x| (s(&x["id"]), s(&x["text"])))
                    .collect()
            });
            assets::edit_asset(
                &api.db,
                co,
                &id,
                blocks.as_deref(),
                b["competitorOk"].as_bool(),
            )
            .await
        }
        Some("approve") => assets::approve_asset(&api.db, co, &m.user.email, &id).await,
        Some("redraft") => assets::redraft_asset(&api.db, co, &id)
            .await
            .map(|(a, started)| {
                if started {
                    draft_later(&api, co, &m.user.id, &id);
                }
                a
            }),
        _ => abm::say(400, "Bad request"),
    };
    done("/api/abm/assets/[id]", r)
}
/// DELETE /api/abm/assets/{id}
pub async fn asset_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let r = assets::delete_asset(&api.db, &m.company_id, &id40(&id))
        .await
        .map(|_| json!({ "ok": true }));
    done("/api/abm/assets/[id]", r)
}

/// GET /api/abm/providers → { providers, notInList }
pub async fn providers_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let staff = super::public::is_staff(&api.db, &m.user.email).await;
    let r = async {
        let p = providers::list_providers(&api.abm, &m.company_id, staff).await?;
        let u = signals::unmatched(&api.db, &m.company_id, 30).await?;
        Ok::<_, Error>(json!({ "providers": p, "notInList": u }))
    };
    done("/api/abm/providers", r.await)
}
/// POST /api/abm/providers { provider, ...fields } | { provider, disconnect: true } | { sync: true }
pub async fn providers_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body!(b);
    let staff = super::public::is_staff(&api.db, &m.user.email).await;
    let (c, co) = (&api.abm, &m.company_id);
    let r = async {
        if js::truthy(&b["sync"]) {
            let result = providers::sync_provider(c, co).await?;
            return Ok(
                json!({ "result": result, "providers": providers::list_providers(c, co, staff).await? }),
            );
        }
        if js::truthy(&b["disconnect"]) {
            providers::disconnect_provider(c, co, &s(&b["provider"])).await?;
        } else {
            providers::connect_provider(c, co, &s(&b["provider"]), &b).await?;
        }
        Ok::<_, Error>(json!({ "providers": providers::list_providers(c, co, staff).await? }))
    };
    done("/api/abm/providers", r.await)
}
/// POST /api/abm/providers/hook/{token}: public; the token in the URL is the only auth.
pub async fn provider_hook(
    State(api): State<Api>,
    Path(token): Path<String>,
    b: Bytes,
) -> Response {
    let t = String::from_utf8_lossy(&b);
    let raw = js::slice(&t, 500_000);
    let Ok(body) = serde_json::from_str::<Value>(&raw) else {
        return err(400, json!({ "error": "Bad request" }));
    };
    match providers::handle_hook(&api.abm, &js::slice(&token, 80), &body).await {
        Ok(Some(r)) => {
            axum::Json(json!({ "ok": true, "companies": r["companies"] })).into_response()
        }
        Ok(None) => err(401, json!({ "error": "Unknown link" })),
        Err(e) => {
            eprintln!("abm hook: {e}");
            err(503, json!({ "error": "Try again" }))
        }
    }
}

/// POST /api/abm/table { kind: accounts | people, records } → { table_id, added, refreshed, removed, thread_id }
pub async fn table_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::View);
    let t = String::from_utf8_lossy(&b);
    if t.encode_utf16().count() > 5_000_000 {
        return err(413, json!({ "error": "Too large" }));
    }
    let b: Value = if t.is_empty() {
        json!({})
    } else {
        match serde_json::from_str(&t) {
            Ok(v) => v,
            Err(_) => return err(400, json!({ "error": "Bad request" })),
        }
    };
    let kind = if b["kind"] == "people" {
        "people"
    } else {
        "accounts"
    };
    let ws = &m.company_id;
    let recs = b["records"].as_array().cloned().unwrap_or_default();
    let r = async {
        let mut r = table::sync_table(&api.db, ws, kind, ws, &recs).await?;
        let tid = s(&r["table_id"]);
        let thread = match gtm_engine::report::thread_for_table(&api.db, &tid).await? {
            Some(t) => t.to_string(),
            None => gtm_tools::agent::create_thread(&api.db, ws, &tid).await?,
        };
        r["thread_id"] = json!(thread);
        Ok::<_, Error>(r)
    };
    done("/api/abm/table", r.await)
}

/// GET /api/abm/signals
pub async fn signals_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match signal_plays::view(&api.abm, &m.company_id).await {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => {
            eprintln!("abm signals: {e}");
            err(500, json!({ "error": "Internal Server Error" }))
        }
    }
}
/// POST /api/abm/signals { g2_key } | { g2_disconnect } | { event } | { remove_event }. Errors → 400 with the words.
pub async fn signals_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b: Value = serde_json::from_slice(&b).unwrap_or(json!({}));
    let (c, ws) = (&api.abm, &m.company_id);
    let r: Result<bool, String> = async {
        if js::truthy(&b["g2_disconnect"]) {
            signal_plays::disconnect_g2(c, ws).await?;
        } else if let Some(k) = b["g2_key"].as_str() {
            signal_plays::connect_g2(c, ws, k).await?;
        } else if js::truthy(&b["event"]) {
            signal_plays::add_event(c, ws, &b["event"]).await?;
            gtm_areas::abm_flow::sync::kick(&api.db, ws).await;
        } else if js::truthy(&b["remove_event"]) {
            signal_plays::remove_event(c, ws, &s(&b["remove_event"])).await?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
    .await;
    match r {
        Ok(true) => match signal_plays::view(c, ws).await {
            Ok(v) => axum::Json(v).into_response(),
            Err(e) => err(400, json!({ "error": cut_or(&e) })),
        },
        Ok(false) => err(400, json!({ "error": "Nothing to do" })),
        Err(e) => err(400, json!({ "error": cut_or(&e) })),
    }
}
/// A refusal in our words (the app's `publicMessage(e, "Couldn't save")`).
fn cut_or(e: &str) -> String {
    super::public::public_message(e, "Couldn't save")
}

/// Mount the routes `contracts/routes.csv` gives to Rust (tests: all of them).
pub fn mount(mut r: axum::Router<Api>, on: &[&str], every: bool) -> axum::Router<Api> {
    use axum::routing::{get, patch, post};
    let routes: Vec<(&str, axum::routing::MethodRouter<Api>)> = vec![
        ("/api/abm/plays", get(plays_get)),
        ("/api/abm/actions/[id]", post(action_post)),
        ("/api/abm/programs", get(programs_get).post(programs_post)),
        (
            "/api/abm/programs/[id]",
            get(program_get).post(program_post),
        ),
        ("/api/abm/programs/[id]/touches", post(touches_post)),
        (
            "/api/abm/programs/[id]/touches/[touchId]",
            patch(touch_patch),
        ),
        ("/api/abm/assets", get(assets_get).post(assets_post)),
        (
            "/api/abm/assets/[id]",
            post(asset_post).delete(asset_delete),
        ),
        (
            "/api/abm/providers",
            get(providers_get).post(providers_post),
        ),
        ("/api/abm/providers/hook/[token]", post(provider_hook)),
        ("/api/abm/table", post(table_post)),
        ("/api/abm/signals", get(signals_get).post(signals_post)),
    ];
    for (path, h) in routes {
        if every || on.contains(&path) {
            let p = path
                .replace("[touchId]", "{touchId}")
                .replace("[token]", "{token}")
                .replace("[id]", "{id}");
            r = r.route(&p, h);
        }
    }
    r
}
