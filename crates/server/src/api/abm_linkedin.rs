//! ABM on the customer's own LinkedIn ad account: every `/api/abm/linkedin*` route (Node `app/api/abm/linkedin/`).

use super::Api;
use super::abm_flow::{abm_member, done, prep};
use axum::{
    body::Bytes,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_linkedin::connection::LI_STATE_COOKIE;
use gtm_areas::abm_linkedin::sync::RESULTS_NOTE;
use gtm_areas::abm_linkedin::util::{cut, js_num, js_str, truthy};
use gtm_areas::abm_linkedin::{Fail, R};
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;

const MAX: usize = 100_000;

fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js_str(v)
    }
}
fn redirect(to: &str, cookie: Option<String>) -> Response {
    let mut r = (StatusCode::SEE_OTHER, [(header::LOCATION, to.to_owned())]).into_response();
    if let Some(c) = cookie
        && let Ok(v) = c.parse()
    {
        r.headers_mut().append(header::SET_COOKIE, v);
    }
    r
}
fn cookie_of(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| {
            gtm_areas::abm_linkedin::campaigns::decode_uri_component(v)
                .unwrap_or_else(|| v.to_owned())
        })
}

/// GET /api/abm/linkedin[?accounts=1]: the connection, and the ad accounts to pick from.
pub async fn status_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let accounts = q.get("accounts").map(String::as_str) == Some("1");
    let staff = super::public::is_staff(&api.db, &m.user.email).await;
    done(
        "/api/abm/linkedin",
        api.abm_li.status(&m.company_id, accounts, staff).await,
    )
}

/// POST /api/abm/linkedin { disconnect } | { adAccount }.
pub async fn status_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let li = &api.abm_li;
    let staff = super::public::is_staff(&api.db, &m.user.email).await;
    done(
        "/api/abm/linkedin",
        async {
            if truthy(&b["disconnect"]) {
                li.disconnect(&m.company_id).await?;
                return li.status(&m.company_id, false, staff).await;
            }
            li.pick_ad_account(&m.company_id, &s(&b["adAccount"]))
                .await?;
            li.status(&m.company_id, true, staff).await
        }
        .await,
    )
}

/// GET /api/abm/linkedin/start[?json=1]: LinkedIn's consent page (a redirect; `json=1`: `{ url }`, for the desktop
/// app, which opens it in the person's browser), with the sealed state cookie (10 minutes). On the desktop the sealed
/// state is the OAuth state itself (see `desktop_signin`).
pub async fn start(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match abm_member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let li = &api.abm_li;
    let desktop = super::desktop_signin::on();
    let as_json = q.get("json").map(String::as_str) == Some("1");
    let origin = super::public::origin_of(&headers);
    let back_to = super::desktop_signin::origin(&origin, desktop);
    match li
        .start_auth(&m.company_id, &m.user.email, Some(&back_to))
        .await
    {
        Ok((url, cookie)) => {
            let url = if desktop {
                super::desktop_signin::with_sealed_state(&url, &cookie)
            } else {
                url
            };
            let expires = (chrono::Utc::now() + chrono::Duration::seconds(600))
                .format("%a, %d %b %Y %H:%M:%S GMT");
            let secure = if origin.starts_with("https://") {
                "; Secure"
            } else {
                ""
            };
            let c = format!(
                "{LI_STATE_COOKIE}={}; Path=/api/abm/linkedin; Expires={expires}; Max-Age=600{secure}; HttpOnly; SameSite=lax",
                gtm_areas::abm_linkedin::util::encode_uri_component(&cookie)
            );
            if as_json {
                let mut r = axum::Json(json!({ "url": url })).into_response();
                if let Ok(v) = c.parse() {
                    r.headers_mut().append(header::SET_COOKIE, v);
                }
                return r;
            }
            redirect(&url, Some(c))
        }
        Err(e) => {
            let r = if e.is_abm() && e.status() == 503 {
                "not_ready"
            } else {
                "failed"
            };
            if as_json {
                return axum::Json(json!({ "error": r })).into_response();
            }
            redirect(&format!("{origin}/agent?settings=setup&lads={r}"), None)
        }
    }
}

/// GET /api/abm/linkedin/callback?code&state[&error]: back to Settings › Connections with what happened (the desktop:
/// a page in the person's browser that says to go back to the app).
pub async fn callback(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let li = &api.abm_li;
    let origin = super::public::origin_of(&headers);
    let g = |k: &str| q.get(k).map(String::as_str);
    let cookie = cookie_of(&headers, LI_STATE_COOKIE);
    let from_url = cookie.is_none() && super::desktop_signin::on();
    let cookie = if from_url {
        g("state").map(str::to_owned)
    } else {
        cookie
    };
    let back = |r: &str| {
        if from_url {
            return super::desktop_signin::done_page(r, "LinkedIn Ads");
        }
        redirect(
            &format!("{origin}/agent?settings=setup&lads={r}"),
            Some(format!(
                "{LI_STATE_COOKIE}=; Path=/api/abm/linkedin; Max-Age=0"
            )),
        )
    };
    let Some((inner, company, email)) = li.read_state_cookie(cookie.as_deref()) else {
        return back("expired");
    };
    let ok = if from_url {
        super::desktop_signin::may_finish(
            &api,
            &company,
            None,
            Some(&email),
            gtm_auth::own::Role::Editor,
        )
        .await
    } else {
        let raw = headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        match api.auth.member(&api.db, raw, Some(&company)).await {
            Ok(m) => m.require("abm", Access::Edit).is_ok(),
            Err(_) => false,
        }
    };
    if !ok {
        return back("signin");
    }
    let state = if from_url {
        Some(inner.as_str())
    } else {
        g("state")
    };
    match li
        .callback(g("code"), state, g("error"), cookie.as_deref())
        .await
    {
        Ok((_, _, picked)) => back(if picked { "connected" } else { "pick" }),
        Err(e) => {
            if !e.is_abm() {
                eprintln!("abm linkedin callback {}", e.message());
            }
            back(match e.abm_code() {
                "denied" => "denied",
                "bad_state" => "expired",
                _ => "failed",
            })
        }
    }
}

/// GET /api/abm/linkedin/accounts: the ABM accounts with their LinkedIn organization.
pub async fn accounts_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/linkedin/accounts",
        async { Ok(json!({ "accounts": api.abm_li.linkedin_accounts(&m.company_id).await? })) }
            .await,
    )
}

/// POST /api/abm/linkedin/accounts { resolve, force?, accountIds? } | { accountId, urn, name }.
pub async fn accounts_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let li = &api.abm_li;
    done(
        "/api/abm/linkedin/accounts",
        async {
            if truthy(&b["resolve"]) {
                let ids = b["accountIds"]
                    .as_array()
                    .map(|a| a.iter().map(js_str).collect());
                let r = li
                    .resolve_accounts(&m.company_id, &m.user.id, ids, truthy(&b["force"]))
                    .await?;
                return Ok(
                    json!({ "result": r, "accounts": li.linkedin_accounts(&m.company_id).await? }),
                );
            }
            li.pick_org(
                &m.company_id,
                &s(&b["accountId"]),
                &s(&b["urn"]),
                &s(&b["name"]),
            )
            .await?;
            Ok(json!({ "accounts": li.linkedin_accounts(&m.company_id).await? }))
        }
        .await,
    )
}

/// GET /api/abm/linkedin/campaigns: the campaigns and the connection.
pub async fn campaigns_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let li = &api.abm_li;
    done("/api/abm/linkedin/campaigns", async {
        Ok(json!({ "campaigns": li.list_campaigns(&m.company_id).await?, "linkedin": li.status(&m.company_id, false, false).await? }))
    }
    .await)
}

/// POST /api/abm/linkedin/campaigns { tier, name, accountIds? }.
pub async fn campaigns_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let b = if b.is_null() { json!({}) } else { b };
    done(
        "/api/abm/linkedin/campaigns",
        api.abm_li
            .create_campaign(&m.company_id, &m.user.email, &b)
            .await,
    )
}

/// GET /api/abm/linkedin/campaigns/{id}: the campaign page, with the results note.
pub async fn campaign_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let r = api
        .abm_li
        .view_campaign(&m.company_id, &id)
        .await
        .map(|mut v| {
            v["note"] = json!(RESULTS_NOTE);
            v
        });
    done("/api/abm/linkedin/campaigns/[id]", r)
}

/// POST /api/abm/linkedin/campaigns/{id} { do: save | audience | push | pause | resume | budget | recheck }.
pub async fn campaign_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let (li, co) = (&api.abm_li, &m.company_id);
    let r: R<Value> = match b["do"].as_str() {
        Some("save") => li.save_campaign(co, &id, &b).await,
        Some("audience") => li.check_audience(co, &id).await,
        Some("push") => li.push_campaign(co, &id).await,
        Some("pause") => li.set_paused(co, &id, true).await,
        Some("resume") => li.set_paused(co, &id, false).await,
        Some("budget") => {
            li.set_budget(co, &id, js_num(&b["daily"]), js_num(&b["total"]))
                .await
        }
        Some("recheck") => li.recheck_tla(co, &id).await,
        _ => Err(Fail::abm(400, "Bad request")),
    };
    done("/api/abm/linkedin/campaigns/[id]", r)
}

/// DELETE /api/abm/linkedin/campaigns/{id}: a draft that never reached LinkedIn.
pub async fn campaign_delete(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let (m, _) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/linkedin/campaigns/[id]",
        api.abm_li
            .remove_draft(&m.company_id, &id)
            .await
            .map(|_| json!({ "ok": true })),
    )
}

/// POST /api/abm/linkedin/campaigns/{id}/launch (approvers): group, campaign and ad → ACTIVE.
pub async fn campaign_launch(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let (m, _) = match prep(&api, &headers, Some(&body), Access::Approve, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/linkedin/campaigns/[id]/launch",
        api.abm_li.launch(&m.company_id, &id, &m.user.email).await,
    )
}

/// POST /api/abm/linkedin/campaigns/{id}/image (form, `file`): the ad's image, uploaded to LinkedIn now.
pub async fn campaign_image(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    form: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    let m = match abm_member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let calm = || {
        super::error(
            StatusCode::SERVICE_UNAVAILABLE,
            "That didn't work. Try again in a minute.",
        )
    };
    let Ok(mut form) = form else {
        return calm();
    };
    let mut file: Option<(Vec<u8>, String, String)> = None;
    loop {
        match form.next_field().await {
            Ok(Some(f)) => {
                if f.name() == Some("file") && file.is_none() {
                    let Some(name) = f.file_name().map(str::to_owned) else {
                        // A plain text field named `file`: Node's "Pick an image".
                        break;
                    };
                    let ty = f.content_type().unwrap_or("").to_owned();
                    match f.bytes().await {
                        Ok(b) => file = Some((b.to_vec(), ty, name)),
                        Err(_) => return calm(),
                    }
                }
            }
            Ok(None) => break,
            Err(_) => return calm(),
        }
    }
    let Some((bytes, ty, name)) = file else {
        return super::error(StatusCode::BAD_REQUEST, "Pick an image");
    };
    let name = if name.is_empty() {
        "image".to_owned()
    } else {
        name
    };
    match api
        .abm_li
        .upload_image(&m.company_id, &id, &bytes, &ty, &name)
        .await
    {
        Ok(v) => axum::Json(v).into_response(),
        Err(Fail::Abm {
            status, message, ..
        }) => super::error(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
            &message,
        ),
        Err(e) => {
            eprintln!("abm linkedin image {}", e.message());
            calm()
        }
    }
}

/// GET /api/abm/linkedin/account/{id}: the account's Ads tab.
pub async fn account_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::View, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/linkedin/account/[id]",
        api.abm_li.account_ads(&m.company_id, &cut(&id, 40)).await,
    )
}

/// POST /api/abm/linkedin/account/{id} { do: one | cluster | reach | committee }.
pub async fn account_post(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let id = cut(&id, 40);
    let (li, co, by) = (&api.abm_li, &m.company_id, &m.user.email);
    let r: R<Value> = match b["do"].as_str() {
        Some("one") => li.start_one_to_one(co, by, &id).await.map(
            |v| json!({ "campaign": { "id": v["campaign"]["id"], "name": v["campaign"]["name"] } }),
        ),
        Some("cluster") => match li.add_to_cluster(co, by, std::slice::from_ref(&id)).await {
            Ok(v) => match v.into_iter().next() {
                Some(c) => Ok(json!({ "campaign": c })),
                None => Err(Fail::abm(404, "That account isn't in ABM")),
            },
            Err(e) => Err(e),
        },
        Some("reach") => li
            .reach(co, std::slice::from_ref(&id), true)
            .await
            .map(|v| json!({ "reach": v.into_iter().next().unwrap_or(Value::Null) })),
        Some("committee") => li.committee_audience(co, &id).await,
        _ => Err(Fail::abm(400, "Bad request")),
    };
    done("/api/abm/linkedin/account/[id]", r)
}

/// POST /api/abm/linkedin/reach { accountIds } → the plan; { apply: [{ accountId, mode }] } → the drafts.
pub async fn reach(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, b) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let li = &api.abm_li;
    let r: R<Value> = async {
        if let Some(a) = b["apply"].as_array() {
            let picks: Vec<(String, bool)> = a
                .iter()
                .take(200)
                .map(|x| (cut(&s(&x["accountId"]), 40), x["mode"] == "one"))
                .filter(|x| !x.0.is_empty())
                .collect();
            if picks.is_empty() {
                return Err(Fail::abm(400, "Pick accounts"));
            }
            return li.apply_ads(&m.company_id, &m.user.email, &picks).await;
        }
        let ids: Vec<String> = b["accountIds"]
            .as_array()
            .map(|a| a.iter().take(200).map(|x| cut(&js_str(x), 40)).collect())
            .unwrap_or_default();
        if ids.is_empty() {
            return Err(Fail::abm(400, "Pick accounts"));
        }
        li.plan_ads(&m.company_id, &ids).await
    }
    .await;
    done("/api/abm/linkedin/reach", r)
}

/// POST /api/abm/linkedin/sync: this company's results now.
pub async fn sync(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let (m, _) = match prep(&api, &headers, Some(&body), Access::Edit, MAX).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    done(
        "/api/abm/linkedin/sync",
        api.abm_li
            .sync_company(&m.company_id)
            .await
            .map(|r| json!({ "result": r })),
    )
}

/// GET /api/abm/linkedin/typeahead?facet&q: LinkedIn's own suggestions (edit rights, as Node).
pub async fn typeahead(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let (m, _) = match prep(&api, &headers, None, Access::Edit, 0).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    let r = api.abm_li.typeahead(&m.company_id, &g("facet"), &g("q")).await.map(|items| {
        json!({ "items": items.into_iter().map(|(urn, name)| json!({ "urn": urn, "name": name })).collect::<Vec<_>>() })
    });
    done("/api/abm/linkedin/typeahead", r)
}
