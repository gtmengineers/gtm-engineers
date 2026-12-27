//! Settings › Usage (Node `app/api/usage/{route,daily/route,history/route}.ts`): this month's spend per agent with the
//! usual cost of each action, spend by day/week/month, and every charge with who ran it and the providers tried.
//! Amounts are in cents (the credit unit) on the first two, dollars on the history.

use super::{Api, error};
use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::toolkit::js::jnum;
use gtm_auth::member::Role;
use serde_json::{Value, json};
use std::collections::HashMap;

fn oops(e: impl std::fmt::Display) -> Response {
    eprintln!("/api/usage: {e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}

fn credit_usd() -> f64 {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0.01)
}

fn r4(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

/// The usual cost of each priced action, in cents: the last 90 days' real cost per unit, or the price list's estimate.
async fn price_map(api: &Api) -> Result<serde_json::Map<String, Value>, String> {
    gtm_engine::ledger::ensure_prices(&api.db)
        .await
        .map_err(|e| e.to_string())?;
    // The usual cost: the last 90 days' real cost per unit, or the price list's estimate.
    let measured: HashMap<String, f64> = sqlx::query_as::<_, (String, Option<f64>)>(
        "select action_key, (sum(usd_cost) / nullif(sum(units), 0))::float8 from ledger where status = 'settled' and usd_cost > 0 and units > 0
           and at > now() - interval '90 days' group by action_key",
    )
    .fetch_all(&api.db)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter_map(|(k, p)| p.map(|p| (k, p)))
    .collect();
    let list: Vec<(String, f64, f64)> = sqlx::query_as(
        "select action_key, credits::float8, est_usd::float8 from price_list where active",
    )
    .fetch_all(&api.db)
    .await
    .map_err(|e| e.to_string())?;
    let mut prices = serde_json::Map::new();
    for (k, credits, est) in list {
        let p = match measured.get(&k) {
            Some(x) if *x > 0. => x * 100.,
            _ if est > 0. => est * 100.,
            _ => credits,
        };
        prices.insert(k, jnum(p));
    }
    Ok(prices)
}

/// GET /api/usage
pub async fn month(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let u = gtm_engine::ledger::usage_this_month(&api.db, &m.company_id, chrono::Utc::now())
            .await
            .map_err(|e| e.to_string())?;
        let prices = price_map(&api).await?;
        let fix = |v: &Value| match v {
            Value::Number(n) => n.as_f64().map_or(Value::Null, jnum),
            o => o.clone(),
        };
        let agents: Vec<Value> = u["agents"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|a| json!({ "agent": a["agent"], "used": fix(&a["used"]), "pct": fix(&a["pct"]) }))
            .collect();
        Ok::<_, String>(
            json!({ "used": fix(&u["usedThisMonth"]), "agents": agents, "prices": prices }),
        )
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops(e),
    }
}

/// GET /api/usage/daily?by=day|week|month
pub async fn daily(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    use chrono::{Datelike, Duration, NaiveDate};
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let unit = match q.get("by").map(String::as_str) {
        Some("week") => "week",
        Some("month") => "month",
        _ => "day",
    };
    let n: i64 = if unit == "day" { 30 } else { 12 };
    let rows: Vec<(String, f64)> = match sqlx::query_as(&format!(
        "select to_char(date_trunc('{unit}', at), 'YYYY-MM-DD'), sum(credits)::float8 from ledger
          where company_id::text = $1 and status = 'settled' and at >= date_trunc('{unit}', now()) - interval '{} {unit}' group by 1",
        n - 1
    ))
    .bind(&m.company_id)
    .fetch_all(&api.db)
    .await
    {
        Ok(r) => r,
        Err(e) => return oops(e),
    };
    let got: HashMap<String, f64> = rows.into_iter().collect();
    let today = chrono::Utc::now().date_naive();
    let start = match unit {
        "month" => today.with_day(1).unwrap_or(today),
        "week" => today - Duration::days(i64::from(today.weekday().num_days_from_monday())),
        _ => today,
    };
    let key = |i: i64| -> NaiveDate {
        let back = n - 1 - i;
        match unit {
            "day" => start - Duration::days(back),
            "week" => start - Duration::days(7 * back),
            _ => {
                let months = start.year() * 12 + start.month0() as i32 - back as i32;
                NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
                    .unwrap_or(start)
            }
        }
    };
    let days: Vec<(String, f64)> = (0..n)
        .map(|i| {
            let d = key(i).format("%Y-%m-%d").to_string();
            let c = r4(got.get(&d).copied().unwrap_or(0.));
            (d, c)
        })
        .collect();
    let max = days.iter().map(|x| x.1).fold(1., f64::max);
    let total = r4(days.iter().map(|x| x.1).sum());
    Json(json!({
        "by": unit, "numbers": true, "total": jnum(total),
        "days": days.iter().map(|(d, c)| json!({ "d": d, "pct": jnum((c / max * 100.).round()), "credits": jnum(*c) })).collect::<Vec<_>>(),
    }))
    .into_response()
}

const PAGE: i64 = 100;

fn esc(s: &str) -> String {
    if s.contains(['"', ',', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_owned()
    }
}

/// GET /api/usage/history?before=&csv=1
pub async fn history(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let admin = m.role != Role::Member;
    let before = q.get("before").cloned().unwrap_or_else(|| {
        (chrono::Utc::now() + chrono::Duration::seconds(60))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    });
    let csv = q.get("csv").is_some_and(|v| !v.is_empty());
    let limit = if csv { 5000 } else { PAGE };
    let rows: Vec<Value> = match sqlx::query_scalar(
        r#"select jsonb_build_object('id', l.id::text, 'at', to_char(l.at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'), 'agent', l.agent,
              'action_key', l.action_key, 'user_id', l.user_id, 'credits', l.credits::float8, 'status', l.status, 'note', l.note, 'provider', l.provider,
              'steps', l.steps, 'label', p.label, 'member_name', mb.name, 'member_email', mb.email)
             from ledger l
             left join price_list p on p.action_key = l.action_key
             left join members mb on mb.workspace_id = l.company_id and mb.user_id::text = l.user_id
            where l.company_id::text = $1 and l.at < $2::timestamptz and l.status not in ('refunded', 'absorbed') and (l.credits > 0 or l.note <> '')
              and ($3 or l.user_id = $4)
            order by l.at desc limit $5"#,
    )
    .bind(&m.company_id)
    .bind(&before)
    .bind(admin)
    .bind(&m.user.id)
    .bind(limit)
    .fetch_all(&api.db)
    .await
    {
        Ok(r) => r,
        Err(e) if e.as_database_error().is_some_and(|d| d.code().as_deref() == Some("22007")) => {
            return error(StatusCode::BAD_REQUEST, "Bad date");
        }
        Err(e) => return oops(e),
    };
    let names: HashMap<String, String> = gtm_areas::toolkit::TOOLS
        .iter()
        .map(|t| (format!("tools.{}", t.id), t.name.clone()))
        .collect();
    let cu = credit_usd();
    let text = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            let uid = r["user_id"].as_str().unwrap_or("");
            let who = text(&r["member_name"])
                .or_else(|| text(&r["member_email"]))
                .unwrap_or_else(|| {
                    if uid == m.user.id {
                        "You".into()
                    } else {
                        match uid {
                            "engine" => "Outbound engine",
                            "system" | "schedule" | "worker" | "" => "Schedule",
                            _ => "Someone on your team",
                        }
                        .into()
                    }
                });
            let key = r["action_key"].as_str().unwrap_or("");
            let what = names
                .get(key)
                .cloned()
                .or_else(|| text(&r["label"]))
                .unwrap_or_else(|| key.to_owned());
            let mut o = json!({
                "id": r["id"], "at": r["at"], "agent": r["agent"], "who": who, "what": what,
                "note": r["note"].as_str().unwrap_or(""), "provider": r["provider"],
            });
            if r["steps"].as_array().is_some_and(|s| !s.is_empty()) {
                o["steps"] = r["steps"].clone();
            }
            o["usd"] = jnum(r["credits"].as_f64().unwrap_or(0.) * cu);
            o["status"] = json!(if r["status"] == "reserved" {
                "running"
            } else {
                "done"
            });
            o
        })
        .collect();
    if csv {
        let mut lines = vec!["When,Who,What,Result,Provider,Providers tried,Cost (USD)".to_owned()];
        for r in &out {
            let chain = r["steps"]
                .as_array()
                .map(|s| {
                    s.iter()
                        .map(|x| {
                            let f = |k: &str| {
                                x[k].as_str()
                                    .map_or_else(|| x[k].to_string(), str::to_owned)
                            };
                            format!(
                                "{} {} {} ${:.6}",
                                f("provider"),
                                f("what"),
                                f("outcome"),
                                x["usd"].as_f64().unwrap_or(0.)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" > ")
                })
                .unwrap_or_default();
            let s = |k: &str| r[k].as_str().unwrap_or("").to_owned();
            lines.push(
                [
                    s("at"),
                    s("who"),
                    s("what"),
                    s("note"),
                    s("provider"),
                    chain,
                    format!("{:.6}", r["usd"].as_f64().unwrap_or(0.)),
                ]
                .iter()
                .map(|x| esc(x))
                .collect::<Vec<_>>()
                .join(","),
            );
        }
        return (
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"usage-history.csv\"",
                ),
            ],
            lines.join("\n"),
        )
            .into_response();
    }
    let more = if out.len() as i64 == limit {
        out.last().map(|r| r["at"].clone())
    } else {
        None
    };
    Json(json!({ "rows": out, "more": more, "admin": admin })).into_response()
}

/// balance, monthly grant, per-agent limits, alert %, spend limit.
type WalletRow = (f64, f64, Option<Value>, f64, Option<f64>);

/// GET /api/credits/me (Node `app/api/credits/me/route.ts`): what this person sees about the wallet, in cents: balance,
/// this month's spend per agent, the usual cost of each priced action (the price labels across the app read these),
/// and the agents this company hasn't switched on.
pub async fn me(State(api): State<Api>, headers: HeaderMap) -> Response {
    const LOW_CENTS: f64 = 1000.;
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let run = async {
        let f = |v: Option<f64>| v.unwrap_or(0.);
        let start = chrono::Utc::now().format("%Y-%m-01").to_string();
        let w: Option<WalletRow> = sqlx::query_as(
            "select balance_credits::float8, monthly_grant::float8, per_agent_limits, alert_at_pct::float8, spend_limit::float8 from wallets where company_id = $1::uuid",
        )
        .bind(&m.company_id)
        .fetch_optional(&api.db)
        .await
        .map_err(|e| e.to_string())?;
        let (bal, _grant, limits, alert, _spend) = w.unwrap_or((0., 0., None, 80., None));
        let q1 = |sql: &'static str| {
            let (db, c, s) = (api.db.clone(), m.company_id.clone(), start.clone());
            async move {
                sqlx::query_scalar::<_, Option<f64>>(sql)
                    .bind(c)
                    .bind(s)
                    .fetch_one(&db)
                    .await
                    .map(f)
            }
        };
        let held = q1("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'reserved' and $2::text is not null").await.map_err(|e| e.to_string())?;
        let used = q1("select coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status = 'settled' and at >= $2::text::date").await.map_err(|e| e.to_string())?;
        let granted = q1("select coalesce(sum(credits),0)::float8 from credit_grants where company_id = $1::uuid and at >= $2::text::date").await.unwrap_or(0.);
        let allowance = granted.max(bal + used).max(1.);
        let per_agent: Vec<(String, f64)> = sqlx::query_as("select agent, coalesce(sum(credits),0)::float8 from ledger where company_id = $1::uuid and status in ('reserved','settled') and at >= $2::text::date group by agent")
            .bind(&m.company_id).bind(&start).fetch_all(&api.db).await.map_err(|e| e.to_string())?;
        let limits = limits.unwrap_or(Value::Null);
        let detail: Vec<Value> = [
            "search",
            "social",
            "newsletter",
            "outbound",
            "creatives",
            "pr",
            "abm",
            "competitors",
            "workspace",
            "swipe",
            "brain",
        ]
        .iter()
        .filter_map(|a| {
            let used = per_agent.iter().find(|(x, _)| x == a).map_or(0., |x| x.1);
            let limit = limits[*a].as_f64().unwrap_or(0.);
            (used > 0. || limit > 0.).then(|| {
                let pct = (used / if limit > 0. { limit } else { allowance } * 100.)
                    .round()
                    .min(100.);
                json!({ "agent": a, "used": jnum(used), "limit": jnum(limit), "pct": jnum(pct) })
            })
        })
        .collect();
        let agents: Vec<Value> = detail
            .iter()
            .map(|a| json!({ "agent": a["agent"], "pct": a["pct"], "used": a["used"] }))
            .collect();
        let locked: Vec<&str> = [
            "search",
            "social",
            "newsletter",
            "outbound",
            "creatives",
            "webinars",
            "pr",
            "abm",
            "ads",
        ]
        .into_iter()
        // No list = every agent the app knows (lib/auth.ts ALL_AGENTS), which leaves webinars locked, as there.
        .filter(|a| match &m.agents {
            Some(on) => !on.iter().any(|x| x == a),
            None => ![
                "search",
                "social",
                "newsletter",
                "outbound",
                "creatives",
                "pr",
                "abm",
                "ads",
            ]
            .contains(a),
        })
        .collect();
        let prices = price_map(&api).await?;
        let available = (bal - held).max(0.);
        let reviewer = m
            .user
            .email
            .trim()
            .eq_ignore_ascii_case("chrome-review@example.com");
        Ok::<_, String>(json!({
            "numbers": true, "staff": m.staff, "review": reviewer, "locked": locked,
            "pctUsed": jnum((used / allowance * 100.).round().min(100.)), "alertAtPct": jnum(alert),
            "out": available <= 0., "low": available > 0. && available < LOW_CENTS,
            "balance": jnum(bal), "available": jnum(available), "used": jnum(used), "allowance": jnum(allowance),
            "agents": agents, "agentsDetail": detail, "prices": prices,
        }))
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => oops(e),
    }
}
