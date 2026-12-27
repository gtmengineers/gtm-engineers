//! Deeper competitor research, the data Ask AI and Ask CMO read (Node `pipeline/search/competitor-research.ts`, with
//! `search/progress.ts`). For each market the company sells in and each site (theirs + competitors that are on): the
//! top ~400 ranked keywords by traffic, split into brand and non-brand searches, top pages by non-brand traffic, and
//! (once a month per site) linking sites and authority. One snapshot per company × market × site × month.
//!
//! When it runs (`why`): setup (the daily fill), monthly, triggered, asked, scheduled. Cost: one hold per run (price
//! list "search.competitor_research", per site per market), settled at the real cost.
//!
//! Not ported: your own site from Search Console (`ownFromGsc`: the warehouse report needs the GSC window and
//! company-scoped warehouse reads; without it the paid read covers your site too).

use super::net::{Comp, DataCall, competitors_on, host_of, js_str, prev_period};
use regex::Regex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

#[derive(Debug, Clone, Default)]
pub struct ResearchOpts {
    /// setup | monthly | triggered | asked | scheduled
    pub why: String,
    pub user_id: Option<String>,
    pub domains: Option<Vec<String>>,
    pub markets: Option<Vec<String>>,
    pub force: bool,
    pub only_new: bool,
}

const ROW_USD: f64 = 0.0005;
const LINKS_USD: f64 = 0.03;

fn env_num(k: &str, d: f64) -> f64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(d)
}
/// Node `KEYWORDS_PER_SITE` (`COMPETITOR_KEYWORDS`, 400).
pub fn keywords_per_site() -> f64 {
    env_num("COMPETITOR_KEYWORDS", 400.)
}
fn max_run_usd() -> f64 {
    env_num("COMPETITOR_MAX_RUN_USD", 15.)
}

// ---- small JavaScript helpers (shared with linkedin.rs) ----------------------------------------------------------

/// First 12 hex characters of sha256 (Node `hid`).
pub fn hid(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))[..12].to_owned()
}
/// `Math.round`.
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// A number as `JSON.stringify` writes it (whole numbers without `.0`).
pub fn n(x: f64) -> Value {
    if x.is_finite() && x.fract() == 0. && x.abs() < 9e15 {
        json!(x as i64)
    } else if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}
/// `a ?? b`: the first value that isn't null or missing.
pub fn coalesce<'a>(vs: &[&'a Value]) -> &'a Value {
    static NULL: Value = Value::Null;
    vs.iter().copied().find(|v| !v.is_null()).unwrap_or(&NULL)
}
/// `toLocaleString("en-US")` for a whole number.
pub fn thousands(x: i64) -> String {
    let s = x.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if x < 0 { format!("-{out}") } else { out }
}
/// Node `num` here: a finite number, or a non-blank string that is one.
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(x) => x.as_f64().filter(|f| f.is_finite()),
        Value::String(s) if !s.trim().is_empty() => {
            s.trim().parse::<f64>().ok().filter(|f| f.is_finite())
        }
        _ => None,
    }
}
fn rows_of(body: &Value) -> Vec<Value> {
    coalesce(&[
        &body["result"]["data"],
        &body["output"]["result"]["data"],
        &body["data"],
    ])
    .as_array()
    .cloned()
    .unwrap_or_default()
}
fn total_of(body: &Value) -> Option<f64> {
    num(coalesce(&[
        &body["result"]["summary_info"]["total"],
        &body["output"]["result"]["summary_info"]["total"],
    ]))
}

// ---- brand -------------------------------------------------------------------------------------------------------

/// Node `brandTest`: a site's own name in searches (its first label, spaces/dashes/dots removed); labels under 6
/// letters only as a whole word. Plus `extra` names (the company name for our own site).
pub fn brand_test(domain: &str, extra: &[String]) -> impl Fn(&str) -> bool + use<> {
    let host = host_of(domain);
    let label = host.split('.').next().unwrap_or("").to_lowercase();
    let strip = Regex::new("[^a-z0-9]").expect("valid pattern");
    let names: Vec<String> = std::iter::once(label)
        .chain(
            extra
                .iter()
                .map(|x| strip.replace_all(&x.to_lowercase(), "").into_owned()),
        )
        .filter(|x| x.chars().count() >= 3)
        .collect();
    let tests: Vec<(String, Option<Regex>)> = names
        .into_iter()
        .map(|n| {
            let re = (n.chars().count() < 6)
                .then(|| Regex::new(&format!(r"(?-u:\b){}(?-u:\b)", regex::escape(&n))).ok())
                .flatten();
            (n, re)
        })
        .collect();
    let flat_re = Regex::new(r"[\s\-.]").expect("valid pattern");
    move |k: &str| {
        let lower = k.to_lowercase();
        let flat = flat_re.replace_all(&lower, "");
        tests.iter().any(|(n, re)| match re {
            None => flat.contains(n.as_str()),
            Some(re) => re.is_match(&lower),
        })
    }
}

/// The one country competitor research reads: the one picked for competitors, else the company's own. A country we don't
/// know, or none set, is asked about: it's never read as the United States instead (078).
pub fn competitor_market(doc: &Value) -> Result<String, String> {
    let at = |p: &str| {
        doc.pointer(p)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|x| !x.is_empty())
    };
    if let Some(p) = at("/context/competitorMarket").and_then(crate::market::country) {
        return Ok(p.name.to_owned());
    }
    match at("/context/country") {
        Some(c) => crate::market::country(c).map(|p| p.name.to_owned()).ok_or_else(|| format!(
            "We don't know the country “{c}”. Pick the country to read competitors in: Set up Search › Competitors are read in."
        )),
        None => Err(
            "Pick the country to read competitors in: Set up Search › Competitors are read in."
                .into(),
        ),
    }
}

// ---- progress (Node search/progress.ts) --------------------------------------------------------------------------

/// Node `startProgress`: errors ignored.
pub async fn start_progress(db: &PgPool, company: &str, kind: &str, labels: &[String]) {
    let steps: Vec<Value> = labels
        .iter()
        .map(|l| json!({ "label": l, "done": false }))
        .collect();
    let _ = sqlx::query(
        "insert into run_progress (company_id, kind, steps, status, started_at, finished_at) values ($1, $2, $3::jsonb, 'running', now(), null)
           on conflict (company_id, kind) do update set steps = excluded.steps, status = 'running', started_at = now(), finished_at = null",
    )
    .bind(company)
    .bind(kind)
    .bind(Value::Array(steps))
    .execute(db)
    .await;
}
/// Node `stepDone`: mark one step done (by its position).
pub async fn step_done(db: &PgPool, company: &str, kind: &str, i: usize) {
    let _ = sqlx::query(
        "update run_progress set steps = jsonb_set(steps, $3::text[], 'true'::jsonb) where company_id = $1 and kind = $2",
    )
    .bind(company)
    .bind(kind)
    .bind(vec![i.to_string(), "done".to_owned()])
    .execute(db)
    .await;
}
/// Node `endProgress`.
pub async fn end_progress(db: &PgPool, company: &str, kind: &str, status: &str) {
    let _ = sqlx::query(
        "update run_progress set status = $3, finished_at = now() where company_id = $1 and kind = $2",
    )
    .bind(company)
    .bind(kind)
    .bind(status)
    .execute(db)
    .await;
}

// ---- reading -----------------------------------------------------------------------------------------------------

struct Got {
    ok: bool,
    body: Value,
    usd: f64,
}
async fn call(c: &Comp, company: &str, endpoint: &str, input: Value, key: &str, max: f64) -> Got {
    match c
        .net()
        .data(DataCall::post(
            endpoint,
            input,
            company,
            format!("cr:{}", hid(key)),
            max,
        ))
        .await
    {
        Ok(r) => Got {
            ok: (200..300).contains(&r.status) && !r.treg_error && !r.pending,
            body: r.body,
            usd: r.cost_usd,
        },
        Err(_) => Got {
            ok: false,
            body: Value::Null,
            usd: 0.,
        },
    }
}

struct Kw {
    ok: bool,
    usd: f64,
    rows: Vec<Value>,
    pages: Vec<Value>,
    metrics: Map<String, Value>,
    nonbrand_rows: usize,
}

struct Row {
    k: String,
    sv: f64,
    kd: Option<f64>,
    cpc: Option<f64>,
    pos: f64,
    url: String,
    t: f64,
    brand: bool,
}

fn str_or_empty(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        v => js_str(v),
    }
}

/// Node `keywordsFor`: one site in one market, its top keywords by traffic and its top pages.
async fn keywords_for(
    c: &Comp,
    company: &str,
    market: &str,
    domain: &str,
    brand_names: &[String],
    day: &str,
) -> Kw {
    let se = crate::market::country(market).map_or_else(String::new, |p| p.se());
    let per = keywords_per_site();
    let r = call(
        c,
        company,
        "serpstat.google.domain.ranked_keywords",
        json!({ "method": "SerpstatDomainProcedure.getDomainKeywords", "id": "1", "params": { "domain": domain, "se": se, "size": n(per), "sort": { "traff": "desc" }, "withIntents": true } }),
        &format!("kw:{domain}:{se}:{}:{day}", js_str(&n(per))),
        ROW_USD * per,
    )
    .await;
    if !r.ok {
        return Kw {
            ok: false,
            usd: r.usd,
            rows: vec![],
            pages: vec![],
            metrics: Map::new(),
            nonbrand_rows: 0,
        };
    }
    let is_brand = brand_test(domain, brand_names);
    let rows: Vec<Row> = rows_of(&r.body)
        .iter()
        .map(|x| Row {
            k: str_or_empty(&x["keyword"]).to_lowercase().trim().to_owned(),
            sv: num(coalesce(&[&x["region_queries_count"], &x["search_volume"]])).unwrap_or(0.),
            kd: num(&x["difficulty"]),
            cpc: num(coalesce(&[&x["cost"], &x["cpc"]])),
            pos: num(&x["position"]).unwrap_or(0.),
            url: str_or_empty(&x["url"]),
            t: js_round(num(&x["traff"]).unwrap_or(0.) * 10.) / 10.,
            brand: false,
        })
        .filter(|x| !x.k.is_empty())
        .map(|mut x| {
            x.brand = is_brand(&x.k);
            x
        })
        .collect();
    let traffic: f64 = rows.iter().fold(0., |a, x| a + x.t);
    let nonbrand: f64 = rows.iter().filter(|x| !x.brand).fold(0., |a, x| a + x.t);
    // url, t, keywords, top, best
    let mut by_url: Vec<(String, f64, i64, String, f64)> = vec![];
    for x in rows.iter().filter(|x| !x.brand && !x.url.is_empty()) {
        let i = match by_url.iter().position(|e| e.0 == x.url) {
            Some(i) => i,
            None => {
                by_url.push((x.url.clone(), 0., 0, x.k.clone(), -1.));
                by_url.len() - 1
            }
        };
        let e = &mut by_url[i];
        e.1 += x.t;
        e.2 += 1;
        if x.t > e.4 {
            e.4 = x.t;
            e.3 = x.k.clone();
        }
    }
    by_url.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let pages: Vec<Value> = by_url
        .into_iter()
        .take(15)
        .map(|e| json!({ "url": e.0, "t": n(js_round(e.1)), "keywords": e.2, "top": e.3 }))
        .collect();
    let mut metrics = Map::new();
    metrics.insert("traffic".into(), n(js_round(traffic)));
    metrics.insert("nonbrand".into(), n(js_round(nonbrand)));
    metrics.insert(
        "brandShare".into(),
        n(if traffic > 0. {
            js_round((traffic - nonbrand) / traffic * 100.)
        } else {
            0.
        }),
    );
    metrics.insert(
        "keywords".into(),
        n(total_of(&r.body).unwrap_or(rows.len() as f64)),
    );
    metrics.insert(
        "top10".into(),
        json!(rows.iter().filter(|x| x.pos > 0. && x.pos <= 10.).count()),
    );
    metrics.insert("tracked".into(), json!(rows.len()));
    let nonbrand_rows = rows.iter().filter(|x| !x.brand).count();
    let opt = |v: Option<f64>| v.map_or(Value::Null, n);
    let rows = rows
        .into_iter()
        .map(|x| json!({ "k": x.k, "sv": n(x.sv), "kd": opt(x.kd), "cpc": opt(x.cpc), "pos": n(x.pos), "url": x.url, "t": n(x.t), "brand": x.brand }))
        .collect();
    Kw {
        ok: true,
        usd: r.usd,
        rows,
        pages,
        metrics,
        nonbrand_rows,
    }
}

/// Node `linksFor`: linking sites and authority for a site (not per market): (usd, refDomains, authority).
async fn links_for(c: &Comp, company: &str, domain: &str, per: &str) -> (f64, Value, Value) {
    let r = call(
        c,
        company,
        "treg.web.backlinks.summary",
        json!({ "target": domain }),
        &format!("bl:{domain}:{per}"),
        LINKS_USD,
    )
    .await;
    if !r.ok {
        return (r.usd, Value::Null, Value::Null);
    }
    let empty = json!({});
    let o = coalesce(&[&r.body["output"], &r.body, &empty]).clone();
    let s = coalesce(&[&o["summary"], &empty]).clone();
    let first = |vs: [&Value; 4]| vs.iter().find_map(|v| num(v)).map_or(Value::Null, n);
    let refs = first([
        &o["referring_domains"],
        &s["root_domains_to_root_domain"],
        &s["referring_domains"],
        &s["refdomains"],
    ]);
    let auth = first([
        &s["domain_authority"],
        &s["domain_rank"],
        &s["rank"],
        &o["authority"],
    ]);
    (r.usd, refs, auth)
}

fn result(status: &str, sites: usize, credits: f64, usd: f64, note: &str) -> Value {
    json!({ "status": status, "sites": sites, "credits": n(credits), "usd": n(usd), "note": note })
}

/// The credits a settled hold took (Node `select credits from ledger where id = $1`).
pub async fn credits_of(db: &PgPool, hold: &str) -> f64 {
    sqlx::query_scalar::<_, f64>("select credits::float8 from ledger where id::text = $1")
        .bind(hold)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or(0.)
}

/// Node `runCompetitorResearch`: `{ status, sites, credits, usd, note, error? }`. `domains`/`markets` narrow it;
/// `force` re-reads pairs already done this month, otherwise only missing pairs are read.
pub async fn run_competitor_research(
    c: &Comp,
    company: &str,
    o: ResearchOpts,
) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let doc = c.search_doc(company).await.map_err(e)?;
    let Some(doc) = doc.filter(|d| !d.is_null()) else {
        return Ok(result("nothing", 0, 0., 0., ""));
    };
    let site = host_of(&str_or_empty(&doc["context"]["site"]));
    if site.is_empty() {
        return Ok(result("nothing", 0, 0., 0., ""));
    }
    // Competitors with Google search data switched off in What to track are left out.
    let off: Vec<String> = sqlx::query_scalar(
        "select domain from competitor_watch where company_id = $1 and not track_search",
    )
    .bind(company)
    .fetch_all(&c.db)
    .await
    .unwrap_or_default();
    let rivals: Vec<String> = competitors_on(&doc)
        .into_iter()
        .filter(|d| !d.is_empty() && *d != site && !off.contains(d))
        .collect();
    let markets = match o.markets.as_ref().filter(|m| !m.is_empty()) {
        // Asked for by name (a competitor watched in one country): that country.
        Some(asked) => asked
            .iter()
            .map(|m| crate::market::place(m, "").map(|p| p.name.to_owned()))
            .collect::<Result<Vec<_>, _>>(),
        None => competitor_market(&doc).map(|m| vec![m]),
    };
    // No country set, or one we don't know: nothing is read, and the run says why.
    let markets = match markets {
        Ok(m) => m,
        Err(ask) => {
            let mut r = result("failed", 0, 0., 0., &ask);
            r["error"] = json!(ask);
            return Ok(r);
        }
    };
    let want: Vec<String> = match o.domains.as_ref().filter(|d| !d.is_empty()) {
        Some(d) => d.iter().map(|x| host_of(x)).collect(),
        None => std::iter::once(site.clone()).chain(rivals).collect(),
    };
    let mut pairs: Vec<(String, String, bool)> = markets
        .iter()
        .flat_map(|m| want.iter().map(|d| (m.clone(), d.clone(), *d == site)))
        .collect();
    // The operation: what this run reads, before what's already read is taken off, so the same run
    // after a restart finds its hold and the pairs it finished.
    let key = {
        let mut ps: Vec<String> = pairs.iter().map(|p| format!("{}|{}", p.0, p.1)).collect();
        ps.sort();
        let rest = format!("{}|{}|{}|{}", o.why, o.force, o.only_new, ps.join(","));
        move |per: &str| format!("competitors|{company}|{per}|{rest}")
    };
    let per = crate::recovery::period_for(&c.db, &key).await.map_err(e)?;
    let op_key = key(&per);
    if !o.force {
        // onlyNew (the daily fill): sites read last month wait for the monthly refresh instead.
        let periods = if o.only_new {
            vec![per.clone(), prev_period(&per)]
        } else {
            vec![per.clone()]
        };
        let have: Vec<String> = sqlx::query_scalar(
            "select market || '|' || domain from competitor_snapshots where company_id = $1 and period = any($2::text[])",
        )
        .bind(company)
        .bind(&periods)
        .fetch_all(&c.db)
        .await
        .map_err(e)?;
        pairs.retain(|p| !have.contains(&format!("{}|{}", p.0, p.1)));
    }
    let Some(mut op) = crate::recovery::Op::begin(&c.db, &op_key, company, "competitors")
        .await
        .map_err(e)?
    else {
        return Ok(result("nothing", 0, 0., 0., "Already running"));
    };
    // A forced re-read interrupted by a restart: the pairs it already re-read aren't bought again.
    pairs.retain(|p| !op.is_done(&format!("{}|{}", p.0, p.1)));
    let done_before: Vec<(String, String)> = op
        .done
        .iter()
        .filter_map(|u| u.split_once('|'))
        .map(|(m, d)| (m.to_owned(), d.to_owned()))
        .collect();
    // Your own site from Search Console: not ported (see the module note); the paid read covers it.
    if pairs.is_empty() && op.hold.is_none() {
        op.finish().await;
        return Ok(result("done", 1, 0., 0., "Your site from Search Console"));
    }
    let user = o
        .user_id
        .clone()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "system".into());
    let hold = match op.hold.clone() {
        // Adopted after a restart: one hold for the whole operation.
        Some(h) => h,
        None => {
            let r = op
                .hold_new(
                    gtm_engine::ledger::Reserve {
                        company,
                        user: &user,
                        agent: "search",
                        action_key: "search.competitor_research",
                        units: pairs.len() as f64,
                        reference: &format!("competitors:{per}:{}", o.why),
                        credits: None,
                        why: &o.why,
                    },
                    c.credits,
                )
                .await;
            match r {
                Ok(h) => h,
                Err(err) => {
                    op.pause().await;
                    return Err(err.to_string());
                }
            }
        }
    };
    let company_name = str_or_empty(&doc["context"]["company"]);
    let (_, done, nonbrand_kw, mut read) =
        match research_pairs(c, company, &o, &pairs, &per, &company_name, &mut op).await {
            Ok(x) => x,
            Err(err) => {
                end_progress(&c.db, company, "competitors", "failed").await;
                // Refunded when nothing finished; else kept for the retry (or the sweep) to settle.
                if op.done.is_empty() && op.usd_done <= 0. {
                    c.refund(&hold).await;
                    op.finish().await;
                } else {
                    op.pause().await;
                }
                return Err(err);
            }
        };
    let done = done + done_before.len();
    read.splice(0..0, done_before);
    // The whole operation's cost, pairs finished before a restart included.
    let usd = (op.usd_done * 1e6).round() / 1e6;
    end_progress(
        &c.db,
        company,
        "competitors",
        if done > 0 { "done" } else { "failed" },
    )
    .await;
    if done == 0 {
        c.refund(&hold).await;
        op.finish().await;
        let mut r = result("failed", 0, 0., usd, "");
        r["error"] = json!("Couldn't read competitors this time. We'll try again tomorrow.");
        return Ok(r);
    }
    let mut domains: Vec<&str> = vec![];
    let mut mk: Vec<&str> = vec![];
    for (m, d) in &read {
        if !domains.contains(&d.as_str()) {
            domains.push(d);
        }
        if !mk.contains(&m.as_str()) {
            mk.push(m);
        }
    }
    let sites = domains.len();
    let note = format!(
        "{sites} site{} · {} · {} non-brand keywords",
        if sites == 1 { "" } else { "s" },
        mk.join(", "),
        thousands(nonbrand_kw as i64)
    );
    // Real cost only; a run that cost nothing takes nothing.
    let settled = c
        .settle(&hold, usd, (usd <= 0.).then_some(0.), Some(&note))
        .await
        .map_err(|e| e.to_string());
    if let Err(err) = settled {
        op.pause().await;
        return Err(err);
    }
    let credits = credits_of(&c.db, &hold).await;
    // Ask AI and site structure follow the new research (company writer, no data cost): queued, so a restart carries
    // them on from the saved research.
    if o.why != "triggered" && !std::env::var("SKIP_ASK_READ").is_ok_and(|v| !v.is_empty()) {
        // Queued before the operation is let go: a failure here leaves the run to be retried, not the follow-ups lost.
        if let Err(err) = super::follow::queue(&c.db, company, &user, &o.why).await {
            op.pause().await;
            return Err(err.to_string());
        }
    }
    op.finish().await;
    Ok(result("done", sites, credits, usd, &note))
}

type PairsOut = (f64, usize, usize, Vec<(String, String)>);

async fn research_pairs(
    c: &Comp,
    company: &str,
    o: &ResearchOpts,
    pairs: &[(String, String, bool)],
    per: &str,
    company_name: &str,
    op: &mut crate::recovery::Op,
) -> Result<PairsOut, String> {
    let e = |e: sqlx::Error| e.to_string();
    let day = op.day.clone();
    // Linking sites once a month per site: reuse this month's figure if another market already has it.
    let mut links: Vec<(String, Value, Value)> = sqlx::query_as::<_, (String, Value)>(
        "select distinct on (domain) domain, metrics from competitor_snapshots where company_id = $1 and period = $2 and (metrics->>'refDomains') is not null",
    )
    .bind(company)
    .bind(per)
    .fetch_all(&c.db)
    .await
    .map_err(e)?
    .into_iter()
    .map(|(d, m)| (d, m["refDomains"].clone(), m["authority"].clone()))
    .collect();
    let labels: Vec<String> = pairs.iter().map(|p| format!("{} · {}", p.1, p.0)).collect();
    start_progress(&c.db, company, "competitors", &labels).await;
    let (mut usd, mut done, mut nonbrand_kw) = (0., 0usize, 0usize);
    let mut read = vec![];
    let max = max_run_usd();
    for (pi, (market, domain, mine)) in pairs.iter().enumerate() {
        if usd > max {
            break;
        }
        let usd_before = usd;
        let names = if *mine {
            vec![company_name.to_owned()]
        } else {
            vec![]
        };
        let kw = keywords_for(c, company, market, domain, &names, &day).await;
        usd += kw.usd;
        if !kw.ok {
            // Paid for and found nothing: its cost is kept with the hold before the next pair.
            op.progress(kw.usd, None).await.map_err(e)?;
            continue;
        }
        let have = links.iter().position(|l| l.0 == *domain);
        let (refs, auth) = match have {
            Some(i) if !o.force => (links[i].1.clone(), links[i].2.clone()),
            _ => {
                let (u, r, a) =
                    links_for(c, company, domain, if o.force { &day } else { per }).await;
                usd += u;
                links.retain(|l| l.0 != *domain);
                links.push((domain.clone(), r.clone(), a.clone()));
                (r, a)
            }
        };
        let mut metrics = kw.metrics;
        metrics.insert("refDomains".into(), refs);
        metrics.insert("authority".into(), auth);
        nonbrand_kw += kw.nonbrand_rows;
        sqlx::query(
            "insert into competitor_snapshots (company_id, market, domain, period, mine, metrics, keywords, pages, cost_usd, why, at)
               values ($1,$2,$3,$4,$5,$6::jsonb,$7::jsonb,$8::jsonb,$9,$10,now())
               on conflict (company_id, market, domain, period) do update set mine = excluded.mine, metrics = excluded.metrics, keywords = excluded.keywords,
                 pages = excluded.pages, cost_usd = competitor_snapshots.cost_usd + excluded.cost_usd, why = excluded.why, at = now()",
        )
        .bind(company)
        .bind(market)
        .bind(domain)
        .bind(per)
        .bind(*mine)
        .bind(Value::Object(metrics))
        .bind(Value::Array(kw.rows))
        .bind(Value::Array(kw.pages))
        .bind(kw.usd)
        .bind(&o.why)
        .execute(&c.db)
        .await
        .map_err(e)?;
        // Saved with what it cost before the next pair.
        let pair_usd = usd - usd_before;
        op.progress(pair_usd, Some(&format!("{market}|{domain}")))
            .await
            .map_err(e)?;
        done += 1;
        read.push((market.clone(), domain.clone()));
        step_done(&c.db, company, "competitors", pi).await;
    }
    Ok((usd, done, nonbrand_kw, read))
}

/// Companies with a Search workspace that aren't paused.
pub async fn live_companies(db: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select s.company_id from company_state s join workspaces w on w.id::text = s.company_id where s.key = 'search' and not w.paused",
    )
    .fetch_all(db)
    .await
}

/// Node `tickCompetitorResearch(kind)`: kind = fill | monthly. Daily: fill any (market, site) without a snapshot this
/// month; the monthly run only on days 1–7.
pub async fn tick_competitor_research(c: &Comp, kind: &str) -> Result<Vec<Value>, String> {
    use chrono::Datelike;
    tick_competitor_research_on(c, kind, chrono::Utc::now().day()).await
}
/// The tick with today's day of the month given (tests).
pub async fn tick_competitor_research_on(
    c: &Comp,
    kind: &str,
    day_of_month: u32,
) -> Result<Vec<Value>, String> {
    if kind == "monthly" && day_of_month > 7 {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for id in live_companies(&c.db).await.map_err(|e| e.to_string())? {
        // Only companies whose own data is connected (one company's key never runs another's research).
        if !c.net().data_connected(&id) {
            continue;
        }
        let o = ResearchOpts {
            why: if kind == "monthly" {
                "monthly"
            } else {
                "setup"
            }
            .into(),
            only_new: kind == "fill",
            ..Default::default()
        };
        match run_competitor_research(c, &id, o).await {
            Ok(r) => out.push(r),
            Err(e) => eprintln!("competitor research {id}: {e}"),
        }
    }
    Ok(out)
}

/// Node `snapshots`: this month's snapshots (or the latest month that has any) and last month's, per market.
pub async fn snapshots(db: &PgPool, company: &str) -> Result<Value, sqlx::Error> {
    let latest: Option<String> =
        sqlx::query_scalar("select max(period) from competitor_snapshots where company_id = $1")
            .bind(company)
            .fetch_one(db)
            .await?;
    let Some(latest) = latest else {
        return Ok(json!({ "period": null, "previous": null, "rows": [], "prev": [] }));
    };
    let prev = prev_period(&latest);
    let all: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (select market, domain, period, mine, metrics, keywords, pages, to_char(at, 'YYYY-MM-DD') as at, why
           from competitor_snapshots where company_id = $1 and period in ($2, $3)) t",
    )
    .bind(company)
    .bind(&latest)
    .bind(&prev)
    .fetch_all(db)
    .await?;
    let (rows, older): (Vec<Value>, Vec<Value>) =
        all.into_iter().partition(|x| x["period"] == json!(latest));
    Ok(json!({ "period": latest, "previous": prev, "rows": rows, "prev": older }))
}
