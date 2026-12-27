//! The weekly rank tracker and AI visibility (Node `pipeline/search/weekly.ts`). Each Monday the worker runs ranks
//! (task `weekly_ranks`) then AI answers (`weekly_ai`) for every active company with a Search workspace; "Run now"
//! (`weekly_run`) runs the same for one company. Rows already written this week are skipped, so a rerun is free.

use super::jobs::iso_sql;
use super::tracking::{self, ALL_ENGINES, ENGINES, TMarket, engine_usd, host_of};
use super::{Ctx, Search, round6};
use crate::toolkit::js;
use futures::StreamExt;
use gtm_engine::ledger::{self, Reservation, Reserve};
use serde_json::{Value, json};
use std::collections::HashSet;

pub const RUNS: i32 = 3;
/// What a check that is on covers when nobody has said yes to more: the price people agreed to was for
/// up to this many. Everything is checked once they say yes to its price ([`covered`]).
pub const AGREED_KEYWORDS: usize = 100;
pub const AGREED_PROMPTS: usize = 25;
const SYSTEM_USER: &str = "system";

/// The Monday (UTC) of the week `d` falls in, as YYYY-MM-DD.
pub fn week_of(d: chrono::DateTime<chrono::Utc>) -> String {
    use chrono::Datelike;
    let day = d.date_naive();
    let back = day.weekday().num_days_from_monday() as i64;
    (day - chrono::Duration::days(back))
        .format("%Y-%m-%d")
        .to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub company_id: String,
    pub site: String,
    pub company: String,
    pub market: TMarket,
    pub market_key: String,
    /// What to ask before anything is checked: the country isn't set, or isn't one we know.
    pub ask: Option<String>,
    pub keywords: Vec<String>,
    pub prompts: Vec<(String, String)>,
    /// domain → name, the company's own site first.
    pub brands: Vec<(String, String)>,
    /// The AIs asked each week (the workspace's `aiEngines`, else ChatGPT, Gemini and AI Overview).
    pub engines: Vec<String>,
}
/// The hold for a week's AI check (Node `aiHold`): the price list's per-prompt price, scaled when the company added
/// AIs. None = the price list's own.
pub fn ai_hold(engines: &[String], prompts: usize, c: gtm_engine::ledger::Credits) -> Option<f64> {
    let same =
        engines.len() == ENGINES.len() && engines.iter().all(|e| ENGINES.contains(&e.as_str()));
    (!same).then(|| {
        c.credits_for_usd(
            engines.iter().map(|e| engine_usd(e)).sum::<f64>() * f64::from(RUNS) * prompts as f64,
        )
    })
}
/// A domain's brand name: its first label, capitalized ("pandadoc.com" → "Pandadoc").
pub fn brand_name(domain: &str) -> String {
    let h = host_of(domain);
    let l = h.split('.').next().unwrap_or(domain);
    let mut c = l.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
fn txt(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        other => js::string(other),
    }
}
/// What to track for one company, from its workspace document. None when there's no site to track.
pub fn plan_from(company_id: &str, doc: &Value) -> Option<Plan> {
    let site = host_of(&txt(&doc["context"]["site"]));
    if !doc.is_object() || site.is_empty() {
        return None;
    }
    let market = TMarket {
        country: txt(&doc["context"]["country"]),
        language: Some(txt(&doc["context"]["language"])),
        location: None,
    };
    // No country set, or one we don't know: the run says so and checks nothing (never the US by default).
    let (market_key, ask) = match tracking::market_of(&market) {
        Ok(mk) => (format!("{}-{}", mk.gl, mk.hl), None),
        Err(e) => (String::new(), Some(e)),
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut keywords: Vec<String> = vec![];
    let mut pages: Vec<&Value> = doc["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| {
            js::truthy(&p["keyword"]) && p["state"] != "proposed" && p["state"] != "stopped"
        })
        .collect();
    let order = |p: &Value| {
        let n = js::to_number(&p["order"]);
        if p["order"].is_null() || n.is_nan() {
            0.
        } else {
            n
        }
    };
    pages.sort_by(|a, b| {
        let pa = i32::from(a["state"] == "published");
        let pb = i32::from(b["state"] == "published");
        (pb - pa).cmp(&0).then(
            order(a)
                .partial_cmp(&order(b))
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    for k in pages
        .iter()
        .map(|p| js::trim(&js::string(&p["keyword"])).to_owned())
        .chain(
            doc["trackedKeywords"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| js::trim(&txt(&t["keyword"])).to_owned()),
        )
    {
        if !k.is_empty() && seen.insert(k.to_lowercase()) {
            keywords.push(k);
        }
    }
    let prompts: Vec<(String, String)> = doc["prompts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| js::truthy(&p["id"]) && !js::trim(&txt(&p["text"])).is_empty())
        .map(|p| (js::string(&p["id"]), js::trim(&txt(&p["text"])).to_owned()))
        .collect();
    let own = js::trim(&txt(&doc["context"]["company"])).to_owned();
    let mut brands: Vec<(String, String)> = vec![(
        site.clone(),
        if own.is_empty() {
            brand_name(&site)
        } else {
            own
        },
    )];
    for c in doc["competitors"].as_array().into_iter().flatten() {
        let d = host_of(&txt(&c["domain"]));
        if !d.is_empty() && c["on"] != json!(false) && d != site {
            let name = brand_name(&d);
            match brands.iter_mut().find(|b| b.0 == d) {
                Some(b) => b.1 = name,
                None => brands.push((d, name)),
            }
        }
    }
    let picked: Vec<String> = doc["aiEngines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|e| ALL_ENGINES.contains(e))
        .map(str::to_owned)
        .collect();
    Some(Plan {
        engines: if picked.is_empty() {
            ENGINES.iter().map(|e| (*e).to_owned()).collect()
        } else {
            picked
        },
        company_id: company_id.into(),
        site,
        company: brands[0].1.clone(),
        market,
        market_key,
        ask,
        keywords,
        prompts,
        brands,
    })
}

/// How many of `all` keywords (questions) a weekly check reads now. A check that's on reads up to what the company said
/// yes to (`params.agreed` on its schedule, else the old most); above that it asks once and the rest wait. One that's
/// off reads them all: its price is shown before anyone turns it on or runs it.
pub async fn covered(
    db: &sqlx::PgPool,
    company: &str,
    ranks: bool,
    all: usize,
) -> Result<usize, sqlx::Error> {
    let row: Option<(bool, Option<i64>)> = sqlx::query_as(
        "select enabled, (params->>'agreed')::int8 from schedules where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(if ranks {
        "search.rank_check"
    } else {
        "search.ai_check"
    })
    .fetch_optional(db)
    .await?;
    let old = if ranks {
        AGREED_KEYWORDS
    } else {
        AGREED_PROMPTS
    };
    Ok(match row {
        Some((true, agreed)) => all.min(agreed.map_or(old, |n| n.max(0) as usize)),
        _ => all,
    })
}

async fn companies(s: &Search, company: Option<&str>) -> Result<Vec<(String, Value)>, sqlx::Error> {
    let sql = format!(
        "select s.company_id, s.doc from company_state s join workspaces w on w.id::text = s.company_id where s.key = 'search' and not w.paused {}",
        if company.is_some() {
            "and s.company_id = $1"
        } else {
            ""
        }
    );
    let mut q = sqlx::query_as::<_, (String, Value)>(&sql);
    if let Some(c) = company {
        q = q.bind(c.to_owned());
    }
    q.fetch_all(&s.db).await
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompanyResult {
    pub company_id: String,
    pub status: &'static str,
    pub written: usize,
    pub failed: usize,
    pub credits: f64,
    pub usd: f64,
    pub error: Option<String>,
    /// Keywords (questions) not checked: they wait for a yes to their price.
    pub waiting: usize,
}
impl CompanyResult {
    fn new(c: &str, status: &'static str) -> Self {
        Self {
            company_id: c.into(),
            status,
            written: 0,
            failed: 0,
            credits: 0.,
            usd: 0.,
            error: None,
            waiting: 0,
        }
    }
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "companyId": self.company_id, "status": self.status, "written": self.written, "failed": self.failed, "credits": self.credits, "usd": self.usd });
        if let Some(e) = &self.error {
            v["error"] = json!(e);
        }
        super::norm(v)
    }
}

async fn hold(
    s: &Search,
    plan: &Plan,
    user: Option<&str>,
    key: &str,
    units: usize,
    reference: &str,
    credits: Option<f64>,
) -> Result<Reservation, gtm_engine::Error> {
    ledger::reserve(
        &s.db,
        Reserve {
            company: &plan.company_id,
            user: user.unwrap_or(SYSTEM_USER),
            agent: "search",
            action_key: key,
            units: units as f64,
            reference,
            credits,
            why: if user.is_some() { "asked" } else { "weekly" },
        },
        s.credits,
    )
    .await
}

/// One company's weekly ranks.
pub async fn run_ranks(
    s: &Search,
    plan: &Plan,
    user: Option<&str>,
    week: &str,
) -> Result<CompanyResult, gtm_engine::Error> {
    let mut r = CompanyResult::new(&plan.company_id, "nothing");
    let done: Vec<String> = sqlx::query_scalar(
        "select keyword from rank_checks where company_id = $1 and week = $2::date and market = $3",
    )
    .bind(&plan.company_id)
    .bind(week)
    .bind(&plan.market_key)
    .fetch_all(&s.db)
    .await?;
    let done: HashSet<String> = done.into_iter().map(|k| k.to_lowercase()).collect();
    let todo: Vec<&String> = plan
        .keywords
        .iter()
        .filter(|k| !done.contains(&k.to_lowercase()))
        .collect();
    if todo.is_empty() {
        return Ok(r);
    }
    let h = hold(
        s,
        plan,
        user,
        "search.rank_check",
        todo.len(),
        &format!("ranks:{week}"),
        None,
    )
    .await?;
    let ctx = Ctx::new(&plan.company_id, user.unwrap_or(SYSTEM_USER));
    let rivals: Vec<String> = plan
        .brands
        .iter()
        .map(|b| b.0.clone())
        .filter(|d| *d != plan.site)
        .collect();
    let run_key = format!("{week}:rank");
    let futs: Vec<_> = todo
        .iter()
        .map(|k| rank_one(s, plan, &ctx, &run_key, &rivals, week, k))
        .collect();
    let outs: Vec<(f64, bool, bool)> = futures::stream::iter(futs)
        .buffer_unordered(s.parallel.max(1))
        .collect()
        .await;
    for (usd, written, failed) in outs {
        r.usd += usd;
        r.written += usize::from(written);
        r.failed += usize::from(failed);
    }
    // A competitor's page newly above us would re-read that competitor (Node triggerFromRanks): not ported, so
    // nothing is said about moves here.
    let top10: i64 = sqlx::query_scalar(
        "select count(*) from rank_checks where company_id = $1 and week = $2::date and pos <= 10",
    )
    .bind(&plan.company_id)
    .bind(week)
    .fetch_one(&s.db)
    .await
    .unwrap_or(0);
    let note = format!(
        "{} keyword{} · {top10} in the top 10",
        r.written,
        if r.written == 1 { "" } else { "s" }
    );
    let share = r.written as f64 / todo.len() as f64;
    finish(s, r, &h, share, Some(&note)).await
}
async fn rank_one(
    s: &Search,
    plan: &Plan,
    ctx: &Ctx,
    run_key: &str,
    rivals: &[String],
    week: &str,
    keyword: &str,
) -> (f64, bool, bool) {
    match tracking::rank_check(
        s,
        keyword,
        &plan.site,
        &plan.market,
        ctx,
        Some(run_key),
        rivals,
    )
    .await
    {
        Ok(x) => {
            let ins = sqlx::query(
                "insert into rank_checks (company_id, week, keyword, market, pos, url, features, depth, cost_usd, above) values ($1,$2::date,$3,$4,$5,$6,$7,$8,$9,$10)
                 on conflict do nothing",
            )
            .bind(&plan.company_id)
            .bind(week)
            .bind(keyword)
            .bind(&plan.market_key)
            .bind(x.pos.map(|p| p as i32))
            .bind(&x.url)
            .bind(super::to_json(&x.features))
            .bind(x.depth as i32)
            .bind(x.cost_usd)
            .bind(super::to_json(&x.above))
            .execute(&s.db)
            .await;
            match ins {
                Ok(done) => (x.cost_usd, done.rows_affected() > 0, false),
                Err(e) => {
                    eprintln!("rank check {} {e}", plan.company_id);
                    (x.cost_usd, false, true)
                }
            }
        }
        Err(e) => {
            eprintln!("rank check {} {}", plan.company_id, e.message);
            (0., false, true)
        }
    }
}

/// One company's weekly AI answers: every prompt × assistant × run not yet in this week.
pub async fn run_ai(
    s: &Search,
    plan: &Plan,
    user: Option<&str>,
    week: &str,
) -> Result<CompanyResult, gtm_engine::Error> {
    let mut r = CompanyResult::new(&plan.company_id, "nothing");
    let have: Vec<(String, String, i32)> = sqlx::query_as(
        "select prompt_id, engine, run from ai_checks where company_id = $1 and week = $2::date",
    )
    .bind(&plan.company_id)
    .bind(week)
    .fetch_all(&s.db)
    .await?;
    let have: HashSet<String> = have
        .into_iter()
        .map(|(p, e, n)| format!("{p}|{e}|{n}"))
        .collect();
    let mut todo: Vec<(&(String, String), &str, i32)> = vec![];
    for p in &plan.prompts {
        for e in plan.engines.iter().map(String::as_str) {
            for run in 1..=RUNS {
                if !have.contains(&format!("{}|{e}|{run}", p.0)) {
                    todo.push((p, e, run));
                }
            }
        }
    }
    if todo.is_empty() {
        return Ok(r);
    }
    let per = plan.engines.len() * RUNS as usize;
    let units = todo.iter().map(|t| &t.0.0).collect::<HashSet<_>>().len();
    let h = hold(
        s,
        plan,
        user,
        "search.ai_visibility",
        units,
        &format!("ai:{week}"),
        ai_hold(&plan.engines, units, s.credits),
    )
    .await?;
    let ctx = Ctx::new(&plan.company_id, user.unwrap_or(SYSTEM_USER));
    let futs: Vec<_> = todo
        .iter()
        .map(|(p, e, run)| ai_one(s, plan, &ctx, week, p, e, *run))
        .collect();
    let outs: Vec<(f64, bool, bool)> = futures::stream::iter(futs)
        .buffer_unordered(s.parallel.max(1))
        .collect()
        .await;
    for (usd, written, failed) in outs {
        r.usd += usd;
        r.written += usize::from(written);
        r.failed += usize::from(failed);
    }
    let named: Option<(i64, i64)> = sqlx::query_as(
        "select count(*) filter (where cited or you_at is not null), count(*) from ai_checks where company_id = $1 and week = $2::date",
    )
    .bind(&plan.company_id)
    .bind(week)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten();
    let note = named.map(|(n, t)| format!("Named in {n} of {t} answers"));
    let share = r.written as f64 / (units * per) as f64;
    finish(s, r, &h, share, note.as_deref()).await
}
async fn ai_one(
    s: &Search,
    plan: &Plan,
    ctx: &Ctx,
    week: &str,
    prompt: &(String, String),
    engine: &str,
    run: i32,
) -> (f64, bool, bool) {
    let rk = format!("{week}:run{run}");
    match tracking::ai_check(
        s,
        &prompt.1,
        engine,
        &plan.site,
        &plan.brands,
        &plan.market,
        ctx,
        Some(&rk),
    )
    .await
    {
        Ok(x) => {
            let ins = sqlx::query(
                "insert into ai_checks (company_id, week, prompt_id, question, engine, run, text, brands, named, you_at, cited, sources, rank_pos, cost_usd)
                 values ($1,$2::date,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) on conflict do nothing",
            )
            .bind(&plan.company_id)
            .bind(week)
            .bind(&prompt.0)
            .bind(&prompt.1)
            .bind(engine)
            .bind(run)
            .bind(js::slice(&x.text, 20000))
            .bind(json!(x.brands))
            .bind(json!(x.named))
            .bind(x.you_at.map(|n| n as i32))
            .bind(x.cited)
            .bind(super::to_json(&x.sources.iter().take(40).collect::<Vec<_>>()))
            .bind(x.rank.as_ref().and_then(|r| r.0).map(|p| p as i32))
            .bind(x.cost_usd)
            .execute(&s.db)
            .await;
            match ins {
                Ok(done) => (x.cost_usd, done.rows_affected() > 0, false),
                Err(e) => {
                    eprintln!("ai check {} {engine} {e}", plan.company_id);
                    (x.cost_usd, false, true)
                }
            }
        }
        Err(e) => {
            eprintln!("ai check {} {engine} {}", plan.company_id, e.message);
            (0., false, true)
        }
    }
}

/// Charge for the share of the batch that was done (nothing done → all back).
async fn finish(
    s: &Search,
    mut r: CompanyResult,
    h: &Reservation,
    share: f64,
    note: Option<&str>,
) -> Result<CompanyResult, gtm_engine::Error> {
    r.usd = round6(r.usd);
    let id = h.id.to_string();
    if r.written == 0 {
        ledger::refund(&s.db, &id).await?;
        r.status = if r.failed > 0 { "failed" } else { "nothing" };
        return Ok(r);
    }
    let credits = if r.usd > 0. {
        None
    } else {
        Some(js::round(h.credits * share.min(1.) * 100.) / 100.)
    };
    ledger::settle(&s.db, &id, r.usd, credits, note, None, s.credits).await?;
    r.credits =
        sqlx::query_scalar::<_, Option<f64>>("select credits::float8 from ledger where id = $1")
            .bind(h.id)
            .fetch_one(&s.db)
            .await?
            .unwrap_or(0.);
    r.status = "done";
    Ok(r)
}

/// The Monday batch (all active companies), or one company's (Run now). One company failing doesn't stop the rest.
pub async fn run_weekly(
    s: &Search,
    kind: &str,
    company: Option<&str>,
    user: Option<&str>,
    week: Option<&str>,
) -> Result<Vec<CompanyResult>, sqlx::Error> {
    let week = week
        .map(str::to_owned)
        .unwrap_or_else(|| week_of(chrono::Utc::now()));
    let mut out = vec![];
    for (id, doc) in companies(s, company).await? {
        let Some(mut plan) = plan_from(&id, &doc) else {
            continue;
        };
        if (kind == "ranks" && plan.keywords.is_empty())
            || (kind != "ranks" && plan.prompts.is_empty())
        {
            continue;
        }
        if let Some(ask) = &plan.ask {
            let mut r = CompanyResult::new(&id, "failed");
            r.error = Some(ask.clone());
            out.push(r);
            continue;
        }
        // More than they said yes to: the first ones now, the rest wait for their yes (Schedules asks, with the price).
        let ranks = kind == "ranks";
        let all = if ranks {
            plan.keywords.len()
        } else {
            plan.prompts.len()
        };
        let now = covered(&s.db, &id, ranks, all).await?;
        if ranks {
            plan.keywords.truncate(now);
        } else {
            plan.prompts.truncate(now);
        }
        let lock = format!("weekly:{kind}:{id}");
        // Released on every exit, a timeout's cancel included.
        let Some(held) = gtm_db::lock::SessionLock::try_take(&s.db, lock).await? else {
            out.push(CompanyResult::new(&id, "busy"));
            continue;
        };
        let res = if kind == "ranks" {
            run_ranks(s, &plan, user, &week).await
        } else {
            run_ai(s, &plan, user, &week).await
        };
        held.release().await;
        match res {
            Ok(mut r) => {
                r.waiting = all - now;
                out.push(r);
            }
            Err(e) => {
                eprintln!("weekly {kind} {id} {e}");
                let mut r = CompanyResult::new(&id, "failed");
                r.error = Some("That didn't work this time. Try again in a few minutes.".into());
                out.push(r);
            }
        }
    }
    Ok(out)
}

/// For the routes: this company's rank rows (last `weeks` weeks).
pub async fn rank_rows(s: &Search, company: &str, weeks: i32) -> Result<Vec<Value>, sqlx::Error> {
    let sql = format!(
        "select jsonb_build_object('week', to_char(week, 'YYYY-MM-DD'), 'keyword', keyword, 'market', market, 'pos', pos, 'url', url, 'features', features, 'depth', depth, 'checked_at', {})
           from rank_checks where company_id = $1 and week > current_date - ($2::int * 7) order by week desc, keyword",
        iso_sql("checked_at")
    );
    sqlx::query_scalar(&sql)
        .bind(company)
        .bind(weeks)
        .fetch_all(&s.db)
        .await
}
pub async fn ai_rows(s: &Search, company: &str, weeks: i32) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "select jsonb_build_object('week', to_char(week, 'YYYY-MM-DD'), 'prompt_id', prompt_id, 'question', question, 'engine', engine, 'run', run, 'text', text,
                'brands', brands, 'named', named, 'you_at', you_at, 'cited', cited, 'sources', sources, 'rank_pos', rank_pos)
           from ai_checks where company_id = $1 and week > current_date - ($2::int * 7) order by week, prompt_id, engine, run",
    )
    .bind(company)
    .bind(weeks)
    .fetch_all(&s.db)
    .await
}

/// Run now (one company, one kind): on the worker, or in this process with QUEUE_MODE=inline. Returns at once.
pub async fn start_weekly(
    s: &Search,
    kind: &str,
    company: &str,
    user: &str,
) -> Result<(), sqlx::Error> {
    if s.inline {
        let (s, kind, company, user) = (
            s.clone(),
            kind.to_owned(),
            company.to_owned(),
            user.to_owned(),
        );
        tokio::spawn(gtm_engine::spend::carry(async move {
            if let Err(e) = run_weekly(&s, &kind, Some(&company), Some(&user), None).await {
                eprintln!("weekly now {e}");
            }
        }));
        return Ok(());
    }
    let job = gtm_jobs::NewJob::new(
        "weekly_run",
        json!({ "kind": kind, "companyId": company, "userId": user }),
    )
    .key(format!("weekly:{kind}:{company}"))
    .max_attempts(1);
    gtm_jobs::route::enqueue(&s.db, job, false).await?;
    Ok(())
}

/// This company's plan, from its workspace document.
pub async fn plan_for(s: &Search, company: &str) -> Result<Option<Plan>, sqlx::Error> {
    let doc = s.doc(company).await?;
    Ok(plan_from(company, &doc))
}
/// How much of this week is checked: (answers written, expected).
pub async fn ai_progress(s: &Search, plan: &Plan, week: &str) -> Result<(i64, usize), sqlx::Error> {
    let ids: Vec<String> = plan.prompts.iter().map(|p| p.0.clone()).collect();
    let n: i64 = sqlx::query_scalar("select count(*) from ai_checks where company_id = $1 and week = $2::date and prompt_id = any($3)")
        .bind(&plan.company_id)
        .bind(week)
        .bind(&ids)
        .fetch_one(&s.db)
        .await?;
    Ok((n, plan.prompts.len() * plan.engines.len() * RUNS as usize))
}
