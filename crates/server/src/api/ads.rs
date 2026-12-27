//! Creatives' Make an ad (Node `app/api/ads/engine/route.ts` and `app/api/ads/file/route.ts`): research → findings by
//! the company's AI → approve ideas → pictures → edit / remix → approve → upload to Meta paused.
//! GET ?view=list | research&id= | creatives&research= (or &status=) | creative&id= | meta.
//! POST {action}: research | distill | decide | make | edit | remix | status | upload. Members with Creatives access
//! (edit for POST). `/api/ads/file?k=` serves the company's own ad pictures.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::ads::{
    engine::{Box01, CreativeFilter, EngineError, MakeIn, ResearchIn},
    make::ad_prefix,
};
use gtm_auth::member::{Access, Member};
use serde_json::{Value, json};
use std::collections::HashMap;

async fn member(api: &Api, headers: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    m.require("creatives", need).map_err(|e| {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        (status, [("content-type", "application/json")], e.body()).into_response()
    })?;
    Ok(m)
}

fn bad(e: EngineError) -> Response {
    if e.status >= 500 {
        eprintln!("/api/ads/engine: {}", e.message);
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
    }
    error(
        StatusCode::from_u16(e.status).unwrap_or(StatusCode::BAD_REQUEST),
        &e.message,
    )
}

/// Each creative with `view`: a signed link on R2, null locally (the screen uses `/api/ads/file`).
fn with_views(api: &Api, rows: Vec<Value>) -> Vec<Value> {
    rows.into_iter()
        .map(|mut c| {
            let view = c["asset_key"]
                .as_str()
                .and_then(|k| api.ads.files.signed_url(k));
            c["view"] = json!(view);
            c
        })
        .collect()
}

async fn one(api: &Api, sql: &str, id: &str) -> Result<Value, EngineError> {
    Ok(
        sqlx::query_scalar::<_, Value>(&format!("select to_jsonb(t) from ({sql}) t"))
            .bind(id)
            .fetch_optional(&api.db)
            .await?
            .unwrap_or(Value::Null),
    )
}

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member(&api, &headers, Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let co = m.company_id.as_str();
    let id = q.get("id").map_or("", String::as_str);
    let ads = &api.ads;
    let r: Result<Value, EngineError> = async {
        match q.get("view").map_or("list", String::as_str) {
            "list" => Ok(json!({ "research": ads.research_list(co).await? })),
            "research" => {
                let mut r = ads.get_research(co, id).await?;
                r["styleGuide"] = ads.style_guide(co).await?;
                Ok(r)
            }
            "creatives" => {
                let rows = match q.get("research") {
                    Some(research) => sqlx::query_scalar::<_, Value>(
                        "select coalesce(jsonb_agg(to_jsonb(t) order by t.created_at desc), '[]') from (
                           select c.* from creatives c left join ad_concepts k on k.id = c.concept_id where c.company_id::text = $1
                             and (k.research_id::text = $2 or c.parent_id in (select c2.id from creatives c2 join ad_concepts k2 on k2.id = c2.concept_id where k2.research_id::text = $2))
                           order by c.created_at desc limit 200) t",
                    )
                    .bind(co)
                    .bind(research)
                    .fetch_one(&api.db)
                    .await?
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                    None => {
                        ads.creatives(
                            co,
                            &CreativeFilter {
                                status: q.get("status").cloned(),
                                limit: Some(100),
                                ..Default::default()
                            },
                        )
                        .await?
                    }
                };
                Ok(json!({ "creatives": with_views(&api, rows) }))
            }
            "creative" => {
                let c = ads.creative(co, id).await?;
                let idea = match c["concept_id"].as_str() {
                    Some(k) => one(&api, "select headline, sub, cta, picture_idea, hook, answers, gap from ad_concepts where id::text = $1", k).await?,
                    None => Value::Null,
                };
                let parent = match c["parent_id"].as_str() {
                    Some(p) => one(&api, "select id, change, created_at from creatives where id::text = $1", p).await?,
                    None => Value::Null,
                };
                let children: i64 = sqlx::query_scalar("select count(*) from creatives where parent_id::text = $1")
                    .bind(c["id"].as_str())
                    .fetch_one(&api.db)
                    .await?;
                let c = with_views(&api, vec![c]).pop().unwrap_or_default();
                Ok(json!({ "creative": c, "idea": idea, "parent": parent, "children": children }))
            }
            "meta" => {
                let v = api.meta.view(co).await.map_err(|e| EngineError::new(e.message))?;
                let sets = if v["connected"] == true && v["status"] == "ok" {
                    api.meta.ad_sets(co).await.unwrap_or_else(|_| json!([]))
                } else {
                    json!([])
                };
                Ok(json!({ "meta": v, "adSets": sets }))
            }
            _ => Err(EngineError::new("Unknown view")),
        }
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => bad(e),
    }
}

/// JS `String(x)`.
fn s(b: &Value, k: &str) -> String {
    match &b[k] {
        Value::String(s) => s.clone(),
        Value::Null if b.get(k).is_none() => "undefined".into(),
        v => v.to_string(),
    }
}
fn s_or(b: &Value, k: &str) -> String {
    if b[k].is_null() {
        String::new()
    } else {
        s(b, k)
    }
}
fn list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
/// JS `Number(x) || d`.
fn num_or(v: &Value, d: f64) -> f64 {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if s.trim().is_empty() => Some(0.),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    };
    n.filter(|x| *x != 0. && !x.is_nan()).unwrap_or(d)
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let (co, user, who) = (
        m.company_id.as_str(),
        m.user.id.as_str(),
        m.user.email.as_str(),
    );
    let ads = &api.ads;
    let r: Result<Value, EngineError> = async {
        match b["action"].as_str().unwrap_or("") {
            "research" => {
                let a = ResearchIn {
                    url: s_or(&b, "url"),
                    competitors: list(&b["competitors"]),
                    topics: vec![],
                };
                ads.research(co, user, who, &a).await
            }
            "distill" => {
                let n = num_or(&b["ideas"], 5.).clamp(1., 50.) as usize;
                ads.distill(co, user, &s(&b, "id"), n).await
            }
            "decide" => ads.decide_ideas(co, &list(&b["ids"]), truthy(&b["approve"])).await,
            "make" => {
                let sizes = if b["sizes"].is_null() { vec!["meta-4x5".to_owned()] } else { list(&b["sizes"]) };
                let a = MakeIn {
                    concept_ids: list(&b["ids"]),
                    text: None,
                    sizes,
                    versions: Some(num_or(&b["versions"], 1.) as i64),
                    ref_key: None,
                    show_name: truthy(&b["showName"]),
                };
                ads.make(co, user, who, &a).await
            }
            "edit" => {
                let n = |k: &str| b["box"][k].as_f64();
                let bx = match (n("x"), n("y"), n("w"), n("h")) {
                    (Some(x), Some(y), Some(w), Some(h)) => Some(Box01 { x, y, w, h }),
                    _ => None,
                };
                ads.edit(co, user, who, &s(&b, "id"), &s_or(&b, "instruction"), bx).await
            }
            "remix" => {
                let size = b["size"].as_str();
                ads.remix(co, user, who, &s(&b, "id"), &s_or(&b, "change"), size).await
            }
            "status" => ads.set_creative_status(co, &s(&b, "id"), b["status"].as_str().unwrap_or("")).await,
            "upload" => {
                // A picture from the ad engine (its id), else one made in Make an ad (its file, approved in Creatives).
                let by_id = gtm_areas::toolkit::js::truthy(&b["id"]);
                let a = json!({ "creativeId": if by_id { s(&b, "id") } else { String::new() }, "imageKey": if by_id { String::new() } else { s_or(&b, "imageKey") }, "adSetId": s_or(&b, "adSetId"), "headline": s_or(&b, "headline"),
                                "primaryText": s_or(&b, "primaryText"), "link": s_or(&b, "link"), "cta": b["cta"] });
                api.meta.ask_upload(co, &a, who, "app").await.map_err(|e| {
                    if e.message.starts_with("Database error") {
                        EngineError { message: e.message, status: 500 }
                    } else {
                        EngineError::new(e.message)
                    }
                })
            }
            _ => Err(EngineError::new("Unknown request")),
        }
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => bad(e),
    }
}

/// `/api/ads/file?k=`: the Ad library's (adlib/…, any member) and the company's own ad pictures and videos. R2 answers through a signed link; without R2 the
/// bytes come from the local folder.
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
    // The Ad library's files (adlib/…) are for every member; made ads only for their own company.
    if !gtm_files::safe_key(k)
        || !(k.starts_with("adlib/") || k.starts_with(&ad_prefix(&m.company_id)))
    {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    if let Some(url) = api.ads.files.signed_url(k) {
        return (
            StatusCode::FOUND,
            [
                (header::LOCATION, url),
                (header::CACHE_CONTROL, "private, max-age=3000".into()),
            ],
        )
            .into_response();
    }
    let Some(bytes) = api.ads.files.read_local(k).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let ty = match k.rsplit('.').next().unwrap_or("") {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    };
    (
        [
            (header::CONTENT_TYPE, ty),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response()
}
