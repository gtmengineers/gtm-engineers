//! Activity › Schedules and Activity (Node `app/api/schedules`, `app/api/activity`, `lib/server/activity.ts`):
//! the company's schedules (change, add, delete, run now) and every run the agents did with what's coming up.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::schedules::cards::{self, Error};
use gtm_areas::toolkit::js::{jnum, truthy};
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;

const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

fn email_ready() -> bool {
    std::env::var("RESEND_API_KEY").is_ok_and(|v| !v.trim().is_empty())
}

/// GET /api/schedules → { tz, staff, cards, elsewhere, addable, choices }
pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let tz: Option<String> = sqlx::query_scalar::<_, Option<String>>(
            "select tz from workspaces where id::text = $1",
        )
        .bind(&m.company_id)
        .fetch_optional(&api.db)
        .await?
        .flatten();
        let (addable, choices) = cards::addable_and_choices(&api.db, &m.company_id).await;
        let cards = cards::cards(&api.db, &m.company_id, email_ready()).await?;
        let elsewhere = cards::elsewhere(&api.db, &m.company_id).await;
        // GTM Engineers staff (ADMIN_EMAILS or the staff table), not the company's own admins.
        let staff = super::public::is_staff(&api.db, &m.user.email).await;
        Ok::<_, sqlx::Error>(
            json!({ "tz": tz, "staff": staff, "cards": cards, "elsewhere": elsewhere, "addable": addable, "choices": choices }),
        )
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("schedules {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load schedules. Try again.",
            )
        }
    }
}

/// POST /api/schedules: { estimate } | { add } | { remove, key } | { run, key } | { key, enabled?, cadence?, maxPerMonth?, skipNext?, locked?, tz? }
pub async fn post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if let Err(e) = m.require("search", Access::Edit) {
        let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
        return (status, [("content-type", "application/json")], e.body()).into_response();
    }
    let b: Value = serde_json::from_slice(&b).unwrap_or_else(|_| json!({}));
    let key = match &b["key"] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let staff = super::public::is_staff(&api.db, &m.user.email).await;
    let db = &api.db;
    let company = &m.company_id;
    let r: Result<Value, Error> = async {
        if truthy(&b["estimate"]) {
            let kind = b["estimate"]["type"].as_str().unwrap_or("");
            let params = b["estimate"]
                .get("params")
                .filter(|p| !p.is_null())
                .cloned()
                .unwrap_or_else(|| json!({}));
            return Ok(json!({ "credits": cards::estimate_new(db, company, kind, &params).await }));
        }
        if truthy(&b["add"]) {
            let a = &b["add"];
            let kind = match &a["type"] {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                v => v.to_string(),
            };
            let params = a
                .get("params")
                .filter(|p| !p.is_null())
                .cloned()
                .unwrap_or_else(|| json!({}));
            let k =
                cards::add(db, company, &kind, &params, a.get("cadence"), &m.user.email).await?;
            return Ok(json!({ "ok": true, "key": k }));
        }
        if truthy(&b["remove"]) {
            cards::remove(db, company, &key, staff).await?;
            return Ok(json!({ "ok": true }));
        }
        if truthy(&b["run"]) {
            cards::run_now(db, company, &key, &m.user.email).await?;
            return Ok(json!({ "queued": true }));
        }
        let next = cards::update(db, company, &key, &b, &m.user.email, staff).await?;
        Ok(json!({ "ok": true, "nextAt": next }))
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(Error::Say(msg)) => error(StatusCode::BAD_REQUEST, &msg),
        Err(Error::Db(e)) => {
            eprintln!("schedules post {e}");
            error(StatusCode::BAD_REQUEST, "That didn't work. Try again.")
        }
    }
}

// ---- Activity ----

/// Price-list labels are for admin; on Activity they read as plain words.
fn plain(action: &str) -> Option<(&'static str, &'static str)> {
    Some(match action {
        "search.serp_analyze" => ("Read the top Google results", "keyword"),
        "search.rank_check" => ("Checked rankings", "keyword"),
        "search.content_audit" => ("Checked your pages", "page"),
        "search.page_audit" => ("Checked a page", "page"),
        "search.topical_map" => ("Mapped your topics", ""),
        "search.ai_visibility" => ("Checked AI answers", "prompt"),
        "search.publish_check" => ("Checked a published page", "page"),
        "search.writing" => ("Written by your AI", "page"),
        "search.ai_probe" => ("Asked the AIs", "answer"),
        "search.read_page" => ("Read your article from a link", "page"),
        "social.writing" => ("Written by your AI", "post"),
        "newsletter.writing" => ("Written by your AI", "issue"),
        "social.watch_check" => ("Checked watched profiles", "profile"),
        "social.viral_search" => ("Searched for viral posts", "search"),
        "ads.keyword_plan" => ("Built a Google Ads keyword plan", "search"),
        "social.competitor_research" => ("Read competitors on LinkedIn", "page"),
        "competitors.ads_linkedin" => ("Checked competitors' LinkedIn ads", "competitor"),
        "competitors.ads_google" => ("Checked competitors' Google ads", "competitor"),
        "competitors.ads_meta" => ("Checked competitors' Meta ads", "competitor"),
        "competitors.ads_tiktok" => ("Checked competitors' TikTok ads", "competitor"),
        "competitors.ad_read" => ("Read competitors' ad pictures", "competitor"),
        "competitors.landing_shot" => ("Screenshots of competitors' landing pages", "competitor"),
        "competitors.paid_keywords" => ("Read competitors' Google Ads keywords", "competitor"),
        "competitors.people_posts" => ("Read competitor people's LinkedIn posts", "person"),
        "outbound.enrich_signal" => ("Researched each row", "row"),
        "outbound.enrich_person" => ("Found the right person", "person"),
        "outbound.enrich_email" => ("Found work emails", "person"),
        "outbound.enrich_phone" => ("Found phone numbers", "person"),
        "outbound.verify_email" => ("Checked emails", "email"),
        "outbound.find_accounts" => ("Found accounts", "company"),
        "abm.signal_refresh" => ("Checked account news and hiring", "account"),
        "abm.job_change" => ("Checked if past champions moved jobs", "person"),
        "abm.provider_sync" => ("Synced website visitors", ""),
        "abm.ads_sync" => ("Pulled LinkedIn ad results", ""),
        "abm.ad_picture" => ("Made an ad picture per account", "picture"),
        "competitors.monitor_check" => ("Checked competitors", "check"),
        "competitors.watch_daily" => ("Checked competitors for changes", "competitor"),
        "search.competitor_structure" => {
            ("Read how competitors structure their sites", "competitor")
        }
        "brain.reread" => ("Re-read your website", ""),
        "workspace.site_read" => ("Read your website", ""),
        _ => return None,
    })
}

/// What Outbound's metered data was for, from the operation.
fn outbound_data(r: &str) -> (&'static str, &'static str) {
    let op = r.split(',').next().unwrap_or("").trim();
    let starts = |ps: &[&str]| ps.iter().any(|p| op.starts_with(p));
    if starts(&["email.verify", "wf.check"]) {
        ("Checked contact details", "person")
    } else if starts(&[
        "email",
        "domain.emails",
        "decision_maker",
        "people",
        "person",
        "web.people",
        "wf",
        "enrich",
    ]) {
        ("Looked up contact details", "person")
    } else if starts(&["compan", "maps", "crm", "tech", "domain"]) {
        ("Looked up company details", "company")
    } else if starts(&["signal", "hiring", "social", "instagram", "meta_ads"]) {
        ("Checked buying signals", "company")
    } else if starts(&["web", "research"]) {
        ("Researched on the web", "lookup")
    } else {
        match op {
            "judge" => ("Checked fit", "row"),
            "search" => ("Searched for accounts", "search"),
            "branch" => ("Sorted rows", "row"),
            _ => ("Looked up contact details", "person"),
        }
    }
}

fn label_of(action: &str, label: &Value, unit: &Value, r: &str) -> (String, String) {
    if action == "outbound.data" || action == "abm.data" {
        let (l, u) = outbound_data(r);
        return (l.into(), u.into());
    }
    let s = |v: &Value| v.as_str().map(str::to_owned);
    match plain(action) {
        // A plain label with no unit falls back to the price list's unit (Node: p?.[1] ?? unit ?? "").
        Some((l, u)) => (
            l.into(),
            if u.is_empty() {
                s(unit).unwrap_or_default()
            } else {
                u.into()
            },
        ),
        None => (
            s(label).unwrap_or_else(|| action.into()),
            s(unit).unwrap_or_default(),
        ),
    }
}

const WHY_OF: &[(&str, &str)] = &[
    ("search.competitor_refresh", "monthly"),
    ("search.new_fill", "setup"),
    ("search.rank_check", "weekly"),
    ("search.ai_check", "weekly"),
    ("workspace.site_reread", "weekly"),
];

/// GET /api/activity?agent=&why= → { numbers, rows, upcoming, month: { used } }
pub async fn activity(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let agent = q.get("agent").filter(|s| !s.is_empty());
    let why = q.get("why").filter(|s| !s.is_empty());
    let run = async {
        gtm_engine::ledger::ensure_prices(&api.db)
            .await
            .map_err(|e| e.to_string())?;
        // A charge for work a plan's "spend without asking" switch approved says so: why = 'auto'.
        let mut sql = format!(
            "select jsonb_build_object('id', l.id, 'at', to_char(l.at at time zone 'utc', {ISO}), 'agent', l.agent, 'action_key', l.action_key, 'label', p.label,
                'ref', l.ref, 'units', l.units::float8, 'unit', p.unit, 'note', l.note, 'credits', l.credits::float8, 'status', l.status,
                'why', case when exists (
                    select 1 from jobs j where j.id = l.job_id and (
                      (j.kind = 'chief.ask' and j.progress->'approve' ? 'auto' and (j.progress->'approve'->>'sync')::boolean)
                      or exists (select 1 from job_links k join jobs a on a.id = k.parent_job
                                  where k.child_job = j.id and k.kind = 'approved' and a.progress->'approve' ? 'auto')))
                  then 'auto' else l.why end)
               from ledger l left join price_list p on p.action_key = l.action_key
              where l.company_id::text = $1 and l.status in ('reserved', 'settled')"
        );
        let mut args: Vec<String> = vec![];
        if let Some(a) = agent {
            args.push(a.clone());
            sql += &format!(" and l.agent = ${}", args.len() + 1);
        }
        if let Some(w) = why {
            if w == "asked" {
                args.push(String::new());
                sql += &format!(" and (l.why = 'asked' or l.why = ${})", args.len() + 1);
            } else {
                args.push(w.clone());
                sql += &format!(" and l.why = ${}", args.len() + 1);
            }
        }
        sql += " and not (l.credits = 0 and l.usd_cost = 0 and l.status = 'settled' and l.note = '') order by l.at desc limit 200";
        let mut query = sqlx::query_scalar::<_, Value>(&sql).bind(&m.company_id);
        for a in &args {
            query = query.bind(a);
        }
        let rows: Vec<Value> = query.fetch_all(&api.db).await.map_err(|e| e.to_string())?;
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|r| {
                let action = r["action_key"].as_str().unwrap_or("");
                let (label, unit) = label_of(action, &r["label"], &r["unit"], r["ref"].as_str().unwrap_or(""));
                let agent = r["agent"].as_str().unwrap_or("");
                let why = r["why"].as_str().filter(|w| !w.is_empty()).unwrap_or("asked");
                json!({ "label": label, "unit": unit, "id": r["id"], "at": r["at"], "agent": agent, "agentLabel": gtm_engine::ledger::agent_label(agent),
                    "action": action, "units": jnum(r["units"].as_f64().unwrap_or(0.)), "why": why, "note": r["note"],
                    "credits": jnum(r["credits"].as_f64().unwrap_or(0.)), "status": if r["status"] == "reserved" { "running" } else { "done" } })
            })
            .collect();
        let upcoming: Vec<Value> = match cards::cards(&api.db, &m.company_id, email_ready()).await {
            Ok(cards) => {
                let mut up: Vec<Value> = cards
                    .into_iter()
                    .filter(|c| c["kind"] == "timed" && c["enabled"] == true && c["applies"] == true && !c["nextAt"].is_null())
                    .filter(|c| !(c["key"] == "search.new_fill" && c["credits"].as_f64() == Some(0.)))
                    .map(|c| {
                        let when = if c["skipNext"] == true && !c["next3"][1].is_null() { c["next3"][1].clone() } else { c["nextAt"].clone() };
                        let key = c["key"].as_str().unwrap_or("");
                        let why = WHY_OF.iter().find(|w| w.0 == key).map_or("weekly", |w| w.1);
                        json!({ "when": when, "agent": c["agent"], "why": why,
                            "label": format!("{} · {}", c["title"].as_str().unwrap_or(""), c["covers"].as_str().unwrap_or("")),
                            "credits": jnum(c["credits"].as_f64().unwrap_or(0.)) })
                    })
                    .collect();
                up.sort_by(|a, b| a["when"].as_str().cmp(&b["when"].as_str()));
                up
            }
            Err(e) => {
                eprintln!("upcoming {e}");
                vec![]
            }
        };
        // This month's credits (the app's `balance`, which also makes the wallet row when missing).
        let b = gtm_areas::b::budgets::balance(&api.db, &m.company_id)
            .await
            .map_err(|e| e.to_string())?;
        Ok::<_, String>(json!({ "numbers": true, "rows": rows, "upcoming": upcoming,
            "month": { "used": jnum(b.used), "left": jnum(b.available), "allowance": jnum(b.allowance) } }))
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("/api/activity: {e}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                super::public::PLAIN_ERROR,
            )
        }
    }
}
