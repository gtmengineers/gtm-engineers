//! Ask the AIs one question now (the app's `pipeline/search/probe.ts`): any question a buyer might ask, to ChatGPT,
//! Gemini, Google's AI Overview, Claude and Perplexity, and see whether the company is named, where, and what it cited.
//! Answers are kept 7 days per question and market, so asking again within the week is free and instant.
//! Credits are off in this build (no markup, no wallet), so there is no hold to take or refund.

use super::{
    Ctx, Search,
    tracking::{self, ALL_ENGINES, AiResult, CheckError, Source, host_of},
    weekly,
};
use crate::toolkit::js;
use serde_json::{Value, json};

fn qkey_of(s: &str) -> String {
    js::trim(s)
        .to_lowercase()
        .split(js::is_ws)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn iso(at: chrono::DateTime<chrono::Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn round6(n: f64) -> f64 {
    (n * 1e6).round() / 1e6
}

/// What an `ai_probes.result` holds (the app's AiResult as JSON).
fn stored(r: &AiResult) -> Value {
    let mut v = json!({
        "text": js::slice(&r.text, 20000), "brands": r.brands, "youAt": r.you_at, "cited": r.cited,
        "sources": r.sources, "named": r.named, "searches": r.searches, "costUsd": js::jnum(r.cost_usd),
    });
    if let Some((pos, url)) = &r.rank {
        let mut rank = json!({ "pos": pos.map(js::jnum) });
        if let Some(u) = url {
            rank["url"] = json!(u);
        }
        v["rank"] = rank;
    }
    v
}

fn to_answer(engine: &str, r: &Value, site: &str, cached: bool, at: &str) -> Value {
    let me = host_of(site);
    let first = me.split('.').next().unwrap_or("").to_owned();
    let brands: Vec<String> = r["brands"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js::string)
        .collect();
    let you_at = r["youAt"].as_f64();
    let rivals: Vec<&String> = brands
        .iter()
        .enumerate()
        .filter(|(i, b)| you_at != Some((*i + 1) as f64) && b.to_lowercase() != first)
        .map(|(_, b)| b)
        .collect();
    let sources: Vec<Value> = r["sources"]
        .as_array()
        .map(|a| a.iter().take(30).cloned().collect())
        .unwrap_or_default();
    json!({
        "engine": engine, "ok": true, "cached": cached, "at": at, "text": r["text"], "brands": r["brands"],
        "youAt": r["youAt"], "cited": r["cited"], "sources": sources,
        "searches": if r["searches"].is_null() { json!([]) } else { r["searches"].clone() }, "rivals": rivals,
    })
}

/// `{ recent, engines }`: questions asked in the last 7 days (newest first, one per question) and what each AI costs.
pub async fn list(s: &Search, company: &str) -> Result<Value, sqlx::Error> {
    let rows: Vec<(String, chrono::DateTime<chrono::Utc>, Vec<String>)> = sqlx::query_as(
        "select max(question) as question, max(created_at) as at, array_agg(distinct engine) as engines from ai_probes where company_id = $1 and created_at > now() - interval '7 days' group by qkey order by max(created_at) desc limit 20",
    )
    .bind(company)
    .fetch_all(&s.db)
    .await?;
    let recent: Vec<Value> = rows
        .into_iter()
        .map(|(q, at, e)| json!({ "question": q, "at": iso(at), "engines": e }))
        .collect();
    let engines: Vec<Value> = ALL_ENGINES
        .iter()
        .map(|e| json!({ "engine": e, "usd": tracking::engine_usd(e) }))
        .collect();
    Ok(json!({ "recent": recent, "engines": engines }))
}

pub enum ProbeError {
    /// The customer's words (400).
    Check(String),
    Other(String),
}
impl From<sqlx::Error> for ProbeError {
    fn from(e: sqlx::Error) -> Self {
        ProbeError::Other(e.to_string())
    }
}

/// Ask: cached answers from this week first, the rest asked now (each once more when it came back with no searches and
/// no sources). `{ question, answers (in the engines' order), usd }`.
pub async fn probe(
    s: &Search,
    ctx: &Ctx,
    question0: &str,
    engines0: &[String],
) -> Result<Value, ProbeError> {
    let squeezed = js::trim(question0)
        .split(js::is_ws)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let question = js::slice(&squeezed, 500);
    if question.encode_utf16().count() < 6 {
        return Err(ProbeError::Check(
            "Ask a full question, the way a buyer would".into(),
        ));
    }
    let mut engines: Vec<&str> = vec![];
    for e in engines0 {
        if let Some(e) = ALL_ENGINES.iter().find(|x| **x == e.as_str())
            && !engines.contains(e)
        {
            engines.push(e);
        }
    }
    if engines.is_empty() {
        return Err(ProbeError::Check("Pick at least one AI".into()));
    }
    let Some(plan) = weekly::plan_for(s, &ctx.company).await? else {
        return Err(ProbeError::Check(
            "Add your website in Search first, so we know whose name to look for".into(),
        ));
    };
    if let Some(ask) = plan.ask {
        return Err(ProbeError::Check(ask));
    }
    let qkey = qkey_of(&question);
    let fresh: Vec<(String, Value, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "select distinct on (engine) engine, result, created_at from ai_probes where company_id = $1 and qkey = $2 and market = $3 and engine = any($4) and created_at > now() - interval '7 days' order by engine, created_at desc",
    )
    .bind(&ctx.company)
    .bind(&qkey)
    .bind(&plan.market_key)
    .bind(engines.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>())
    .fetch_all(&s.db)
    .await?;
    let mut answers: Vec<(String, Value)> = fresh
        .iter()
        .map(|(e, r, at)| (e.clone(), to_answer(e, r, &plan.site, true, &iso(*at))))
        .collect();
    let todo: Vec<&str> = engines
        .iter()
        .copied()
        .filter(|e| !fresh.iter().any(|(x, ..)| x == e))
        .collect();
    let mut usd = 0.;
    if !todo.is_empty() {
        let stamp = format!("{:x}", chrono::Utc::now().timestamp_millis());
        let runs = todo.iter().map(|engine| {
            let (plan, question, stamp) = (&plan, &question, &stamp);
            async move {
                let key = format!("probe:{stamp}");
                let ask = |k: String| async move {
                    tracking::ai_check(
                        s,
                        question,
                        engine,
                        &plan.site,
                        &plan.brands,
                        &plan.market,
                        ctx,
                        Some(&k),
                    )
                    .await
                };
                let mut spent = 0.;
                let got: Result<AiResult, CheckError> = async {
                    let mut r = ask(key.clone()).await?;
                    spent += r.cost_usd;
                    if r.searches.is_empty()
                        && r.sources.is_empty()
                        && *engine != "AI Overview"
                        && let Ok(again) = ask(format!("{key}:again")).await
                    {
                        spent += again.cost_usd;
                        if !again.sources.is_empty() || !again.searches.is_empty() {
                            r = again;
                        }
                    }
                    Ok(r)
                }
                .await;
                (*engine, got, spent)
            }
        });
        for (engine, got, spent) in futures::future::join_all(runs).await {
            usd += spent;
            let answer = match got {
                Ok(r) => {
                    let keep = stored(&r);
                    let saved = sqlx::query("insert into ai_probes (company_id, question, qkey, market, engine, result, cost_usd, created_by) values ($1, $2, $3, $4, $5, $6, $7, $8)")
                        .bind(&ctx.company).bind(&question).bind(&qkey).bind(&plan.market_key).bind(engine)
                        .bind(&keep).bind(r.cost_usd).bind(&ctx.user)
                        .execute(&s.db).await;
                    match saved {
                        Ok(_) => {
                            to_answer(engine, &keep, &plan.site, false, &iso(chrono::Utc::now()))
                        }
                        Err(_) => {
                            failed(engine, &format!("Couldn't get {engine}'s answer this time"))
                        }
                    }
                }
                Err(e) => failed(engine, &e.message),
            };
            answers.push((engine.to_owned(), answer));
        }
    }
    let ordered: Vec<Value> = engines
        .iter()
        .filter_map(|e| answers.iter().find(|(x, _)| x == e).map(|(_, a)| a.clone()))
        .collect();
    Ok(json!({ "question": question, "answers": ordered, "usd": js::jnum(round6(usd)) }))
}
fn failed(engine: &str, error: &str) -> Value {
    json!({
        "engine": engine, "ok": false, "error": error, "cached": false, "at": iso(chrono::Utc::now()), "text": "",
        "brands": [], "youAt": null, "cited": false, "sources": Vec::<Source>::new(), "searches": [], "rivals": [],
    })
}
