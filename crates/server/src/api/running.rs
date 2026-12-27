//! Running (Node `app/api/running`, `pipeline/ops/running.ts`): everything in progress for one company in one list
//! (table fills, plays, pictures, ad research, warehouse syncs, Meta changes), and stopping where stopping really
//! stops something: a table fill, or a Meta change that hasn't started. Anything older than a day is left out.
//! Also `GET /api/ai`: whether the server has an AI key and which model writes, never the key.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

fn source_name(s: &str) -> &str {
    match s {
        "hubspot" => "HubSpot",
        "zoho" => "Zoho CRM",
        "meta_ads" => "Meta Ads",
        "linkedin_ads" => "LinkedIn Ads",
        "search_console" => "Search Console",
        "google_ads" => "Google Ads",
        s => s,
    }
}

fn host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
        .trim_start_matches("www.")
        .to_owned()
}

use gtm_areas::toolkit::js::{tpl, truthy};

pub async fn list(db: &sqlx::PgPool, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let q = |sql: String| {
        let db = db.clone();
        let company = company.to_owned();
        async move {
            sqlx::query_scalar::<_, Value>(&sql)
                .bind(company)
                .fetch_all(&db)
                .await
        }
    };
    let (tables, plays, pics, research, syncs, meta) = tokio::try_join!(
        q(format!("select jsonb_build_object('id', r.id, 'done', r.done, 'total', r.total, 'at', to_char(r.created_at at time zone 'utc', {ISO}), 'table_id', t.id, 'name', t.name,
                'cols', (select string_agg(c.name, ', ') from columns c where c.table_id = t.id and c.key = any(r.column_keys)))
             from runs r join tables t on t.id = r.table_id where t.workspace_id::text = $1 and r.status = 'running' and r.created_at > now() - interval '1 day' order by r.created_at desc limit 20")),
        q(format!("select jsonb_build_object('id', r.id, 'records_in', r.records_in, 'at', to_char(r.created_at at time zone 'utc', {ISO}), 'test', r.test, 'play_id', p.id, 'name', p.name)
             from play_runs r join plays p on p.id = r.play_id where p.workspace_id::text = $1 and r.status = 'running' and r.created_at > now() - interval '1 day' order by r.created_at desc limit 20")),
        q(format!("select jsonb_build_object('id', id, 'kind', kind, 'size', size, 'versions', versions, 'at', to_char(started_at at time zone 'utc', {ISO}))
             from ad_jobs where company_id::text = $1 and state = 'making' and started_at > now() - interval '1 day' order by started_at desc limit 20")),
        q(format!("select jsonb_build_object('id', id, 'url', url, 'brand_name', brand_name, 'at', to_char(created_at at time zone 'utc', {ISO}))
             from ad_research where company_id::text = $1 and status = 'gathering' and created_at > now() - interval '1 day' order by created_at desc limit 10")),
        q(format!("select jsonb_build_object('id', id, 'source', source, 'rows_in', rows_in, 'at', to_char(started_at at time zone 'utc', {ISO}))
             from wh.sync_runs where company_id::text = $1 and status = 'running' and started_at > now() - interval '1 day' order by started_at desc limit 20")),
        q(format!("select jsonb_build_object('id', id, 'kind', kind, 'payload', payload, 'status', status, 'at', to_char(created_at at time zone 'utc', {ISO}))
             from ad_writes where company_id::text = $1 and status in ('queued','running') and created_at > now() - interval '1 day' order by created_at desc limit 20")),
    )?;
    let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let mut out: Vec<Value> = Vec::new();
    for r in tables {
        let cols = if truthy(&r["cols"]) {
            s(&r["cols"])
        } else {
            "columns".into()
        };
        out.push(json!({ "id": format!("table:{}", s(&r["id"])), "kind": "table", "title": format!("Filling {cols}"), "detail": r["name"],
            "href": format!("/outbound/t/{}", s(&r["table_id"])), "started_at": r["at"], "done": r["done"], "total": r["total"], "stop": "Stop" }));
    }
    for r in plays {
        let mut v = json!({ "id": format!("play:{}", s(&r["id"])), "kind": "play",
            "title": format!("{} the play “{}”", if truthy(&r["test"]) { "Testing" } else { "Running" }, s(&r["name"])),
            "href": format!("/outbound/plays/{}", s(&r["play_id"])), "started_at": r["at"] });
        if truthy(&r["records_in"]) {
            v["detail"] = json!(format!("{} records", tpl(&r["records_in"])));
        }
        out.push(v);
    }
    for r in pics {
        let versions = r["versions"].as_array().cloned().unwrap_or_default();
        let title = if r["kind"] == "video" {
            "Making an ad video".to_owned()
        } else if versions.len() == 1 {
            "Making a picture".to_owned()
        } else {
            format!("Making {} pictures", versions.len())
        };
        let done = versions.iter().filter(|x| x["state"] != "making").count();
        out.push(json!({ "id": format!("pictures:{}", s(&r["id"])), "kind": "pictures", "title": title, "detail": r["size"], "href": "/creatives/ads",
            "started_at": r["at"], "done": done, "total": versions.len() }));
    }
    for r in research {
        let name = if truthy(&r["brand_name"]) {
            s(&r["brand_name"])
        } else {
            host(&s(&r["url"]))
        };
        out.push(json!({ "id": format!("research:{}", s(&r["id"])), "kind": "research", "title": format!("Researching {name}"),
            "href": format!("/creatives/ads/research/{}", s(&r["id"])), "started_at": r["at"] }));
    }
    for r in syncs {
        let mut v = json!({ "id": format!("sync:{}", s(&r["id"])), "kind": "sync", "title": format!("Syncing {}", source_name(&s(&r["source"]))),
            "href": "/connections", "started_at": r["at"] });
        if truthy(&r["rows_in"]) {
            v["detail"] = json!(format!("{} rows so far", tpl(&r["rows_in"])));
        }
        out.push(v);
    }
    for r in meta {
        let p = &r["payload"];
        let pick = |a: &str, b: &str, d: &str| {
            [&p[a], &p[b]]
                .into_iter()
                .find(|v| !v.is_null())
                .map_or(d.to_owned(), |v| {
                    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
                })
        };
        let title = match r["kind"].as_str() {
            Some("upload_paused_ad") => format!(
                "Uploading “{}” to Meta, paused",
                pick("name", "headline", "an ad")
            ),
            Some("set_budget") => format!(
                "Setting a Meta ad set to ${} a day",
                tpl(&p["dailyBudgetUsd"])
            ),
            _ => format!(
                "{} Meta ad {}",
                if p["status"] == "ACTIVE" {
                    "Turning on"
                } else {
                    "Pausing"
                },
                pick("adId", "adId", "undefined")
            ),
        };
        let mut v = json!({ "id": format!("meta:{}", s(&r["id"])), "kind": "meta", "title": title, "href": "/creatives/library?tab=running", "started_at": r["at"] });
        if r["status"] == "queued" {
            v["stop"] = json!("Cancel");
        }
        out.push(v);
    }
    out.sort_by(|a, b| s(&b["started_at"]).cmp(&s(&a["started_at"])));
    Ok(out)
}

pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    match list(&api.db, &m.company_id).await {
        Ok(items) => Json(json!({ "items": items })).into_response(),
        Err(e) => {
            eprintln!("/api/running: {e}");
            error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
        }
    }
}

/// POST {id}: stop one item.
pub async fn post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&b).unwrap_or_else(|_| json!({}));
    let id = match &b["id"] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let (kind, raw) = id.split_once(':').unwrap_or((id.as_str(), ""));
    let raw = raw.split(':').next().unwrap_or("");
    let say = |msg: &str| error(StatusCode::BAD_REQUEST, msg);
    match kind {
        "table" => {
            let found: Result<Option<uuid::Uuid>, _> = sqlx::query_scalar(
                "select r.id from runs r join tables t on t.id = r.table_id where r.id::text = $1 and t.workspace_id::text = $2 and r.status = 'running'",
            )
            .bind(raw)
            .bind(&m.company_id)
            .fetch_optional(&api.db)
            .await;
            match found {
                Ok(Some(_)) => match gtm_engine::runs::cancel_run(&api.db, raw).await {
                    Ok(()) => Json(json!({ "stopped": true })).into_response(),
                    Err(e) => say(&e.to_string()),
                },
                Ok(None) => say("It already finished"),
                Err(e) => say(&e.to_string()),
            }
        }
        "meta" => {
            let r = sqlx::query(
                "update ad_writes set status = 'declined', decided_by = $3, decided_at = now(), done_at = now(), error = 'Cancelled'
                  where id::text = $1 and company_id::text = $2 and status = 'queued'",
            )
            .bind(raw)
            .bind(&m.company_id)
            .bind(&m.user.email)
            .execute(&api.db)
            .await;
            match r {
                Ok(r) if r.rows_affected() > 0 => Json(json!({ "stopped": true })).into_response(),
                Ok(_) => say(
                    "It already started, so it can't be canceled; you can undo it once it's done",
                ),
                Err(e) => say(&e.to_string()),
            }
        }
        _ => say("This one can't be stopped; it finishes on its own"),
    }
}

/// GET /api/ai
pub async fn ai(State(api): State<Api>, headers: HeaderMap) -> Response {
    if let Err(r) = api.member(&headers).await {
        return r;
    }
    let c = gtm_ai::Config::from_lookup(|k| std::env::var(k).ok());
    match c.status() {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.message),
    }
}
