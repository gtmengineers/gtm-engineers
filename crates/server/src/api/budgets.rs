//! `/api/budgets` (the app's app/api/budgets): the Spend screen. GET: the wallet line, every budget with
//! what it spent this month, open requests and the team (admins); `?area=` what this person's runs there pay from;
//! `?turn=1` what waits on Home; `?refused=1` the budget that just stopped this person's run. POST { action }: save |
//! pause | delete | decide (owners and admins) · ask | pay_from (anyone).

use super::{Api, error, public};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::b::budgets as B;
use gtm_areas::toolkit::js;
use gtm_auth::member::{Member, Role};
use serde_json::{Value, json};
use std::collections::HashMap;

fn is_admin(m: &Member) -> bool {
    matches!(m.role, Role::Owner | Role::Admin)
}
fn walled(e: gtm_areas::b::Error) -> Response {
    match e {
        gtm_areas::b::Error::Bad(m) => error(StatusCode::BAD_REQUEST, &m),
        e => public::public_error(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}
/// The emails a budget change sends (to each person; a failure never fails the answer).
fn send(db: &gtm_db::PgPool, co: &str, mail: Option<B::Mail>) {
    if let Some((to, subject, text)) = mail {
        let (db, co) = (db.clone(), co.to_owned());
        tokio::spawn(async move {
            // One change, one email: nothing sends it a second time, a lost answer is shown in Work.
            let once = gtm_areas::b::mail::Once {
                company: &co,
                kind: "email.budget",
                target: &uuid::Uuid::new_v4().to_string(),
                rev: "1",
                who: gtm_db::effects::Who::approval(None, "budgets"),
            };
            if let Err(e) = gtm_areas::b::mail::send_once(&db, &once, &to, &subject, &text).await {
                eprintln!("budget email: {e}");
            }
        });
    }
}

/// GET /api/budgets
pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let db = &api.db;
    let co = &m.company_id;
    let out = async {
        if let Some(area) = q.get("area").filter(|a| !a.is_empty()) {
            return B::pay_from(db, co, &m.user.id, area).await;
        }
        if q.get("turn").is_some_and(|t| !t.is_empty()) {
            return B::budget_turn(db, co, &m.user.id, is_admin(&m)).await;
        }
        if q.get("refused").is_some_and(|t| !t.is_empty()) {
            // A run stopped by a used-up or paused budget is remembered for ten minutes by the process that refused it.
            let email = B::email_of(db, co, &m.user.id).await;
            return Ok(json!({ "refused": gtm_engine::budgets::refused_for(co, email.as_deref()), "admin": is_admin(&m) }));
        }
        let budgets = B::list_budgets(db, co).await?;
        let now = chrono::Utc::now();
        let start = B::ny_month_start(now);
        let prev = B::ny_month_start(start - chrono::Duration::days(5));
        let cu = B::credit_usd();
        let bal: Option<f64> = sqlx::query_scalar(
            "select balance_credits::float8 from wallets where company_id = $1::uuid",
        )
        .bind(co)
        .fetch_optional(db)
        .await?;
        let spent: f64 = sqlx::query_scalar("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'settled' and coalesce(settled_at, at) >= $2")
            .bind(co).bind(start).fetch_one(db).await?;
        let last: f64 = sqlx::query_scalar("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'settled' and coalesce(settled_at, at) >= $2 and coalesce(settled_at, at) < $3")
            .bind(co).bind(prev).bind(start).fetch_one(db).await?;
        let rows: Vec<(String, f64, i32)> = sqlx::query_as("select agent, sum(credits)::float8 as c, count(*)::int as n from ledger where company_id = $1::uuid and status = 'settled' and coalesce(settled_at, at) >= $2 and credits > 0 group by agent order by 2 desc")
            .bind(co).bind(start).fetch_all(db).await?;
        let mut by_agent: Vec<Value> = rows
            .iter()
            .map(|(a, c, n)| json!({ "agent": a, "usd": js::jnum(B::round2(c * cu)), "runs": n }))
            .collect();
        // Time on each person's AI machine (their host account, Settings › Your AI): one line, this month.
        let machine: Option<(f64, f64)> = sqlx::query_as("select coalesce(sum(usd),0)::float8, coalesce(sum(seconds),0)::float8 / 3600 from spend where workspace_id = $1 and kind = 'ai' and at >= $2")
            .bind(co).bind(start).fetch_optional(db).await.ok().flatten();
        if let Some((usd, h)) = machine.filter(|(u, _)| *u > 0.) {
            by_agent.push(json!({ "agent": "ai-machines", "usd": js::jnum(B::round2(usd)), "runs": js::jnum(js::round(h * 10.) / 10.) }));
        }
        let admin = is_admin(&m);
        let email = B::email_of(db, co, &m.user.id).await;
        let shown: Vec<Value> = budgets
            .iter()
            .filter(|v| {
                admin
                    || v.b.everyone
                    || email
                        .as_ref()
                        .is_some_and(|e| v.b.people.iter().any(|p| p == e))
            })
            .map(B::View::json)
            .collect();
        let requests = if admin {
            B::open_requests(db, co).await?
        } else {
            vec![]
        };
        let mut team = vec![];
        if admin {
            let mut ppl = B::people_of(db, co).await;
            ppl.sort_by(|a, b| gtm_areas::b::locale_cmp(&a.1, &b.1));
            team = ppl
                .into_iter()
                .map(|(email, name, role)| json!({ "email": email, "name": name, "role": role }))
                .collect();
        }
        Ok(json!({
            "admin": admin,
            "walletOn": std::env::var("WALLET").is_ok_and(|v| v == "on"),
            "lastMonthUsd": js::jnum(B::round2(last * cu)),
            "byAgent": by_agent,
            "wallet": { "usd": js::jnum(B::round2(bal.unwrap_or(0.) * cu)), "spentUsd": js::jnum(B::round2(spent * cu)) },
            "resets": B::resets_on(now),
            "budgets": shown,
            "requests": requests,
            "team": team,
        }))
    }
    .await;
    match out {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            eprintln!("[budgets] {e}");
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Something went wrong · try again",
            )
        }
    }
}

/// POST /api/budgets
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let b = if b.is_object() { b } else { json!({}) };
    let db = &api.db;
    let co = &m.company_id;
    let admin = is_admin(&m);
    let only = || {
        error(
            StatusCode::FORBIDDEN,
            "Only owners and admins manage budgets",
        )
    };
    let s = |k: &str| js::string(&b[k]);
    let action = b["action"].as_str().unwrap_or("");
    let r: gtm_areas::b::R<Value> = match action {
        "save" | "pause" | "delete" | "decide" | "give" if !admin => return only(),
        "save" => {
            let budget = if b["budget"].is_null() {
                json!({})
            } else {
                b["budget"].clone()
            };
            B::save_budget(db, co, &budget).await
        }
        "pause" => B::pause_budget(db, co, &s("id"), js::truthy(&b["paused"]))
            .await
            .map(|_| json!({ "ok": true })),
        "delete" => B::delete_budget(db, co, &s("id"))
            .await
            .map(|_| json!({ "ok": true })),
        "decide" => {
            let note = if b["note"].is_null() {
                String::new()
            } else {
                s("note")
            };
            match B::decide(
                db,
                co,
                &m.user.email,
                &s("id"),
                b["choice"].as_str().unwrap_or(""),
                &note,
                &api.app_url,
            )
            .await
            {
                Ok((v, mail)) => {
                    send(&api.db, co, mail);
                    Ok(v)
                }
                Err(e) => Err(e),
            }
        }
        "ask" => {
            let email = B::email_of(db, co, &m.user.id)
                .await
                .unwrap_or_else(|| m.user.email.clone());
            // The app passes the person's name as is (an empty name stays empty; the email names them then).
            let name = m.user.name.clone();
            let why = if b["why"].is_null() {
                String::new()
            } else {
                s("why")
            };
            match B::ask_for_more(
                db,
                co,
                &email,
                &name,
                &s("budget_id"),
                js::to_number(&b["amount"]),
                &why,
                &api.app_url,
            )
            .await
            {
                Ok((v, mail)) => {
                    send(&api.db, co, mail);
                    Ok(v)
                }
                Err(e) => Err(e),
            }
        }
        // An admin whose own work was stopped gives it more at once: nobody else to ask, and no email to themselves.
        "give" => {
            let email = m.user.email.clone();
            async {
                let (v, _) = B::ask_for_more(
                    db,
                    co,
                    &email,
                    &m.user.name,
                    &s("budget_id"),
                    js::to_number(&b["amount"]),
                    "",
                    &api.app_url,
                )
                .await?;
                let id = v["id"].as_str().unwrap_or("").to_owned();
                let (v, _) = B::decide(db, co, &email, &id, "give", "", &api.app_url).await?;
                Ok(v)
            }
            .await
        }
        "pay_from" => B::set_pay_from(db, co, &m.user.id, &s("area"), &s("budget_id"))
            .await
            .map(|_| json!({ "ok": true })),
        _ => return error(StatusCode::BAD_REQUEST, "Unknown action"),
    };
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => walled(e),
    }
}
