//! The job runner (Node `pipeline/search/jobs.ts`, `handlers.ts`, `progress.ts`): the browser asks for a job, its cost
//! is held first, the worker (task `search_job`) runs it and keeps the result in `search_jobs`, the browser polls.
//! Errors shown to customers never name a supplier.

use super::gsc::{self, AuditPage, ToolError};
use super::keywords::{self, DiscoverInput, KwMarket, OwnQuery, OwnSite};
use super::quality::{GscQuery, host_of};
use super::serp::{self, BuildOpts, CheckOpts, Market, ResearchOpts};
use super::{Ctx, Fail, Search, jre, norm, round6, s, s_or, strings};
use crate::toolkit::js;
use futures::StreamExt;
use gtm_engine::ledger::{self, Reserve};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const KINDS: &[&str] = &[
    "plan",
    "research",
    "outline",
    "draft",
    "revise",
    "page_check",
    "audit",
    "check_live",
    "serp",
    "keywords",
    "outreach",
    "import",
];
pub const RECENT_KINDS: &[&str] = &["serp", "keywords", "page_check"];
/// How many pages an audit scores when nobody said; the person picks any number, with its price.
pub const AUDIT_DEFAULT: usize = 50;
const RETRIES: i64 = 3;

/// What each job costs (price_list keys), and how many units the hold is for.
pub fn price(kind: &str, input: &Value) -> Option<(&'static str, f64)> {
    Some(match kind {
        "plan" => ("search.plan", 1.),
        "research" => ("search.brief", 1.),
        "outline" | "draft" | "revise" | "outreach" => ("search.writing", 1.),
        "page_check" => ("search.page_audit", 1.),
        "audit" => ("search.content_audit", audit_limit(input) as f64),
        "check_live" => ("search.publish_check", 1.),
        "serp" => ("search.serp_analyze", 1.),
        "keywords" => ("search.keyword_research", 1.),
        // New content › "I already have it" › a link: one page read.
        "import" => ("search.read_page", 1.),
        _ => return None,
    })
}
pub fn audit_limit(i: &Value) -> usize {
    let n = js::to_number(&i["limit"]);
    let n = if n.is_nan() || n == 0. {
        AUDIT_DEFAULT as f64
    } else {
        n
    };
    // 50,000: the most one sitemap file lists, so a typo can't ask for a hold on millions.
    n.clamp(1., 50_000.) as usize
}

fn new_id() -> String {
    let mut b = [0u8; 10];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!("sj_{}", hex::encode(b))
}

async fn open_job(
    s: &Search,
    company: &str,
    kind: &str,
    r: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("select id from search_jobs where company_id = $1 and kind = $2 and ref = $3 and status in ('queued', 'running')")
        .bind(company)
        .bind(kind)
        .bind(r)
        .fetch_optional(&s.db)
        .await
}

/// Ask for a job. An open job for the same (company, kind, ref) is reused, so two browsers don't pay twice.
pub async fn create_job(
    s: &Search,
    ctx: &Ctx,
    kind: &str,
    r: &str,
    input: &Value,
) -> Result<(String, bool), Fail> {
    if let Some(id) = open_job(s, &ctx.company, kind, r).await? {
        return Ok((id, true));
    }
    let (key, units) =
        price(kind, input).ok_or_else(|| Fail::Other(format!("Unknown job kind {kind}")))?;
    let reference = js::slice(&format!("{kind}:{r}"), 200);
    // The hold, the job and its queue entry are one commit: a failure in between used to leave a job
    // nothing would ever run (and its hold open), shown again every time the same thing was asked for.
    let mut tx = s.db.begin().await?;
    let hold = ledger::reserve_in(
        &s.db,
        &mut tx,
        Reserve {
            company: &ctx.company,
            user: &ctx.user,
            agent: "search",
            action_key: key,
            units,
            reference: &reference,
            credits: None,
            why: "",
        },
        s.credits,
    )
    .await?;
    let hold_id = hold.id.to_string();
    let id = new_id();
    let input = if input.is_null() {
        json!({})
    } else {
        input.clone()
    };
    let ins = sqlx::query("insert into search_jobs (id, company_id, user_id, kind, ref, input, hold_id) values ($1, $2, $3, $4, $5, $6, $7)")
        .bind(&id)
        .bind(&ctx.company)
        .bind(&ctx.user)
        .bind(kind)
        .bind(r)
        .bind(&input)
        .bind(&hold_id)
        .execute(&mut *tx)
        .await;
    if let Err(e) = ins {
        // Rolled back with the hold.
        drop(tx);
        if let Some(again) = open_job(s, &ctx.company, kind, r).await? {
            return Ok((again, true));
        }
        return Err(e.into());
    }
    if !s.inline {
        gtm_jobs::route::enqueue_in(&mut tx, queue_job(&id, 0)).await?;
    }
    tx.commit().await?;
    if s.inline {
        dispatch(s, &id, 0).await?;
    }
    Ok((id, false))
}

/// A job's work done here, inside another job (a chat's brief reads the top 10 as the editor does): the same price held
/// first and settled after, the same result. `Err`: what the customer is told, the hold given back.
pub async fn run_here(
    s: &Search,
    ctx: &Ctx,
    kind: &str,
    r: &str,
    input: &Value,
) -> Result<(Value, f64), String> {
    let (key, units) = price(kind, input).ok_or_else(|| format!("Unknown job kind {kind}"))?;
    let reference = js::slice(&format!("{kind}:{r}"), 200);
    let hold = ledger::reserve(
        &s.db,
        Reserve {
            company: &ctx.company,
            user: &ctx.user,
            agent: "search",
            action_key: key,
            units,
            reference: &reference,
            credits: None,
            why: "",
        },
        s.credits,
    )
    .await
    .map_err(|e| e.to_string())?
    .id
    .to_string();
    match Box::pin(handle(s, kind, input, ctx)).await {
        Ok((mut result, cost)) => {
            let st = gtm_providers::steps(&ctx.taken());
            if let Value::Object(m) = &mut result {
                let line = gtm_providers::backup_line(&st);
                m.insert(
                    "sources".into(),
                    json!({ "steps": super::to_json(&st), "line": line }),
                );
            }
            let _ = ledger::settle(&s.db, &hold, cost, None, None, None, s.credits).await;
            let steps: Vec<Value> = st.iter().map(super::to_json).collect();
            let _ = ledger::set_ledger_steps(&s.db, &hold, &steps).await;
            Ok((norm(result), cost))
        }
        Err(e) => {
            eprintln!("search {kind} {r} {}", e.message());
            let _ = ledger::refund(&s.db, &hold).await;
            Err(say(&e).1)
        }
    }
}

fn queue_job(id: &str, delay_ms: i64) -> gtm_jobs::NewJob {
    let mut job = gtm_jobs::NewJob::new("search_job", json!({ "id": id }))
        .key(format!("search:{id}"))
        .max_attempts(2);
    if delay_ms > 0 {
        job = job.run_at(chrono::Utc::now() + chrono::Duration::milliseconds(delay_ms));
    }
    job
}

/// The error a Search job ends with when nothing is left to run it.
pub const STRANDED: &str = "That didn't work this time. Try again in a few minutes.";

/// End an open job for good: failed with `error`, its hold refunded. Used when its last try ran out of time and by
/// [`reconcile`]. Returns whether it was still open.
pub async fn give_up(db: &sqlx::PgPool, id: &str, error: &str) -> Result<bool, sqlx::Error> {
    let hold: Option<Option<String>> = sqlx::query_scalar(
        "update search_jobs j set status = 'failed', error = $2, hold_id = null, updated_at = now()
           from (select id, hold_id from search_jobs where id = $1 and status in ('queued', 'running') for update) o
          where j.id = o.id returning o.hold_id",
    )
    .bind(id)
    .bind(error)
    .fetch_optional(db)
    .await?;
    let Some(hold) = hold else {
        return Ok(false);
    };
    if let Some(h) = hold {
        let _ = ledger::refund(db, &h).await;
    }
    Ok(true)
}

/// #3: an open Search job (queued or running) with no queue entry left that could run it — its entry used
/// up its tries (each timed out), or was never added — ends as failed with its hold refunded, so asking again starts
/// fresh instead of returning the stranded job forever. Not for QUEUE_MODE=inline (no entries) or while Node still
/// owns the task (its entries are in its own queue).
pub async fn reconcile(db: &sqlx::PgPool) -> Result<u64, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar(
        "select j.id from search_jobs j
          where j.status in ('queued', 'running') and j.updated_at < now() - interval '2 minutes'
            and not exists (select 1 from pipeline.job_queue q
                             where q.task = 'search_job' and q.payload->>'id' = j.id
                               and (q.attempts < q.max_attempts or q.locked_at is not null))
            and not exists (select 1 from pipeline.task_owner o where o.task = 'search_job' and o.owner = 'node')
          limit 200",
    )
    .fetch_all(db)
    .await?;
    let mut n = 0;
    for id in ids {
        if give_up(db, &id, STRANDED).await? {
            eprintln!("search job {id}: nothing left to run it; failed and its hold refunded");
            n += 1;
        }
    }
    Ok(n)
}

/// Run on the worker, or in this process (QUEUE_MODE=inline, local dev and tests).
pub async fn dispatch(s: &Search, id: &str, delay_ms: i64) -> Result<(), Fail> {
    if s.inline {
        let (s, id) = (s.clone(), id.to_owned());
        tokio::spawn(gtm_engine::spend::carry(async move {
            if delay_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms as u64)).await;
            }
            run_job(&s, &id).await;
        }));
        return Ok(());
    }
    gtm_jobs::route::enqueue(&s.db, queue_job(id, delay_ms), false).await?;
    Ok(())
}

static WRITER_WORDS: LazyLock<regex::Regex> =
    LazyLock::new(|| jre(r"signed out|not connected", "i"));
static WRITER_WHO: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"claude|chatgpt|writer", "i"));
static LIVE_DATA: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"live data isn't connected", "i"));
static SEARCH_CONSOLE: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"search console", "i"));
// Only when Search Console itself is what's missing: network errors ("connect ETIMEDOUT", "connection reset") aren't.
static CONNECT: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"not connected|no connection|connect\b|reconnect|access",
        "i",
    )
});
const WAITING_AI: &str = "Waiting for your Claude or ChatGPT · reconnect it to carry on";
/// Customer-safe wording for what went wrong: (status, error).
pub fn say(e: &Fail) -> (&'static str, String) {
    match e {
        Fail::Data { message, .. } | Fail::NotScored { message, .. } if !message.is_empty() => {
            ("failed", message.clone())
        }
        Fail::Tool(t) if !t.message.is_empty() => ("failed", t.message.clone()),
        Fail::Busy(_) => (
            "failed",
            "Keyword data is still busy after a few tries. Your last plan stays; try again later."
                .into(),
        ),
        Fail::WriterOff(_) => ("waiting_ai", WAITING_AI.into()),
        other => {
            let msg = other.message();
            if WRITER_WORDS.is_match(&msg) && WRITER_WHO.is_match(&msg) {
                ("waiting_ai", WAITING_AI.into())
            } else if LIVE_DATA.is_match(&msg) {
                ("failed", "Live search data isn't connected yet".into())
            } else if SEARCH_CONSOLE.is_match(&msg) && CONNECT.is_match(&msg) {
                ("failed", "Connect Search Console first".into())
            } else {
                (
                    "failed",
                    "That didn't work this time. Try again in a few minutes.".into(),
                )
            }
        }
    }
}

/// Run one job: the handler, the charge settled with the providers it took, the result kept.
pub fn run_job<'a>(
    s: &'a Search,
    id: &'a str,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
    Box::pin(run_job_inner(s, id))
}
async fn run_job_inner(s: &Search, id: &str) {
    let row: Option<(String, String, String, Value, Option<String>)> = sqlx::query_as(
        "update search_jobs set status = 'running', updated_at = now() where id = $1 and status in ('queued', 'running')
         returning company_id, user_id, kind, input, hold_id",
    )
    .bind(id)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten();
    let Some((company, user, kind, input, hold)) = row else {
        return;
    };
    let ctx = Ctx::new(&company, &user);
    // Its hold was made when it was asked for (maybe before a restart): its paid requests are part of it, for its job.
    if let Some(h) = &hold {
        gtm_engine::spend::resume(&company, h);
    }
    match handle(s, &kind, &input, &ctx).await {
        Ok((result, cost)) => {
            let attempts = ctx.taken();
            let st = gtm_providers::steps(&attempts);
            let line = gtm_providers::backup_line(&st);
            let result = match result {
                Value::Object(mut m) => {
                    m.insert(
                        "sources".into(),
                        json!({ "steps": super::to_json(&st), "line": line }),
                    );
                    Value::Object(m)
                }
                other => other,
            };
            if let Some(h) = &hold {
                let _ = ledger::settle(&s.db, h, cost, None, None, None, s.credits).await;
                let steps: Vec<Value> = st.iter().map(super::to_json).collect();
                let _ = ledger::set_ledger_steps(&s.db, h, &steps).await;
            }
            let _ = sqlx::query("update search_jobs set status = 'done', result = $2, cost_usd = $3, error = null, updated_at = now() where id = $1")
                .bind(id)
                .bind(norm(result))
                .bind(cost)
                .execute(&s.db)
                .await;
        }
        Err(e) => {
            let tries = js::to_number(&input["_tries"]);
            let tries = if tries.is_nan() { 0 } else { tries as i64 };
            if matches!(e, Fail::Busy(_)) && tries < RETRIES {
                let at = chrono::Utc::now() + chrono::Duration::milliseconds(s.retry_ms);
                eprintln!(
                    "search job waiting for keyword data {kind} {id} try {} of {RETRIES} at {}",
                    tries + 1,
                    at.to_rfc3339()
                );
                let _ = sqlx::query("update search_jobs set status = 'queued', input = jsonb_set(input, '{_tries}', to_jsonb($2::int)), error = $3, updated_at = now() where id = $1")
                    .bind(id)
                    .bind((tries + 1) as i32)
                    .bind(format!("Keyword data is busy; trying again at {} UTC", at.format("%H:%M")))
                    .execute(&s.db)
                    .await;
                let _ = dispatch(s, id, s.retry_ms).await;
                return;
            }
            eprintln!("search job failed {kind} {id} {}", e.message());
            let (status, error) = say(&e);
            if let Some(h) = &hold {
                let _ = ledger::refund(&s.db, h).await;
            }
            let _ = sqlx::query("update search_jobs set status = $2, error = $3, hold_id = null, updated_at = now() where id = $1")
                .bind(id)
                .bind(status)
                .bind(error)
                .execute(&s.db)
                .await;
        }
    }
}

/// The browser's poll: only this company's jobs, and only what the screens need.
pub async fn get_jobs(
    s: &Search,
    company: &str,
    ids: &[String],
) -> Result<Vec<Value>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<String> = ids.iter().take(50).cloned().collect();
    type JobRow = (
        String,
        String,
        String,
        String,
        Option<Value>,
        Option<String>,
        Option<f64>,
    );
    let rows: Vec<JobRow> =
        sqlx::query_as("select id, kind, ref, status, result, error, cost_usd::float8 from search_jobs where company_id = $1 and id = any($2::text[])")
            .bind(company)
            .bind(&ids)
            .fetch_all(&s.db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, kind, r, status, result, error, cost)| {
            let mut m = Map::new();
            m.insert("id".into(), json!(id));
            m.insert("kind".into(), json!(kind));
            m.insert("ref".into(), json!(r));
            m.insert("status".into(), json!(status));
            if status == "done" {
                m.insert("result".into(), result.unwrap_or(Value::Null));
            }
            if let Some(e) = error {
                m.insert("error".into(), json!(e));
            }
            // What a finished run really cost: the page's History says it.
            if status == "done"
                && let Some(c) = cost
            {
                m.insert("costUsd".into(), json!(c));
            }
            Value::Object(m)
        })
        .collect())
}

/// A timestamp column as JavaScript's `toISOString()`.
pub fn iso_sql(col: &str) -> String {
    format!(r#"to_char({col} at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')"#)
}
/// The Tools screens' saved runs: per ref, the latest job and the latest finished one, newest first.
pub async fn recent_jobs(
    s: &Search,
    company: &str,
    kind: &str,
    limit: usize,
) -> Result<Vec<Value>, sqlx::Error> {
    let sql = format!(
        "select id, ref, status, input, error, {}, {}, (result->'check'->>'score')::float8 from search_jobs
          where company_id = $1 and kind = $2 and ($3 = '' or ref like $3 || '%') order by created_at desc limit 300",
        iso_sql("created_at"),
        iso_sql("updated_at")
    );
    type R = (
        String,
        String,
        String,
        Value,
        Option<String>,
        String,
        String,
        Option<f64>,
    );
    let rows: Vec<R> = sqlx::query_as(&sql)
        .bind(company)
        .bind(kind)
        .bind(if kind == "page_check" { "check:" } else { "" })
        .fetch_all(&s.db)
        .await?;
    let mut order: Vec<String> = vec![];
    let mut by: HashMap<String, Map<String, Value>> = HashMap::new();
    for (id, r, status, input, error, created, updated, score) in rows {
        if !by.contains_key(&r) {
            if by.len() >= limit {
                continue;
            }
            let mut inp = Map::new();
            for k in ["keyword", "seed", "url"] {
                if let Some(v) = input.get(k) {
                    inp.insert(k.into(), v.clone());
                }
            }
            let mut run = Map::new();
            run.insert("id".into(), json!(id));
            run.insert("ref".into(), json!(r));
            run.insert("status".into(), json!(status));
            run.insert("input".into(), Value::Object(inp));
            if let Some(e) = error.as_ref().filter(|e| !e.is_empty()) {
                run.insert("error".into(), json!(e));
            }
            run.insert("startedAt".into(), json!(created));
            run.insert("finishedAt".into(), json!(updated));
            order.push(r.clone());
            by.insert(r.clone(), run);
        }
        let run = by.get_mut(&r).expect("run");
        if !run.contains_key("doneId") && status == "done" {
            run.insert("doneId".into(), json!(id));
            run.insert("doneAt".into(), json!(updated));
            if let Some(sc) = score {
                run.insert("score".into(), json!(sc));
            }
        }
    }
    Ok(order
        .into_iter()
        .filter_map(|r| by.remove(&r))
        .map(|m| norm(Value::Object(m)))
        .collect())
}

// ---- progress: step-by-step for long runs ---------------------------------------------------------------------------
pub async fn start_progress(s: &Search, company: &str, kind: &str, labels: &[&str]) {
    let steps: Vec<Value> = labels
        .iter()
        .map(|l| json!({ "label": l, "done": false }))
        .collect();
    let _ = sqlx::query(
        "insert into run_progress (company_id, kind, steps, status, started_at, finished_at) values ($1, $2, $3, 'running', now(), null)
         on conflict (company_id, kind) do update set steps = excluded.steps, status = 'running', started_at = now(), finished_at = null",
    )
    .bind(company)
    .bind(kind)
    .bind(json!(steps))
    .execute(&s.db)
    .await;
}
pub async fn step_done(s: &Search, company: &str, kind: &str, i: usize) {
    let _ = sqlx::query("update run_progress set steps = jsonb_set(steps, $3::text[], 'true'::jsonb) where company_id = $1 and kind = $2")
        .bind(company)
        .bind(kind)
        .bind(vec![i.to_string(), "done".to_owned()])
        .execute(&s.db)
        .await;
}
pub async fn end_progress(s: &Search, company: &str, kind: &str, status: &str) {
    let _ = sqlx::query("update run_progress set status = $3, finished_at = now() where company_id = $1 and kind = $2")
        .bind(company)
        .bind(kind)
        .bind(status)
        .execute(&s.db)
        .await;
}
pub async fn get_progress(s: &Search, company: &str) -> Result<Value, sqlx::Error> {
    let sql = format!(
        "select kind, steps, status, {}, case when finished_at is null then null else {} end from run_progress where company_id = $1",
        iso_sql("started_at"),
        iso_sql("finished_at")
    );
    let rows: Vec<(String, Value, String, String, Option<String>)> =
        sqlx::query_as(&sql).bind(company).fetch_all(&s.db).await?;
    Ok(Value::Object(
        rows.into_iter()
            .map(|(k, steps, status, st, fin)| (k.clone(), json!({ "kind": k, "steps": steps, "status": status, "started_at": st, "finished_at": fin })))
            .collect(),
    ))
}

// ---- handlers -------------------------------------------------------------------------------------------------------
/// The market a job names, else the company's own (its profile). One we don't know is said, not swapped.
pub async fn market_in(s: &Search, ctx: &Ctx, m: &Value) -> Result<Market, Fail> {
    let p = crate::market::asked(&s.db, &ctx.company, m)
        .await
        .map_err(|e| Fail::data(&e, 0.))?;
    Ok(Market::new(p.name, p.lang))
}
async fn kw_market(s: &Search, ctx: &Ctx, m: &Value) -> Result<KwMarket, Fail> {
    let x = market_in(s, ctx, m).await?;
    Ok(KwMarket {
        country: x.country,
        language: x.language,
    })
}
fn basis(n: &Value) -> usize {
    match n.as_f64() {
        Some(3.) => 3,
        Some(5.) => 5,
        _ => 10,
    }
}

async fn handle(s: &Search, kind: &str, i: &Value, ctx: &Ctx) -> Result<(Value, f64), Fail> {
    match kind {
        "plan" => {
            let site = s_or(&i["site"], "");
            let mut markets = vec![];
            for m in i["markets"].as_array().into_iter().flatten() {
                markets.push(kw_market(s, ctx, m).await?);
            }
            let own = own_site(s, &ctx.company, &site, chrono::Utc::now()).await;
            let input = DiscoverInput {
                site,
                company: s_or(&i["company"], ""),
                offerings: strings(&i["offerings"]),
                buyers: s_or(&i["buyers"], ""),
                competitors: strings(&i["competitors"]),
                market: kw_market(s, ctx, &i["market"]).await?,
                rules: strings(&i["rules"]),
                own: Some(own),
                pitch: s_or(&i["pitch"], ""),
                markets,
            };
            let r = keywords::discover(s, &input, ctx).await?;
            Ok((
                json!({ "candidates": r.candidates, "topics": r.topics }),
                r.cost_usd,
            ))
        }
        "research" => {
            let o = BuildOpts {
                research: ResearchOpts {
                    basis_top: Some(basis(&i["basisTop"])),
                    excluded: strings(&i["excluded"]),
                    drop: vec![],
                },
                company: Some(s_or(&i["company"], "")),
                offerings: strings(&i["offerings"]),
                vet: None,
                vetted: i["vetted"] == json!(true),
                // Once a meaning was picked the search is spelled out, so there's nothing left to ask.
                about: Some(if js::truthy(&i["meaningPicked"]) {
                    String::new()
                } else {
                    js::slice(&s_or(&i["about"], ""), 4000)
                }),
            };
            let (r, cost) = serp::build_research(
                s,
                &super::s(&i["keyword"]),
                &market_in(s, ctx, &i["market"]).await?,
                &s_or(&i["site"], ""),
                ctx,
                &o,
            )
            .await?;
            Ok((json!({ "research": super::to_json(&r) }), cost))
        }
        "page_check" => {
            let o = CheckOpts {
                company: Some(s_or(&i["company"], "")),
                offerings: strings(&i["offerings"]),
                queries: vec![],
                vet: None,
            };
            let (check, cost) = serp::check_page(
                s,
                &super::s(&i["url"]),
                &super::s(&i["keyword"]),
                &market_in(s, ctx, &i["market"]).await?,
                &s_or(&i["site"], ""),
                ctx,
                &o,
            )
            .await?;
            Ok((json!({ "check": check }), cost))
        }
        "serp" => {
            let kw = js::trim(&s_or(&i["keyword"], "")).to_lowercase();
            serp::serp_overview(
                s,
                &kw,
                &market_in(s, ctx, &i["market"]).await?,
                ctx,
                &s_or(&i["site"], ""),
            )
            .await
        }
        "keywords" => {
            let seed = js::trim(&s_or(&i["seed"], "")).to_lowercase();
            let r =
                keywords::lookup(s, &seed, &kw_market(s, ctx, &i["market"]).await?, ctx).await?;
            let cost = r["costUsd"].as_f64().unwrap_or(0.);
            let clusters = r["clusters"].as_array().cloned().unwrap_or_default();
            if cost == 0.
                && !clusters
                    .iter()
                    .any(|c| c["volume"].as_f64().unwrap_or(0.) > 0.)
            {
                return Err(Fail::data(
                    "We couldn't get keyword data for this topic. Try again in a few minutes.",
                    0.,
                ));
            }
            let clusters: Vec<Value> = clusters
                .into_iter()
                .map(|mut c| {
                    c["candidate"] = lookup_to_candidate(&c);
                    c
                })
                .collect();
            Ok((json!({ "seed": r["seed"], "clusters": clusters }), cost))
        }
        "check_live" => {
            let url = super::s(&i["url"]);
            let r = check_live(s, &url, &s_or(&i["site"], ""), &s_or(&i["title"], ""), ctx).await;
            // Live: the first look at what Google reads becomes the page's baseline for the weekly published-pages check.
            if r.ok
                && let Err(e) =
                    super::page_check::check_page(s, &ctx.company, &url, i["pageId"].as_str()).await
            {
                eprintln!("page check {e}");
            }
            let mut out = json!({ "ok": r.ok });
            if let Some(reason) = r.reason {
                out["reason"] = json!(reason);
            }
            out["url"] = json!(url);
            Ok((out, r.cost))
        }
        "audit" => content_audit(s, i, ctx).await,
        // New content › "I already have it" › a link: one page read, nothing written.
        "import" => {
            let url = s_or(&i["url"], "");
            let (text, title, description, cost) = serp::read_article(s, &url, ctx).await?;
            let mut out = json!({ "text": text });
            if let Some(t) = title {
                out["title"] = json!(t);
            }
            if let Some(d) = description {
                out["description"] = json!(d);
            }
            out["url"] = json!(url);
            Ok((out, cost))
        }
        // Writing runs on the company's AI: no cost of ours (Node handlers.ts).
        "outline" | "draft" | "revise" | "outreach" => {
            let k = crate::write::knowledge::knowledge_for(&s.db, &ctx.company, "search").await;
            // Written in the company's "Write in" language (its market's unless someone picked another).
            let mut i = i.clone();
            if let Ok((l, _, _)) = crate::b::write_in::get(&s.db, &ctx.company).await
                && i["context"].is_object()
            {
                i["context"]["writeIn"] = json!(l);
            }
            let i = &i;
            let r = match kind {
                "outline" => super::write::outline(s, &k, i).await?,
                "draft" => super::write::draft(s, &k, i).await?,
                "revise" => super::write::revise(s, &k, i).await?,
                _ => super::write::outreach(s, &k, i).await?,
            };
            Ok((r, 0.))
        }
        other => Err(Fail::Other(format!("No handler for {other}"))),
    }
}

/// A lookup cluster as a plan candidate, for "Write" on the keyword tool.
pub fn lookup_to_candidate(c: &Value) -> Value {
    let related: Vec<Value> = c["related"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| r["keyword"].clone())
        .collect();
    json!({
        "id": c["id"], "keyword": c["keyword"], "related": related, "volume": c["volume"], "tp": c["tp"], "kd": c["kd"], "bp": 2,
        "bpWhy": keywords::BP_WHY[2], "contentType": c["contentType"], "level": 3, "action": "new", "aiOverview": c["aiOverview"],
        "why": "You added this.", "section": "new", "ticked": true, "mine": true,
    })
}

/// The site's own searches (Search Console, last 3 months, per query) and its sitemap pages. Free reads.
pub async fn own_site(
    s: &Search,
    company: &str,
    domain: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> OwnSite {
    let mut property: Option<String> = None;
    let mut queries: Vec<OwnQuery> = vec![];
    if let Ok(Some(site)) = gsc::property_for(s, company, domain).await {
        property = Some(site.site_url.clone());
        let end = gsc::last_day(now);
        let start = end - chrono::Duration::days(89);
        if let Ok(rows) = gsc::query(
            s,
            company,
            &site.site_url,
            start,
            end,
            &["query", "page"],
            5000,
            &[],
            false,
        )
        .await
        {
            for (q, rs) in gsc::by_key(&rows, 0) {
                if q.is_empty() {
                    continue;
                }
                let impressions: f64 = rs.iter().map(|r| r.impressions).sum();
                let clicks: f64 = rs.iter().map(|r| r.clicks).sum();
                let position = if impressions != 0. {
                    rs.iter().map(|r| r.position * r.impressions).sum::<f64>() / impressions
                } else {
                    0.
                };
                let mut sorted = rs.clone();
                sorted.sort_by(|a, b| {
                    b.clicks
                        .partial_cmp(&a.clicks)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(
                            b.impressions
                                .partial_cmp(&a.impressions)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                });
                queries.push(OwnQuery {
                    query: q,
                    clicks,
                    impressions,
                    position,
                    url: sorted[0].keys.get(1).cloned().unwrap_or_default(),
                });
            }
        }
    }
    let map = super::sitemap::site_pages_plus(s, company, domain, property.as_deref(), false).await;
    OwnSite {
        queries,
        pages: map.urls,
    }
}

// ---- live check -----------------------------------------------------------------------------------------------------
pub struct LiveCheck {
    pub ok: bool,
    pub reason: Option<String>,
    pub title: Option<String>,
    pub cost: f64,
}
static NOT_WORD: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"[^\p{L}\p{N} ]+").expect("re"));
static WS: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s+", ""));
fn tnorm(x: &str) -> String {
    let x = x.to_lowercase().replace("&amp;", "&");
    let x = NOT_WORD.replace_all(&x, " ");
    js::trim(&WS.replace_all(&x, " ")).to_owned()
}
/// Titles match when one contains the other, or most of the expected words are there.
pub fn title_matches(got: &str, want: &str) -> bool {
    let (a, b) = (tnorm(got), tnorm(want));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a.contains(&b) || b.contains(&a) {
        return true;
    }
    let words: Vec<&str> = b.split(' ').filter(|w| super::text::jlen(w) > 2).collect();
    if words.is_empty() {
        return false;
    }
    let have: HashSet<&str> = a.split(' ').collect();
    words.iter().filter(|w| have.contains(*w)).count() as f64 / words.len() as f64 >= 0.7
}
/// Title, final URL and text from whichever reader answered.
pub fn read_live_page(body: &Value) -> Option<(String, String, String)> {
    let p = &body["output"]["pages"][0];
    if p.is_null() {
        return None;
    }
    let meta = if !p["metadata"].is_null() {
        &p["metadata"]
    } else {
        &p["meta"]
    };
    let pick = |vs: &[&Value]| vs.iter().find(|v| !v.is_null()).map(|v| js::string(v));
    let text =
        pick(&[&p["markdown"], &p["content"], &p["text"], &p["raw_content"]]).unwrap_or_default();
    static H1: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"^#\s+(.+)$", "m"));
    let heading = H1.captures(&text).map(|c| c[1].to_owned());
    let title = pick(&[
        &p["title"],
        &meta["title"],
        &meta["ogTitle"],
        &meta["og:title"],
    ])
    .or(heading)
    .unwrap_or_default();
    let url =
        pick(&[&p["url"], &meta["sourceURL"], &meta["url"], &p["final_url"]]).unwrap_or_default();
    Some((js::trim(&title).to_owned(), url, text))
}
/// Is the page live on the customer's site with the title we expect?
pub async fn check_live(s: &Search, url: &str, site: &str, expect: &str, ctx: &Ctx) -> LiveCheck {
    let want = host_of(site);
    let no = |reason: String, title: Option<String>, cost: f64| LiveCheck {
        ok: false,
        reason: Some(reason),
        title,
        cost,
    };
    if want.is_empty() || host_of(url) != want {
        return no(
            format!(
                "That link isn't on {}",
                if want.is_empty() { "your site" } else { &want }
            ),
            None,
            0.,
        );
    }
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).expect("the system random number source failed");
    let key = format!("{}:live:{}", ctx.company, hex::encode(b));
    let r = match s
        .call(
            ctx,
            "treg.web.extract",
            &json!({ "url": url }),
            false,
            &key,
            Some(0.003),
        )
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return no(
                "Couldn't read the page right now. Try again in a minute".into(),
                None,
                0.,
            );
        }
    };
    let page = if r.status < 400 && !r.treg_error {
        read_live_page(&r.body)
    } else {
        None
    };
    let Some((title, purl, text)) = page else {
        return no(
            "Couldn't read the page yet. If you just published it, try again in a few minutes"
                .into(),
            None,
            r.cost_usd,
        );
    };
    if !purl.is_empty() && host_of(&purl) != want {
        return no(
            format!("The link sends visitors to {}", host_of(&purl)),
            Some(title),
            r.cost_usd,
        );
    }
    if !title_matches(&title, expect) {
        static MISSING: LazyLock<regex::Regex> =
            LazyLock::new(|| jre(r"\b404\b|page not found|can.t be found|doesn.t exist", "i"));
        let missing = MISSING.is_match(&format!("{title}\n{}", js::slice(&text, 400)));
        let reason = if missing {
            "The page shows as not found".to_owned()
        } else if !title.is_empty() {
            format!("The page title is \"{}\"", js::slice(&title, 90))
        } else {
            "The page has no title yet".to_owned()
        };
        return no(reason, Some(title), r.cost_usd);
    }
    LiveCheck {
        ok: true,
        reason: None,
        title: Some(title),
        cost: r.cost_usd,
    }
}

// ---- the content audit ----------------------------------------------------------------------------------------------
fn title_of(path: &str) -> String {
    if path == "/" || path.is_empty() {
        return "Home page".into();
    }
    let p = path.trim_end_matches('/');
    let last = super::sitemap::percent_decode(p.rsplit('/').next().unwrap_or(""));
    static EXT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)\.[a-z]+$").expect("re"));
    static DASH: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[-_]+").expect("re"));
    let last = DASH.replace_all(&EXT.replace(&last, ""), " ").into_owned();
    let last = js::trim(&last);
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => path.into(),
    }
}
/// Search Console pages ∪ sitemap pages, one row per page, in audit order.
pub fn audit_pages(gsc: Vec<AuditPage>, sitemap: &[String]) -> Vec<AuditPage> {
    let mut seen: HashSet<String> = gsc
        .iter()
        .map(|p| super::sitemap::page_key(&p.url))
        .collect();
    let has = |p: &AuditPage| p.impressions > 0. || p.clicks > 0.;
    let mut with_data: Vec<AuditPage> = gsc.iter().filter(|p| has(p)).cloned().collect();
    with_data.sort_by(|a, b| {
        b.clicks
            .partial_cmp(&a.clicks)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.impressions
                    .partial_cmp(&a.impressions)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    let mut rest: Vec<AuditPage> = gsc.into_iter().filter(|p| !has(p)).collect();
    for u in sitemap {
        let k = super::sitemap::page_key(u);
        if !seen.insert(k) {
            continue;
        }
        rest.push(AuditPage {
            url: u.clone(),
            path: gsc::path_of(u),
            clicks: 0.,
            impressions: 0.,
            ctr: 0.,
            position: None,
            top_query: None,
            top_query_clicks: 0.,
            top_query_impressions: 0.,
            queries: None,
        });
    }
    with_data.extend(rest);
    with_data
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditTarget {
    pub keyword: String,
    pub url: Option<String>,
    pub stage: Option<String>,
    pub volume: f64,
    pub position: Option<f64>,
}
impl AuditTarget {
    pub fn from_json(v: &Value) -> Self {
        AuditTarget {
            keyword: s(&v["keyword"]),
            url: v["url"]
                .as_str()
                .filter(|u| !u.is_empty())
                .map(str::to_owned),
            stage: v["stage"].as_str().map(str::to_owned),
            volume: v["volume"].as_f64().unwrap_or(0.),
            position: v["position"].as_f64(),
        }
    }
}
const SLUG_SKIP: &[&str] = &[
    "solution",
    "solutions",
    "service",
    "services",
    "html",
    "htm",
    "php",
    "page",
    "pages",
    "article",
    "articles",
    "blog",
    "case",
    "studies",
    "study",
    "index",
    "en",
    "us",
    "the",
    "and",
    "for",
];
/// A plan keyword for an audited page: the idea whose page is this one, else the closest by the address's words.
pub fn target_for<'a>(path: &str, targets: &'a [AuditTarget]) -> Option<&'a AuditTarget> {
    let rank = |t: &AuditTarget| {
        (match t.stage.as_deref() {
            Some("buy") => 3.,
            Some("compare") => 2.,
            _ => 1.,
        }) * 1e7
            + t.volume
    };
    static HTML: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)\.html?$").expect("re"));
    let n = |u: &str| HTML.replace(u.trim_end_matches('/'), "").into_owned();
    let best = |xs: Vec<&'a AuditTarget>| {
        let mut best: Option<&'a AuditTarget> = None;
        for x in xs {
            if best.is_none_or(|b| rank(x) > rank(b)) {
                best = Some(x);
            }
        }
        best
    };
    if let Some(e) = best(
        targets
            .iter()
            .filter(|t| t.url.as_deref().is_some_and(|u| n(u) == n(path)))
            .collect(),
    ) {
        return Some(e);
    }
    static EXT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\.[a-z]+$").expect("re"));
    static SPLIT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[^a-z0-9]+").expect("re"));
    let p = super::sitemap::percent_decode(path).to_lowercase();
    let p = EXT.replace(&p, "");
    let slug: Vec<&str> = SPLIT
        .split(&p)
        .filter(|w| w.len() > 1 && !SLUG_SKIP.contains(w))
        .collect();
    if slug.is_empty() || slug.len() > 4 {
        return None;
    }
    let fits = |k: &str| {
        let lk = k.to_lowercase();
        let ws: Vec<&str> = SPLIT.split(&lk).collect();
        slug.iter().all(|s| {
            ws.iter().any(|w| {
                w == s || (s.len() >= 4 && w.starts_with(s)) || (w.len() >= 4 && s.starts_with(w))
            })
        })
    };
    best(targets.iter().filter(|t| fits(&t.keyword)).collect())
}

enum AuditOut {
    Page(Value, f64),
    Skip(f64),
}
struct AuditArgs<'a> {
    m: &'a Market,
    company: &'a str,
    offerings: &'a [String],
    targets: &'a [AuditTarget],
    domain: &'a str,
}
const AI_VET_PAGES: usize = 10;
async fn audit_one(
    s: &Search,
    ctx: &Ctx,
    a: &AuditArgs<'_>,
    g: AuditPage,
    idx: usize,
) -> Result<(usize, AuditOut), Fail> {
    let (m, company, offerings, targets, domain) =
        (a.m, a.company, a.offerings, a.targets, a.domain);
    let target = target_for(&g.path, targets);
    let queries = g.queries.clone().unwrap_or_else(|| match &g.top_query {
        Some(q) => vec![GscQuery {
            query: q.clone(),
            clicks: g.top_query_clicks,
            impressions: g.top_query_impressions,
        }],
        None => vec![],
    });
    let o = CheckOpts {
        company: Some(company.to_owned()),
        offerings: offerings.to_vec(),
        queries,
        vet: Some(idx < AI_VET_PAGES),
    };
    let r = match serp::check_page(
        s,
        &g.url,
        target.map_or("", |t| t.keyword.as_str()),
        m,
        domain,
        ctx,
        &o,
    )
    .await
    {
        Ok((c, cost)) => {
            let kw = super::s(&c["keyword"]);
            let q = g
                .queries
                .as_ref()
                .and_then(|qs| {
                    qs.iter()
                        .find(|x| x.query.to_lowercase() == kw)
                        .map(|x| x.impressions)
                })
                .or_else(|| {
                    (g.top_query.as_ref().map(|t| t.to_lowercase()) == Some(kw.clone()))
                        .then_some(g.top_query_impressions)
                });
            let same = target.filter(|t| t.keyword == kw);
            let volume = match q {
                Some(v) if v != 0. => v,
                _ => same.map_or(0., |t| t.volume),
            };
            let position = match g.position {
                Some(p) => json!(p),
                None => same
                    .and_then(|t| t.position)
                    .map_or(Value::Null, |p| json!(p)),
            };
            let missing: Vec<Value> = c["terms"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|t| t["action"] == "add")
                .map(|t| json!({ "term": t["term"], "used": t["used"], "min": t["min"], "max": t["max"] }))
                .collect();
            Ok(AuditOut::Page(
                json!({
                    "url": g.path, "title": title_of(&g.path), "keyword": kw, "volume": volume, "basis": c["basis"],
                    "position": position, "clicks": g.clicks, "impressions": g.impressions,
                    "words": c["words"]["body"], "wordRange": c["wordRange"], "headings": c["structure"]["h2"], "headingRange": c["structure"]["h2Range"],
                    "images": c["structure"]["images"], "imageRange": c["structure"]["imageRange"],
                    "score": c["score"], "topAvg": c["topAvg"],
                    "missingTerms": missing, "linkIdeas": [], "titleLength": c["titleLength"], "metaLength": c["metaLength"], "lcp": 0, "updated": "",
                }),
                cost,
            ))
        }
        Err(Fail::NotScored { message, cost }) => Ok(AuditOut::Page(
            json!({
                "url": g.path, "title": title_of(&g.path), "keyword": "", "volume": 0, "position": g.position, "clicks": g.clicks, "impressions": g.impressions,
                "words": 0, "wordRange": [0, 0], "headings": 0, "headingRange": [0, 0], "images": 0, "imageRange": [0, 0], "score": 0, "topAvg": 0,
                "unscored": true, "basis": message, "missingTerms": [], "linkIdeas": [], "titleLength": 0, "metaLength": 0, "lcp": 0, "updated": "",
            }),
            cost,
        )),
        Err(Fail::Data { cost, .. }) => Ok(AuditOut::Skip(cost)),
        Err(e) => Err(e),
    };
    r.map(|o| (idx, o))
}
pub async fn content_audit(s: &Search, i: &Value, ctx: &Ctx) -> Result<(Value, f64), Fail> {
    let domain = s_or(&i["site"], "");
    let list = gsc::sites(s, &ctx.company).await?;
    let chosen = gsc::chosen_site(s, &ctx.company).await;
    let Some(site) = gsc::pick_site(&list, &domain, chosen.as_deref()) else {
        let h = host_of(&domain);
        return Err(Fail::Tool(ToolError::new(
            "no_access",
            format!(
                "Your Search Console doesn't include {}. Add it there, or connect the account that has it",
                if h.is_empty() { "your site" } else { &h }
            ),
        )));
    };
    let (gsc_pages, map) = futures::join!(
        gsc::pages_for_audit(s, &ctx.company, &site.site_url, chrono::Utc::now()),
        super::sitemap::site_pages_plus(s, &ctx.company, &domain, Some(&site.site_url), false),
    );
    let mut pick = audit_pages(gsc_pages?, &map.urls);
    let total = pick.len();
    pick.truncate(audit_limit(i));
    if pick.is_empty() {
        return Err(Fail::Tool(ToolError::new(
            "refused",
            "We couldn't find your pages: Search Console has none with searches yet and there's no sitemap",
        )));
    }
    let m = market_in(s, ctx, &i["market"]).await?;
    let company = s_or(&i["company"], "");
    let offerings = strings(&i["offerings"]);
    let targets: Vec<AuditTarget> = i["targets"]
        .as_array()
        .map(|a| a.iter().map(AuditTarget::from_json).collect())
        .unwrap_or_default();
    let a = AuditArgs {
        m: &m,
        company: &company,
        offerings: &offerings,
        targets: &targets,
        domain: &domain,
    };
    let futs: Vec<_> = pick
        .iter()
        .enumerate()
        .map(|(idx, g)| audit_one(s, ctx, &a, g.clone(), idx))
        .collect();
    let results: Vec<Result<(usize, AuditOut), Fail>> = futures::stream::iter(futs)
        .buffer_unordered(3)
        .collect()
        .await;
    let mut out: Vec<Option<Value>> = vec![None; pick.len()];
    let (mut cost, mut skipped) = (0., 0);
    for r in results {
        match r? {
            (idx, AuditOut::Page(v, c)) => {
                cost += c;
                out[idx] = Some(v);
            }
            (_, AuditOut::Skip(c)) => {
                cost += c;
                skipped += 1;
            }
        }
    }
    let pages: Vec<Value> = out.into_iter().flatten().collect();
    if pages.is_empty() {
        return Err(Fail::data(
            "We couldn't read any of your pages. Check the site isn't behind a login.",
            cost,
        ));
    }
    let result = json!({
        "pages": pages, "ranAt": super::sitemap::now_iso(), "skipped": skipped, "volume": "impressions",
        "total": total, "found": map.urls.len(), "sitemaps": super::to_json(&map.sitemaps),
    });
    Ok((norm(result), round6(cost)))
}
