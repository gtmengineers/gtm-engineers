//! What the `/api/search/*` routes do, as (status, JSON) so the server handlers stay thin and tests can call them.
//! Node: `app/api/search/*/route.ts` and `tool-run.ts`.

use super::jobs::{self, RECENT_KINDS};
use super::{Ctx, Fail, Search, bing, gsc, gsc_report, keywords, readiness, serp, suggest, weekly};
use crate::toolkit::js;
use gtm_engine::ledger::{self, Reserve};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

pub type Reply = (u16, Value);
fn err(status: u16, msg: &str) -> Reply {
    (status, json!({ "error": msg }))
}
fn err_code(status: u16, msg: &str, code: &str) -> Reply {
    (status, json!({ "error": msg, "code": code }))
}

/// `str(x, max)`: a trimmed string clipped to `max`, or "".
pub fn str_in(v: &Value, max: usize) -> String {
    match v {
        Value::String(s) => js::slice(js::trim(s), max),
        _ => String::new(),
    }
}
/// The market asked for, else the company's own. One we don't know is said, not swapped.
async fn market_of(s: &Search, ctx: &Ctx, v: &Value) -> Result<serp::Market, Reply> {
    crate::market::asked(&s.db, &ctx.company, v)
        .await
        .map(|p| serp::Market::new(p.name, p.lang))
        .map_err(|e| err(400, &e))
}
/// The domain from `?domain=`: lower case, no scheme, no www., no path.
pub fn domain_param(d: &str) -> String {
    let d = d.to_lowercase();
    let d = d
        .strip_prefix("https://")
        .or_else(|| d.strip_prefix("http://"))
        .unwrap_or(&d);
    let d = d.strip_prefix("www.").unwrap_or(d);
    d.split('/').next().unwrap_or("").to_owned()
}
static DOMAIN_OK: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[a-z0-9.-]+\.[a-z]{2,}$").expect("re"));
pub fn domain_valid(d: &str) -> bool {
    DOMAIN_OK.is_match(d)
}

// ---- the three Tools (keyword research, SERP analyzer, page audit) -------------------------------------------------
fn tool_say(e: &Fail) -> String {
    match e {
        Fail::Data { message, .. } | Fail::NotScored { message, .. } if !message.is_empty() => {
            message.clone()
        }
        other => {
            if other.message().to_lowercase().contains("isn't connected") {
                "Live search data isn't connected yet".into()
            } else {
                "That didn't work this time. Try again in a few minutes.".into()
            }
        }
    }
}
/// Hold → run → settle at the real cost (or refund). `work` gives the reply body and its cost (never shown).
async fn run_tool<F>(s: &Search, ctx: &Ctx, key: &str, reference: &str, work: F) -> Reply
where
    F: std::future::Future<Output = Result<(Value, f64), Fail>>,
{
    if !s.data_connected(&ctx.company) {
        return err(503, "Live search data isn't connected yet");
    }
    let reference = js::slice(reference, 200);
    let hold = match ledger::reserve(
        &s.db,
        Reserve {
            company: &ctx.company,
            user: &ctx.user,
            agent: "search",
            action_key: key,
            units: 1.,
            reference: &reference,
            credits: None,
            why: "",
        },
        s.credits,
    )
    .await
    {
        Ok(h) => h,
        Err(e) => {
            eprintln!("search tool hold {key} {e}");
            return err(503, "Couldn't start that. Try again in a minute.");
        }
    };
    let id = hold.id.to_string();
    match work.await {
        Ok((body, cost)) => {
            let _ = ledger::settle(&s.db, &id, cost, None, None, None, s.credits).await;
            (200, body)
        }
        Err(e) => {
            let _ = ledger::refund(&s.db, &id).await;
            if !matches!(e, Fail::Data { .. }) {
                eprintln!("search tool {key} {}", e.message());
            }
            (502, json!({ "error": tool_say(&e) }))
        }
    }
}
pub async fn keywords_tool(s: &Search, ctx: &Ctx, body: &Value) -> Reply {
    let seed = str_in(&body["seed"], 120).to_lowercase();
    if seed.is_empty() {
        return err(400, "Type a topic first");
    }
    let m = match market_of(s, ctx, &body["market"]).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let km = keywords::KwMarket {
        country: m.country.clone(),
        language: m.language.clone(),
    };
    run_tool(s, ctx, "search.keyword_research", &seed, async {
        let r = keywords::lookup(s, &seed, &km, ctx).await?;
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
                let cand = jobs::lookup_to_candidate(&c);
                c["candidate"] = cand;
                c
            })
            .collect();
        Ok((json!({ "seed": r["seed"], "clusters": clusters }), cost))
    })
    .await
}
pub async fn serp_tool(s: &Search, ctx: &Ctx, body: &Value) -> Reply {
    let keyword = str_in(&body["keyword"], 120).to_lowercase();
    if keyword.is_empty() {
        return err(400, "Type a keyword first");
    }
    let m = match market_of(s, ctx, &body["market"]).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let site = str_in(&body["site"], 200);
    run_tool(
        s,
        ctx,
        "search.serp_analyze",
        &keyword,
        serp::serp_overview(s, &keyword, &m, ctx, &site),
    )
    .await
}
pub async fn page_check_tool(s: &Search, ctx: &Ctx, body: &Value) -> Reply {
    let url = str_in(&body["url"], 500);
    let keyword = str_in(&body["keyword"], 120).to_lowercase();
    let site = str_in(&body["site"], 200);
    if url.is_empty() || keyword.is_empty() {
        return err(400, "Add a page and its keyword");
    }
    if url.starts_with('/') && site.is_empty() {
        return err(400, "Use the page's full address");
    }
    let m = match market_of(s, ctx, &body["market"]).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let o = serp::CheckOpts {
        company: None,
        offerings: vec![],
        queries: vec![],
        vet: None,
    };
    run_tool(s, ctx, "search.page_audit", &url, async {
        let (check, cost) = serp::check_page(s, &url, &keyword, &m, &site, ctx, &o).await?;
        Ok((json!({ "check": check }), cost))
    })
    .await
}

// ---- jobs -----------------------------------------------------------------------------------------------------------
/// The refusals `jobs_post` gives before it looks at the page (too big, bad JSON, unknown kind), or None.
pub fn jobs_post_check(raw: &[u8]) -> Option<Reply> {
    if raw.len() > 600_000 {
        return Some(err(413, "Too much to send at once"));
    }
    let Ok(body) = serde_json::from_slice::<Value>(raw) else {
        return Some(err(400, "Bad request"));
    };
    let kind = match &body["kind"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    (!jobs::KINDS.contains(&kind.as_str())).then(|| err(400, "Unknown job"))
}
pub async fn jobs_post(s: &Search, ctx: &Ctx, raw: &[u8]) -> Reply {
    if raw.len() > 600_000 {
        return err(413, "Too much to send at once");
    }
    let Ok(body) = serde_json::from_slice::<Value>(raw) else {
        return err(400, "Bad request");
    };
    let kind = match &body["kind"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    if !jobs::KINDS.contains(&kind.as_str()) {
        return err(400, "Unknown job");
    }
    let r = match &body["ref"] {
        Value::Null => String::new(),
        v => js::slice(&js::string(v), 200),
    };
    let input = if body["input"].is_null() {
        json!({})
    } else {
        body["input"].clone()
    };
    match jobs::create_job(s, ctx, &kind, &r, &input).await {
        Ok((id, reused)) => (200, json!({ "id": id, "reused": reused })),
        Err(e) => {
            eprintln!("search job create {kind} {}", e.message());
            err(503, "Couldn't start that. Try again in a minute.")
        }
    }
}
static JOB_ID: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^sj_[a-f0-9]{20}$").expect("re"));
pub async fn jobs_get(s: &Search, company: &str, q: &HashMap<String, String>) -> Reply {
    if let Some(kind) = q.get("kind").filter(|k| !k.is_empty()) {
        if !RECENT_KINDS.contains(&kind.as_str()) {
            return err(400, "Unknown job");
        }
        return match jobs::recent_jobs(s, company, kind, 12).await {
            Ok(r) => (200, json!({ "recent": r })),
            Err(_) => err(503, "Couldn't load your recent runs. Try again."),
        };
    }
    let ids: Vec<String> = q
        .get("ids")
        .map(|x| {
            x.split(',')
                .filter(|x| JOB_ID.is_match(x))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    match jobs::get_jobs(s, company, &ids).await {
        Ok(j) => (200, json!({ "jobs": j })),
        Err(_) => err(503, "Couldn't check on that. Try again."),
    }
}

// ---- content audit --------------------------------------------------------------------------------------------------
pub async fn audit_get(s: &Search, company: &str) -> Reply {
    let one = |status: &'static str, order: &'static str| {
        let sql = format!(
            "select id, result, error, (extract(epoch from updated_at) * 1000)::float8 from search_jobs where company_id = $1 and kind = 'audit' and status in ({status}) order by {order} desc limit 1"
        );
        let db = s.db.clone();
        let company = company.to_owned();
        async move {
            sqlx::query_as::<_, (String, Option<Value>, Option<String>, f64)>(&sql)
                .bind(company)
                .fetch_optional(&db)
                .await
        }
    };
    let run = async {
        let done = one("'done'", "updated_at").await?;
        let open = one("'queued', 'running'", "created_at").await?;
        let failed = one("'failed', 'waiting_ai'", "updated_at").await?;
        let newer = match (&failed, &done) {
            (Some(f), Some(d)) => f.3 > d.3,
            (Some(_), None) => true,
            _ => false,
        };
        Ok::<_, sqlx::Error>(json!({
            "audit": done.and_then(|d| d.1).unwrap_or(Value::Null),
            "running": open.map(|o| json!({ "id": o.0 })),
            "error": if newer { json!(failed.and_then(|f| f.2).unwrap_or_else(|| "That didn't work this time. Try again in a few minutes.".into())) } else { Value::Null },
        }))
    };
    match run.await {
        Ok(v) => (200, v),
        Err(e) => {
            eprintln!("audit {e}");
            err(503, "Couldn't load the audit. Try again.")
        }
    }
}

// ---- tracking and AI visibility -------------------------------------------------------------------------------------
pub async fn tracking_get(s: &Search, company: &str) -> Reply {
    match weekly::rank_rows(s, company, 12).await {
        Ok(rows) => (200, json!({ "rows": rows })),
        Err(e) => {
            eprintln!("tracking {e}");
            err(503, "Couldn't load positions. Try again.")
        }
    }
}
pub async fn ai_visibility_get(s: &Search, company: &str) -> Reply {
    let week = weekly::week_of(chrono::Utc::now());
    let run = async {
        let progress = match weekly::plan_for(s, company).await? {
            Some(p) => {
                let (done, total) = weekly::ai_progress(s, &p, &week).await?;
                json!({ "done": done, "total": total })
            }
            None => json!({ "done": 0, "total": 0 }),
        };
        Ok::<_, sqlx::Error>(
            json!({ "rows": weekly::ai_rows(s, company, 8).await?, "week": week, "progress": progress }),
        )
    };
    match run.await {
        Ok(v) => (200, v),
        Err(e) => {
            eprintln!("ai-visibility {e}");
            err(503, "Couldn't load AI answers. Try again.")
        }
    }
}
pub async fn ai_visibility_post(s: &Search, company: &str, user: &str) -> Reply {
    let week = weekly::week_of(chrono::Utc::now());
    let run = async {
        let Some(plan) = weekly::plan_for(s, company).await? else {
            return Ok(err(400, "Add your website first"));
        };
        if plan.prompts.is_empty() {
            return Ok(err(400, "Add a prompt first"));
        }
        if let Some(ask) = &plan.ask {
            return Ok(err(400, ask));
        }
        let (done, total) = weekly::ai_progress(s, &plan, &week).await?;
        if done as usize >= total {
            return Ok(err(409, "Already checked this week · next check Monday"));
        }
        weekly::start_weekly(s, "ai", company, user).await?;
        Ok::<_, sqlx::Error>((
            202,
            json!({ "started": true, "progress": { "done": done, "total": total } }),
        ))
    };
    match run.await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ai-visibility run {e}");
            err(503, "Couldn't start that. Try again in a minute.")
        }
    }
}

// ---- performance and Bing (cached 10 minutes, as Node) -------------------------------------------------------------
type Cache = Mutex<HashMap<String, (std::time::Instant, Value)>>;
static PERF_CACHE: LazyLock<Cache> = LazyLock::new(|| Mutex::new(HashMap::new()));
static BING_CACHE: LazyLock<Cache> = LazyLock::new(|| Mutex::new(HashMap::new()));
fn cached(c: &Cache, key: &str) -> Option<Value> {
    let g = c.lock().ok()?;
    g.get(key)
        .filter(|(at, _)| at.elapsed().as_millis() < 600_000)
        .map(|x| x.1.clone())
}
fn put(c: &Cache, key: String, v: &Value) {
    if let Ok(mut g) = c.lock() {
        g.insert(key, (std::time::Instant::now(), v.clone()));
    }
}
pub async fn performance_get(s: &Search, company: &str, q: &HashMap<String, String>) -> Reply {
    let domain = domain_param(q.get("domain").map_or("", String::as_str));
    if !domain_valid(&domain) {
        return err_code(400, "Add your website first", "no_site");
    }
    let range = q.get("range").cloned();
    let key = format!("{company}:{domain}:{}", range.as_deref().unwrap_or("weeks"));
    if let Some(d) = cached(&PERF_CACHE, &key) {
        return (200, json!({ "data": d }));
    }
    let now = chrono::Utc::now();
    let ranged = range
        .as_deref()
        .filter(|r| gsc_report::range_days(r).is_some());
    if let Some(r) = ranged {
        match gsc_report::warehouse_report(s, company, r, now).await {
            Ok(Some((mut wh, property))) => {
                let note = match &property {
                    Some(p) => json!(gsc_report::property_check(s, &domain, p).await),
                    None => Value::Null,
                };
                wh["property"] = json!(property.clone().unwrap_or_else(|| domain.clone()));
                wh["propertyNote"] = note;
                put(&PERF_CACHE, key, &wh);
                return (200, json!({ "data": wh }));
            }
            Ok(None) => {}
            Err(e) => eprintln!("performance wh {e}"),
        }
    }
    let run = async {
        let list = gsc::sites(s, company).await?;
        let chosen = gsc::chosen_site(s, company).await;
        let Some(site) = gsc::pick_site(&list, &domain, chosen.as_deref()) else {
            return Ok(None);
        };
        let data = match ranged {
            Some(r) => {
                let mut v = gsc_report::report(s, company, &site.site_url, r, now).await?;
                v["property"] = json!(site.site_url);
                v["propertyNote"] =
                    json!(gsc_report::property_check(s, &domain, &site.site_url).await);
                v
            }
            None => gsc::performance(s, company, &site.site_url, now).await?,
        };
        Ok::<_, gsc::ToolError>(Some(data))
    };
    match run.await {
        Ok(Some(data)) => {
            put(&PERF_CACHE, key, &data);
            (200, json!({ "data": data }))
        }
        Ok(None) => err_code(
            404,
            &format!(
                "Your Search Console doesn't include {domain}. Add it there, or connect the account that has it."
            ),
            "no_property",
        ),
        Err(e) => not_connected_ok(
            err_code(
                if e.code == "not_connected" { 200 } else { 502 },
                &e.message,
                e.code,
            ),
            e.code,
        ),
    }
}
/// Not connected is an answer, not a failure: 200 with `connected: false` (the chat-first app).
fn not_connected_ok(mut r: Reply, code: &str) -> Reply {
    if code == "not_connected" {
        r.1["connected"] = json!(false);
    }
    r
}
pub async fn bing_get(s: &Search, company: &str, q: &HashMap<String, String>) -> Reply {
    let domain = domain_param(q.get("domain").map_or("", String::as_str));
    let days = match q.get("range").map_or("28d", String::as_str) {
        "7d" => 7,
        "28d" => 28,
        "3m" => 91,
        "16m" => 180,
        _ => 28,
    };
    if !domain_valid(&domain) {
        return err_code(400, "Add your website first", "no_site");
    }
    let key = format!("{company}:{domain}:{days}");
    if let Some(d) = cached(&BING_CACHE, &key) {
        return (200, json!({ "data": d }));
    }
    match bing::bing_report(s, company, &domain, days).await {
        Ok(data) => {
            put(&BING_CACHE, key, &data);
            (200, json!({ "data": data }))
        }
        Err(e) => {
            let st = match e.code {
                "not_connected" => 200,
                "no_site" => 404,
                _ => 502,
            };
            not_connected_ok(err_code(st, &e.message, e.code), e.code)
        }
    }
}

// ---- AI readiness ---------------------------------------------------------------------------------------------------
pub async fn readiness_get(s: &Search, company: &str, q: &HashMap<String, String>) -> Reply {
    let domain = domain_param(js::trim(q.get("domain").map_or("", String::as_str)));
    if !domain_valid(&domain) {
        return err_code(400, "Add your website first", "no_site");
    }
    let cached_only = q.get("cached").is_some_and(|c| c == "1");
    let property = if cached_only {
        None
    } else {
        let list = gsc::sites(s, company).await.unwrap_or_default();
        let chosen = gsc::chosen_site(s, company).await;
        gsc::pick_site(&list, &domain, chosen.as_deref()).map(|x| x.site_url)
    };
    let force = q.get("force").is_some_and(|c| c == "1");
    let Some(mut data) =
        readiness::readiness(s, company, &domain, force, cached_only, property.as_deref()).await
    else {
        return (200, json!({ "data": null }));
    };
    // The browser gets the checklist; robots.txt text and page lists stay on the server.
    if let Some(o) = data.as_object_mut() {
        o.shift_remove("pages");
    }
    let raw = &mut data["raw"];
    for k in ["robots", "llms"] {
        if raw[k].is_object() {
            let st = raw[k]["status"].clone();
            raw[k] = json!({ "status": st, "text": "" });
        }
    }
    if let Some(sm) = raw["sitemap"].as_object_mut() {
        sm.shift_remove("list");
    }
    (200, json!({ "data": data }))
}
pub async fn readiness_post(s: &Search, company: &str, body: &Value) -> Reply {
    let d = match &body["domain"] {
        Value::Null => String::new(),
        v => js::string(v),
    };
    let domain = domain_param(js::trim(&d));
    let fix = match &body["fix"] {
        Value::Null => "undefined".to_owned(),
        v => js::string(v),
    };
    if !domain_valid(&domain) || !["robots", "llms", "jsonld"].contains(&fix.as_str()) {
        return err(400, "Bad request");
    }
    match readiness::draft(s, company, &domain, &fix).await {
        Ok(d) => (200, json!({ "draft": d })),
        Err(e) => {
            eprintln!("readiness draft {}", e.message());
            err(502, "Couldn't make that draft. Try again.")
        }
    }
}

// ---- suggestions ----------------------------------------------------------------------------------------------------
static SUGGEST_CACHE: LazyLock<Mutex<HashMap<String, (std::time::Instant, Value)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// What the suggestion templates are built from (Node `inputFor`), as the JSON `suggest::Input` reads.
pub async fn suggest_input(s: &Search, company: &str) -> Result<Value, sqlx::Error> {
    let doc = s.doc(company).await?;
    let ctx = &doc["context"];
    let site = domain_param(&super::s_or(&ctx["site"], ""));
    let icps: Vec<Value> = sqlx::query_scalar("select fields from outbound_icps where workspace_id::text = $1 and not archived order by position, created_at")
        .bind(company)
        .fetch_all(&s.db)
        .await
        .unwrap_or_default();
    let list = |k: &str| {
        let mut out: Vec<String> = vec![];
        for f in &icps {
            for x in f[k].as_array().into_iter().flatten() {
                let x = js::string(x);
                if !out.contains(&x) {
                    out.push(x);
                }
            }
        }
        out
    };
    let queries = if site.is_empty() {
        vec![]
    } else {
        gsc_report::recent_queries(s, company, &site, chrono::Utc::now()).await
    };
    let snaps = snapshots(s, company).await.unwrap_or_default();
    let mut rivals = vec![];
    for r in snaps.0.iter().filter(|r| r["mine"] != true) {
        let mut ks: Vec<&Value> = r["keywords"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|k| !js::truthy(&k["brand"]))
            .collect();
        ks.sort_by(|a, b| {
            js::to_number(&b["t"])
                .partial_cmp(&js::to_number(&a["t"]))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for k in ks.into_iter().take(5) {
            rivals.push(json!({ "keyword": k["k"], "domain": r["domain"], "volume": k["sv"] }));
        }
    }
    let mut comps: Vec<&Value> = doc["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    comps.sort_by_key(|c| i32::from(c["on"] == false));
    Ok(super::norm(json!({
        "company": super::s_or(&ctx["company"], ""),
        "site": site,
        "offerings": ctx["offerings"].as_array().cloned().unwrap_or_default(),
        "buyers": super::s_or(&ctx["buyers"], ""),
        "competitors": comps.iter().map(|c| c["domain"].clone()).collect::<Vec<_>>(),
        "queries": queries.iter().map(|l| json!({ "key": l["key"], "clicks": l["clicks"], "impressions": l["impressions"], "position": l["position"] })).collect::<Vec<_>>(),
        "topics": doc["topics"].as_array().into_iter().flatten().filter(|t| js::truthy(&t["on"])).map(|t| t["name"].clone()).collect::<Vec<_>>(),
        "icp": { "titles": list("titles"), "industries": list("industries"), "pains": list("pains") },
        "rivalKeywords": rivals,
        "existing": doc["prompts"].as_array().into_iter().flatten().map(|p| p["text"].clone()).collect::<Vec<_>>(),
    })))
}
fn input_of(v: &Value) -> suggest::Input {
    serde_json::from_value(v.clone()).unwrap_or_default()
}
pub async fn suggest_get(s: &Search, company: &str, q: &HashMap<String, String>) -> Reply {
    let kind = if q.get("for").is_some_and(|f| f == "keywords") {
        "keywords"
    } else {
        "prompts"
    };
    let run = async {
        let hit = SUGGEST_CACHE.lock().ok().and_then(|g| {
            g.get(company)
                .filter(|(at, _)| at.elapsed().as_millis() < 600_000)
                .map(|x| x.1.clone())
        });
        let base = match hit {
            Some(b) => b,
            None => {
                let b = suggest_input(s, company).await?;
                let has = b["offerings"].as_array().is_some_and(|a| !a.is_empty())
                    || b["queries"].as_array().is_some_and(|a| !a.is_empty());
                if has && let Ok(mut g) = SUGGEST_CACHE.lock() {
                    g.insert(company.to_owned(), (std::time::Instant::now(), b.clone()));
                }
                b
            }
        };
        use chrono::Datelike;
        let year = chrono::Utc::now().year();
        if kind == "prompts" {
            let doc = s.doc(company).await?;
            let mut i = input_of(&base);
            i.existing = doc["prompts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| super::s(&p["text"]))
                .collect();
            let has_q = !i.queries.is_empty();
            return Ok::<_, sqlx::Error>(
                json!({ "prompts": super::to_json(&suggest::suggest_prompts(&i, 25, year)), "searchConsole": has_q }),
            );
        }
        Ok(json!({ "starters": super::to_json(&suggest::keyword_starters(&input_of(&base), 3)) }))
    };
    match run.await {
        Ok(v) => (200, v),
        Err(e) => {
            eprintln!("suggest {e}");
            err(503, "Couldn't load suggestions. Try again.")
        }
    }
}
/// POST: Node starts a writing job for the company's AI (`/api/write`, format "ai-prompts"). Writing jobs aren't in
/// Rust yet, so after Node's own check this says so.
pub async fn suggest_post(s: &Search, company: &str) -> Reply {
    let i = match suggest_input(s, company).await {
        Ok(i) => input_of(&i),
        Err(e) => {
            eprintln!("suggest post {e}");
            return err(503, "Couldn't load suggestions. Try again.");
        }
    };
    if i.offerings.is_empty() && i.queries.is_empty() {
        return err(400, "Tell us what you sell first (Company › Brand)");
    }
    err(
        503,
        "Writing prompts with your AI isn't available here yet. Try again later.",
    )
}

// ---- competitors ----------------------------------------------------------------------------------------------------
pub fn prev_period(p: &str) -> String {
    let mut it = p.split('-');
    let y: i32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(1970);
    let m: i32 = it.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    let (y, m) = if m <= 1 { (y - 1, 12) } else { (y, m - 1) };
    format!("{y:04}-{m:02}")
}
/// (this period's rows, last period's rows, period, previous).
pub async fn snapshots(
    s: &Search,
    company: &str,
) -> Result<(Vec<Value>, Vec<Value>, Option<String>, Option<String>), sqlx::Error> {
    let latest: Option<String> =
        sqlx::query_scalar("select max(period) from competitor_snapshots where company_id = $1")
            .bind(company)
            .fetch_one(&s.db)
            .await?;
    let Some(latest) = latest else {
        return Ok((vec![], vec![], None, None));
    };
    let prev = prev_period(&latest);
    let all: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('market', market, 'domain', domain, 'period', period, 'mine', mine, 'metrics', metrics, 'keywords', keywords, 'pages', pages, 'at', to_char(at, 'YYYY-MM-DD'), 'why', why)
           from competitor_snapshots where company_id = $1 and period in ($2, $3)",
    )
    .bind(company)
    .bind(&latest)
    .bind(&prev)
    .fetch_all(&s.db)
    .await?;
    let (now, before): (Vec<Value>, Vec<Value>) = all
        .into_iter()
        .partition(|r| r["period"] == latest.as_str());
    Ok((now, before, Some(latest), Some(prev)))
}
pub async fn competitors_get(s: &Search, company: &str) -> Reply {
    let run = async {
        let (rows, prev, period, previous) = snapshots(s, company).await?;
        let running: Option<i32> = sqlx::query_scalar("select 1 from ledger where company_id::text = $1 and action_key = 'search.competitor_research' and status = 'reserved' limit 1")
            .bind(company)
            .fetch_optional(&s.db)
            .await?;
        let mut markets: Vec<String> = vec![];
        for r in &rows {
            let m = super::s(&r["market"]);
            if !markets.contains(&m) {
                markets.push(m);
            }
        }
        // The country they're read in now comes first; one read before it was changed stays after it.
        let doc = s.doc(company).await?;
        if let Ok(now) = crate::competitors::search_research::competitor_market(&doc) {
            markets.sort_by_key(|m| *m != now);
        }
        let progress = jobs::get_progress(s, company).await?["competitors"].clone();
        let nb = |r: &Value| js::to_number(&r["metrics"]["nonbrand"]);
        let markets: Vec<Value> = markets
            .iter()
            .map(|market| {
                let mut sites: Vec<&Value> = rows.iter().filter(|r| r["market"] == market.as_str()).collect();
                sites.sort_by(|a, b| {
                    i32::from(b["mine"] == true).cmp(&i32::from(a["mine"] == true)).then(nb(b).partial_cmp(&nb(a)).unwrap_or(std::cmp::Ordering::Equal))
                });
                let sites: Vec<Value> = sites
                    .into_iter()
                    .map(|r| {
                        let p = prev.iter().find(|p| p["market"] == market.as_str() && p["domain"] == r["domain"]).map(|p| p["metrics"].clone()).unwrap_or(Value::Null);
                        let mut ks: Vec<Value> = r["keywords"].as_array().into_iter().flatten().filter(|k| !js::truthy(&k["brand"])).cloned().collect();
                        ks.sort_by(|a, b| js::to_number(&b["t"]).partial_cmp(&js::to_number(&a["t"])).unwrap_or(std::cmp::Ordering::Equal));
                        ks.truncate(40);
                        json!({
                            "domain": r["domain"], "mine": r["mine"], "at": r["at"], "metrics": r["metrics"], "prev": p,
                            "pages": r["pages"].as_array().map(|a| a.iter().take(8).cloned().collect::<Vec<_>>()).unwrap_or_default(),
                            "keywords": ks,
                        })
                    })
                    .collect();
                json!({ "market": market, "sites": sites })
            })
            .collect();
        Ok::<_, sqlx::Error>(
            json!({ "period": period, "previous": previous, "running": running.is_some(), "progress": progress, "markets": markets }),
        )
    };
    match run.await {
        Ok(v) => (200, v),
        Err(e) => {
            eprintln!("competitors {e}");
            err(503, "Couldn't load competitors. Try again.")
        }
    }
}
/// POST: queue the re-read on the worker (task `competitor_research`, still Node's). With QUEUE_MODE=inline Node ran
/// it in its own process; Rust has no inline research, so it queues the same job.
pub async fn competitors_post(s: &Search, company: &str, email: &str, body: &Value) -> Reply {
    let list = |v: &Value, n: usize| {
        v.as_array()
            .map(|a| a.iter().take(n).map(js::string).collect::<Vec<_>>())
    };
    if !body["markets"].as_array().is_some_and(|m| !m.is_empty()) {
        // Asked before it's queued: a read that can't start says why here.
        match s.doc(company).await {
            Ok(doc) => {
                if let Err(ask) = crate::competitors::search_research::competitor_market(&doc) {
                    return err(400, &ask);
                }
            }
            Err(e) => {
                eprintln!("competitor research start {e}");
                return err(503, "Couldn't start that. Try again.");
            }
        }
    }
    let mut payload = json!({ "companyId": company, "userId": email });
    if let Some(d) = list(&body["domains"], 12) {
        payload["domains"] = json!(d);
    }
    if let Some(m) = list(&body["markets"], 5) {
        payload["markets"] = json!(m);
    }
    let job = gtm_jobs::NewJob::new("competitor_research", payload)
        .key(format!("competitors:{company}"))
        .max_attempts(1);
    match gtm_jobs::route::enqueue(&s.db, job, false).await {
        Ok(_) => (200, json!({ "queued": true })),
        Err(e) => {
            eprintln!("competitor research start {e}");
            err(503, "Couldn't start that. Try again.")
        }
    }
}
