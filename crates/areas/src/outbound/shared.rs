//! Shared sources and benchmarks across workspaces (Node `outbound/shared.ts`). Records are anonymous per (market,
//! source): `who` is a salted hash of (workspace, market, source). Nothing is shown until 3+ OTHER workspaces
//! contributed. Turning sharing off deletes this workspace's records. Mock data seeds rows flagged `seed`.

use super::registries::{state_of, strings};
use super::{Result, fmt, is_mock, s};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const MIN_SENDERS: usize = 3;
pub const MIN_EMAILED: f64 = 100.;

fn salt() -> String {
    std::env::var("SHARED_SALT")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "gtme-shared-v1".into())
}
fn hx(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))[..32].to_owned()
}
fn hn(s: &str) -> u64 {
    u64::from_str_radix(&hx(s)[..8], 16).unwrap_or(0)
}
fn cap(s: &str) -> String {
    static W: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\b\w").expect("re"));
    W.replace(s, |c: &regex::Captures| c[0].to_uppercase())
        .into_owned()
}
pub fn seed_on() -> bool {
    is_mock() && std::env::var("SHARED_DEMO").as_deref() != Ok("off")
}

// ---- Market and source keys ---------------------------------------------------------------------------------------
fn word_key(w: &str) -> String {
    let same = |w: &str| -> Option<&'static str> {
        Some(match w {
            "dentist" | "dentistry" => "dental",
            "orthodontist" | "orthodontics" => "orthodontic",
            "lawyer" | "attorney" | "law" => "legal",
            "accountant" | "cpa" | "bookkeeping" => "accounting",
            "physician" | "doctor" | "medicine" => "medical",
            "vet" | "veterinarian" => "veterinary",
            "realtor" | "realty" => "real estate",
            "contractor" => "contracting",
            "plumber" => "plumbing",
            "roofer" => "roofing",
            "saas" => "software",
            "fintech" => "financial",
            "insurer" => "insurance",
            "chiropractor" => "chiropractic",
            _ => return None,
        })
    };
    if let Some(x) = same(w) {
        return x.into();
    }
    let ends = ["ss", "us", "is", "ics"].iter().any(|e| w.ends_with(e));
    let one = if w.chars().count() > 3 && w.ends_with('s') && !ends {
        &w[..w.len() - 1]
    } else {
        w
    };
    same(one).map_or_else(|| one.to_owned(), str::to_owned)
}

pub fn industry_key(b: &Value) -> String {
    static GENERIC: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"\b(firms?|companies|company|businesses|business|practices?|providers?|agencies|agency|owners?|and|the|of|in|services?|industry)\b").expect("re")
    });
    static OTHER: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new("[^a-z0-9 ]").expect("re"));
    let first = b["industries"].get(0).map(s).unwrap_or_default();
    let raw = if first.is_empty() {
        s(&b["niche"])
    } else {
        first
    }
    .to_lowercase();
    let raw = raw.replace('&', " ");
    let raw = OTHER.replace_all(&raw, " ");
    let raw = GENERIC.replace_all(&raw, " ");
    let mut seen: Vec<String> = vec![];
    for w in raw
        .split(js::is_ws)
        .filter(|w| !w.is_empty() && !matches!(*w, "b2b" | "b2c" | "smb" | "smbs"))
        .map(word_key)
    {
        if !seen.contains(&w) {
            seen.push(w);
        }
    }
    let k = js::slice(&seen.join(" "), 40);
    if k.is_empty() { "general".into() } else { k }
}

fn country_key(locations: &[String], st: Option<&str>) -> String {
    static C: LazyLock<Vec<(regex::Regex, &str)>> = LazyLock::new(|| {
        [
            (
                r"(?i)^(us|usa|u\.?s\.?a?\.?|united states( of america)?|america)$",
                "us",
            ),
            (
                r"(?i)^(uk|u\.?k\.?|united kingdom|great britain|england|britain)$",
                "uk",
            ),
            (r"(?i)^canada$", "ca"),
            (r"(?i)^australia$", "au"),
            (r"(?i)^india$", "in"),
            (r"(?i)^germany$", "de"),
            (r"(?i)^france$", "fr"),
            (r"(?i)^(ireland)$", "ie"),
        ]
        .into_iter()
        .map(|(r, c)| (regex::Regex::new(r).expect("re"), c))
        .collect()
    });
    if st.is_some() {
        return "us".into();
    }
    for l in locations {
        let t = js::trim(l);
        for (re, c) in C.iter() {
            if re.is_match(t) {
                return (*c).into();
            }
        }
    }
    let first = locations
        .first()
        .map(|l| l.to_lowercase())
        .unwrap_or_default();
    let k: String = first
        .chars()
        .filter(|c| c.is_ascii_lowercase() || *c == ' ')
        .collect();
    let k = js::slice(js::trim(&k), 30);
    if k.is_empty() { "any".into() } else { k }
}

fn state_key(b: &Value) -> Option<&'static str> {
    if let Some(s) = state_of(&strings(&b["locations"]), &[]) {
        return Some(s);
    }
    let states: Vec<Option<&str>> = strings(&b["places"])
        .iter()
        .map(|p| state_of(std::slice::from_ref(p), &[]))
        .collect();
    (!states.is_empty() && states.iter().all(|s| s.is_some() && *s == states[0]))
        .then(|| states[0])
        .flatten()
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketKey {
    pub key: String,
    pub broad: String,
    pub label: String,
    pub broad_label: String,
}
impl MarketKey {
    pub fn json(&self) -> Value {
        json!({ "key": self.key, "broad": self.broad, "label": self.label, "broad_label": self.broad_label })
    }
}
/// A breakdown's market: `{industries, niche, locations, places}`.
pub fn market_of(b: &Value) -> MarketKey {
    let st = state_key(b);
    let ind = industry_key(b);
    let c = country_key(&strings(&b["locations"]), st);
    let broad = format!("{ind}|{c}");
    let country = if c.encode_utf16().count() <= 3 {
        c.to_uppercase()
    } else {
        cap(&c)
    };
    MarketKey {
        key: st.map_or_else(
            || broad.clone(),
            |st| format!("{broad}|{}", st.to_lowercase()),
        ),
        broad: broad.clone(),
        label: format!("{} · {}", cap(&ind), st.map_or(country.as_str(), |s| s)),
        broad_label: format!("{} · {country}", cap(&ind)),
    }
}
fn level_label(m: &MarketKey, broad: bool) -> &str {
    if broad { &m.broad_label } else { &m.label }
}

fn pageless(p: &str) -> String {
    static PAGE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)/page/\d+/?$").expect("re"));
    PAGE.replace(p, "").trim_end_matches('/').to_owned()
}
/// Directories and registries by host+path (no query, no page); Maps and shared databases by their kind.
pub fn source_key(src: &Value) -> String {
    match src["kind"].as_str() {
        Some("maps") => return "maps".into(),
        Some("database") => return "database".into(),
        _ => {}
    }
    let raw = if src["origin"].is_null() {
        s(&src["url"])
    } else {
        s(&src["origin"])
    };
    match url::Url::parse(&raw) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("");
            let host = host.strip_prefix("www.").unwrap_or(host);
            format!("{host}{}", pageless(u.path())).to_lowercase()
        }
        Err(_) => String::new(),
    }
}
fn public_of(src: &Value) -> (Option<String>, Option<String>) {
    if src["kind"] != "directory" {
        return (None, None);
    }
    let full = if src["origin"].is_null() {
        s(&src["url"])
    } else {
        s(&src["origin"])
    };
    if src["why"] == "Added by you" {
        let k = source_key(src);
        return if k.is_empty() {
            (None, None)
        } else {
            (Some(format!("https://{k}")), Some(k))
        };
    }
    let url = full.split('#').next().unwrap_or("").to_owned();
    let name = js::slice(&s(&src["name"]), 80);
    (
        Some(url).filter(|u| !u.is_empty()),
        Some(name).filter(|n| !n.is_empty()),
    )
}
fn who_of(ws: &str, broad: &str, part: &str) -> String {
    hx(&format!("{}|{ws}|{broad}|{part}", salt()))
}

// ---- What this workspace measured ---------------------------------------------------------------------------------
#[derive(Default)]
struct Tally {
    emailed: HashSet<String>,
    replied: HashSet<String>,
    leads: HashSet<String>,
    bounced: HashSet<String>,
}
#[derive(Debug, Clone)]
pub struct OwnSource {
    pub market: MarketKey,
    pub key: String,
    pub kind: String,
    pub url: Option<String>,
    pub name: Option<String>,
    pub pulls: i64,
    pub rows: i64,
    pub with_site: i64,
    pub emailed: i64,
    pub leads: i64,
    pub bounces: i64,
}
#[derive(Debug, Clone)]
pub struct OwnBench {
    pub market: MarketKey,
    pub emailed: f64,
    pub replies: f64,
    pub leads: f64,
    pub bounces: f64,
}

struct Outcomes {
    real: bool,
    rep: HashSet<String>,
    pos: HashSet<String>,
    bnc: HashSet<String>,
}
async fn outcomes(db: &PgPool, ws: &str) -> Result<Outcomes> {
    let mut o = Outcomes {
        real: super::metrics::has_real_events(db, ws).await?,
        rep: HashSet::new(),
        pos: HashSet::new(),
        bnc: HashSet::new(),
    };
    if !o.real {
        return Ok(o);
    }
    let ev: Vec<(Option<String>, String)> = sqlx::query_as(
        "select lower(email), kind from outbound_events where workspace_id::text = $1 and kind in ('reply','interest','bounce') and email is not null",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let pos: Vec<Option<String>> = sqlx::query_scalar(
        "select lower(email) from outbound_replies where workspace_id::text = $1 and intent = any($2)",
    )
    .bind(ws)
    .bind(super::metrics::POSITIVE.map(String::from).to_vec())
    .fetch_all(db)
    .await?;
    o.pos = pos.into_iter().flatten().collect();
    for (e, kind) in ev {
        let e = e.unwrap_or_default();
        if kind == "bounce" {
            o.bnc.insert(e);
        } else {
            o.rep.insert(e.clone());
            if kind == "interest" {
                o.pos.insert(e);
            }
        }
    }
    Ok(o)
}
impl Outcomes {
    fn add(&self, t: &mut Tally, email: &str) {
        t.emailed.insert(email.into());
        if !self.real {
            return;
        }
        if self.rep.contains(email) {
            t.replied.insert(email.into());
        }
        if self.pos.contains(email) {
            t.leads.insert(email.into());
        }
        if self.bnc.contains(email) {
            t.bounced.insert(email.into());
        }
    }
}

/// Per source and per market, from this workspace's plans and sends.
pub async fn measure(db: &PgPool, ws: &str) -> Result<(Vec<OwnSource>, Vec<OwnBench>)> {
    let plans: Vec<(Value, Value, Option<String>)> = sqlx::query_as(
        "select coalesce(breakdown, '{}'::jsonb), coalesce(sources, '[]'::jsonb), table_id::text from list_plans where workspace_id::text = $1 order by created_at",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let sends: Vec<(String, String, String)> = sqlx::query_as(
        "select s.row_id::text, s.table_id::text, lower(s.email) from sends s join tables t on t.id = s.table_id where t.workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let out = outcomes(db, ws).await?;
    let mut by_row: HashMap<&str, Vec<&str>> = HashMap::new();
    for (row, _, email) in &sends {
        by_row.entry(row).or_default().push(email);
    }
    let mut bench_order: Vec<String> = vec![];
    let mut benches: HashMap<String, (MarketKey, Tally)> = HashMap::new();
    let mut bench = |m: &MarketKey| -> String {
        if !benches.contains_key(&m.key) {
            bench_order.push(m.key.clone());
            benches.insert(m.key.clone(), (m.clone(), Tally::default()));
        }
        m.key.clone()
    };
    let mut sources = vec![];
    let mut plan_tables: HashSet<String> = HashSet::new();
    let mut adds: Vec<(String, Vec<String>)> = vec![];
    for (breakdown, srcs, table) in &plans {
        let m = market_of(breakdown);
        let bk = bench(&m);
        let Some(table) = table else { continue };
        plan_tables.insert(table.clone());
        let rows: Vec<(String, Option<String>, Option<String>, bool)> = sqlx::query_as(
            "select id::text, data->>'listed_in', data->>'source', coalesce(data->>'domain','') <> '' from rows where table_id::text = $1",
        )
        .bind(table)
        .fetch_all(db)
        .await?;
        let mut emails = vec![];
        for r in &rows {
            for e in by_row.get(r.0.as_str()).into_iter().flatten() {
                emails.push((*e).to_owned());
            }
        }
        adds.push((bk, emails));
        for src in srcs.as_array().into_iter().flatten() {
            if src["status"] != "pulled" && !js::truthy(&src["pulled"]) {
                continue;
            }
            let key = source_key(src);
            if key.is_empty() {
                continue;
            }
            let kind = s(&src["kind"]);
            let name = s(&src["name"]);
            let mine: Vec<&(String, Option<String>, Option<String>, bool)> = rows
                .iter()
                .filter(|r| match kind.as_str() {
                    "database" => r.2.as_deref() == Some("Shared database"),
                    "maps" => r.1.as_deref() == Some("Google Maps"),
                    _ => r.1.as_deref() == Some(name.as_str()) && !src["name"].is_null(),
                })
                .collect();
            let mut t = Tally::default();
            for r in &mine {
                for e in by_row.get(r.0.as_str()).into_iter().flatten() {
                    out.add(&mut t, e);
                }
            }
            let (url, pname) = public_of(src);
            let pulls = src["pulls"].as_f64().map_or(1, |p| p as i64);
            sources.push(OwnSource {
                market: m.clone(),
                key,
                kind,
                url,
                name: pname,
                pulls,
                rows: mine.len() as i64,
                with_site: mine.iter().filter(|r| r.3).count() as i64,
                emailed: t.emailed.len() as i64,
                leads: t.leads.len() as i64,
                bounces: t.bounced.len() as i64,
            });
        }
    }
    let rest: Vec<&str> = sends
        .iter()
        .filter(|(_, t, _)| !plan_tables.contains(t))
        .map(|x| x.2.as_str())
        .collect();
    if !rest.is_empty() {
        let icp: Option<Value> =
            sqlx::query_scalar("select icp from outbound_settings where workspace_id::text = $1")
                .bind(ws)
                .fetch_optional(db)
                .await?;
        let icp = icp.unwrap_or_default();
        if icp["industries"].as_array().is_some_and(|a| !a.is_empty()) {
            let m = market_of(
                &json!({ "industries": icp["industries"], "niche": "", "locations": icp.get("countries").cloned().unwrap_or(json!([])), "places": [] }),
            );
            let bk = bench(&m);
            adds.push((bk, rest.iter().map(|x| (*x).to_owned()).collect()));
        }
    }
    for (k, emails) in adds {
        let t = &mut benches.get_mut(&k).expect("bench").1;
        for e in emails {
            out.add(t, &e);
        }
    }
    let bench = bench_order
        .iter()
        .map(|k| {
            let (m, t) = &benches[k];
            OwnBench {
                market: m.clone(),
                emailed: t.emailed.len() as f64,
                replies: t.replied.len() as f64,
                leads: t.leads.len() as f64,
                bounces: t.bounced.len() as f64,
            }
        })
        .collect();
    Ok((sources, bench))
}

pub async fn sharing(db: &PgPool, ws: &str) -> Result<bool> {
    let st: Option<Value> =
        sqlx::query_scalar("select setup from outbound_settings where workspace_id::text = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?;
    Ok(st.is_none_or(|s| s["share_sources"] != false))
}

/// Write (or refresh) this workspace's anonymous records. Off: delete them instead.
pub async fn contribute(db: &PgPool, ws: &str) -> Result<Value> {
    let (sources, bench) = measure(db, ws).await?;
    if !sharing(db, ws).await? {
        purge(db, ws, &sources, &bench).await?;
        return Ok(json!({ "shared": false, "sources": 0, "markets": 0 }));
    }
    for x in &sources {
        sqlx::query(
            "insert into shared_sources (market, source_key, who, kind, url, name, pulls, rows_found, with_site, emailed, leads, bounces)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
             on conflict (market, source_key, who) do update set kind = excluded.kind, url = coalesce(excluded.url, shared_sources.url), name = coalesce(excluded.name, shared_sources.name),
               pulls = excluded.pulls, rows_found = excluded.rows_found, with_site = excluded.with_site, emailed = excluded.emailed, leads = excluded.leads, bounces = excluded.bounces, updated_at = now()",
        )
        .bind(&x.market.key)
        .bind(&x.key)
        .bind(who_of(ws, &x.market.broad, &x.key))
        .bind(&x.kind)
        .bind(&x.url)
        .bind(&x.name)
        .bind(x.pulls as i32)
        .bind(x.rows as i32)
        .bind(x.with_site as i32)
        .bind(x.emailed as i32)
        .bind(x.leads as i32)
        .bind(x.bounces as i32)
        .execute(db)
        .await?;
    }
    for b in &bench {
        sqlx::query(
            "insert into shared_benchmarks (market, who, emailed, replies, leads, bounces) values ($1,$2,$3,$4,$5,$6)
             on conflict (market, who) do update set emailed = excluded.emailed, replies = excluded.replies, leads = excluded.leads, bounces = excluded.bounces, updated_at = now()",
        )
        .bind(&b.market.key)
        .bind(who_of(ws, &b.market.broad, "bench"))
        .bind(b.emailed as i32)
        .bind(b.replies as i32)
        .bind(b.leads as i32)
        .bind(b.bounces as i32)
        .execute(db)
        .await?;
    }
    Ok(json!({ "shared": true, "sources": sources.len(), "markets": bench.len() }))
}
/// Contribute without failing the caller.
pub async fn contribute_quietly(db: &PgPool, ws: &str) {
    let _ = contribute(db, ws).await;
}

async fn purge(db: &PgPool, ws: &str, sources: &[OwnSource], bench: &[OwnBench]) -> Result<()> {
    for x in sources {
        sqlx::query(
            "delete from shared_sources where market = $1 and source_key = $2 and who = $3",
        )
        .bind(&x.market.key)
        .bind(&x.key)
        .bind(who_of(ws, &x.market.broad, &x.key))
        .execute(db)
        .await?;
    }
    for b in bench {
        sqlx::query("delete from shared_benchmarks where market = $1 and who = $2")
            .bind(&b.market.key)
            .bind(who_of(ws, &b.market.broad, "bench"))
            .execute(db)
            .await?;
    }
    Ok(())
}
pub async fn set_sharing(db: &PgPool, ws: &str, on: bool) -> Result<Value> {
    let mut m = Map::new();
    m.insert("share_sources".into(), json!(on));
    super::settings::save_setup(db, ws, m).await?;
    contribute(db, ws).await
}

// ---- Reading others' figures --------------------------------------------------------------------------------------
async fn bench_rows(
    db: &PgPool,
    m: &MarketKey,
    broad: bool,
) -> Result<Vec<(String, f64, f64, f64, f64)>> {
    Ok(sqlx::query_as(
        "select who, emailed::float8, replies::float8, leads::float8, bounces::float8 from shared_benchmarks
          where (market = $1 or ($2 and (market = $3 or market like $3 || '|%'))) and (not seed or $4)",
    )
    .bind(&m.key)
    .bind(broad)
    .bind(&m.broad)
    .bind(seed_on())
    .fetch_all(db)
    .await?)
}
async fn level(db: &PgPool, ws: &str, m: &MarketKey) -> Result<(bool, usize)> {
    let me = who_of(ws, &m.broad, "bench");
    for broad in [false, true] {
        let senders = bench_rows(db, m, broad)
            .await?
            .into_iter()
            .filter(|r| r.0 != me)
            .map(|r| r.0)
            .collect::<HashSet<_>>()
            .len();
        if senders >= MIN_SENDERS || broad {
            return Ok((broad, senders));
        }
    }
    Ok((true, 0))
}

#[derive(Debug, Clone)]
pub struct SourceStat {
    pub key: String,
    pub kind: String,
    pub url: Option<String>,
    pub name: Option<String>,
    pub users: usize,
    pub emailers: usize,
    pub rows: i64,
    pub site_pct: Option<f64>,
    pub pcpl: Option<f64>,
    pub emailed: i64,
    pub leads: i64,
}
pub struct SharedView {
    pub market: String,
    pub senders: usize,
    pub stats: Vec<SourceStat>,
}
impl SharedView {
    fn get(&self, k: &str) -> Option<&SourceStat> {
        self.stats.iter().find(|s| s.key == k)
    }
}

pub async fn source_stats(
    db: &PgPool,
    ws: &str,
    b: &Value,
    seed_with: &[Value],
) -> Result<SharedView> {
    let m = market_of(b);
    if seed_on() {
        seed_demo(db, &m, seed_with).await?;
    }
    let (broad, senders) = level(db, ws, &m).await?;
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        i32,
        i32,
        i32,
        i32,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "select source_key, who, kind, url, name, rows_found, with_site, emailed, leads from shared_sources
          where (market = $1 or ($2 and (market = $3 or market like $3 || '|%'))) and (not seed or $4)",
    )
    .bind(&m.key)
    .bind(broad)
    .bind(&m.broad)
    .bind(seed_on())
    .fetch_all(db)
    .await?;
    struct Acc {
        st: SourceStat,
        who: HashSet<String>,
        em: HashSet<String>,
        with: i64,
    }
    let mut order: Vec<String> = vec![];
    let mut acc: HashMap<String, Acc> = HashMap::new();
    for (key, who, kind, url, name, rows_found, with_site, emailed, leads) in rows {
        if who == who_of(ws, &m.broad, &key) {
            continue;
        }
        if !acc.contains_key(&key) {
            order.push(key.clone());
        }
        let a = acc.entry(key.clone()).or_insert_with(|| Acc {
            st: SourceStat {
                key: key.clone(),
                kind: kind.clone(),
                url: url.clone(),
                name: name.clone(),
                users: 0,
                emailers: 0,
                rows: 0,
                site_pct: None,
                pcpl: None,
                emailed: 0,
                leads: 0,
            },
            who: HashSet::new(),
            em: HashSet::new(),
            with: 0,
        });
        a.who.insert(who.clone());
        if emailed > 0 {
            a.em.insert(who);
        }
        a.st.rows += i64::from(rows_found);
        a.with += i64::from(with_site);
        a.st.emailed += i64::from(emailed);
        a.st.leads += i64::from(leads);
        if a.st.url.is_none() {
            a.st.url = url;
        }
        if a.st.name.is_none() {
            a.st.name = name;
        }
    }
    let stats = order
        .into_iter()
        .map(|k| {
            let a = acc.remove(&k).expect("acc");
            let (users, emailers) = (a.who.len(), a.em.len());
            if users < MIN_SENDERS {
                return SourceStat {
                    url: None,
                    name: None,
                    users,
                    emailers: 0,
                    rows: 0,
                    site_pct: None,
                    pcpl: None,
                    emailed: 0,
                    leads: 0,
                    ..a.st
                };
            }
            let ok = emailers >= MIN_SENDERS;
            let site_pct =
                (a.st.rows != 0).then(|| js::round(100. * a.with as f64 / a.st.rows as f64));
            let pcpl =
                (ok && a.st.leads > 0).then(|| js::round(a.st.emailed as f64 / a.st.leads as f64));
            SourceStat {
                users,
                emailers,
                emailed: if ok { a.st.emailed } else { 0 },
                leads: if ok { a.st.leads } else { 0 },
                site_pct,
                pcpl,
                ..a.st
            }
        })
        .collect();
    Ok(SharedView {
        market: level_label(&m, broad).to_owned(),
        senders,
        stats,
    })
}

/// "Few / Some / Most senders use this" from counts once 3+ other senders planned in this market; a guess before.
pub fn tag_of(src: &Value, v: &SharedView) -> (Value, Value) {
    let st = v.get(&source_key(src));
    if v.senders < MIN_SENDERS {
        return (
            src["uniq"].clone(),
            json!({ "real": false, "users": 0, "senders": v.senders, "pcpl": null, "site_pct": null, "tip": format!("Our guess until {MIN_SENDERS} senders in this market have planned lists"), "pcpl_tip": null }),
        );
    }
    let users = st.map_or(0, |s| s.users);
    let share = users as f64 / v.senders as f64;
    let uniq = if share >= 0.5 {
        "most"
    } else if share >= 0.2 {
        "some"
    } else {
        "few"
    };
    let tip = if users >= MIN_SENDERS {
        format!(
            "{} of {} senders in {} pulled it{}",
            fmt(users as f64),
            fmt(v.senders as f64),
            v.market,
            st.and_then(|s| s.site_pct)
                .map_or(String::new(), |p| format!(
                    " · {}% of rows had a website",
                    js::num_str(p)
                ))
        )
    } else {
        format!(
            "Under {MIN_SENDERS} of {} senders in {} pulled it",
            fmt(v.senders as f64),
            v.market
        )
    };
    let pcpl = st.and_then(|s| s.pcpl);
    let pcpl_tip = match (pcpl, st) {
        (Some(p), Some(s)) if p != 0. => json!(format!(
            "{} senders emailed {} people from it and got {} leads. Anonymous counts only",
            fmt(s.emailers as f64),
            fmt(s.emailed as f64),
            fmt(s.leads as f64)
        )),
        _ => Value::Null,
    };
    (
        json!(uniq),
        json!({
            "real": true, "users": if users >= MIN_SENDERS { users } else { 0 }, "senders": v.senders, "pcpl": pcpl.map_or(Value::Null, js::jnum),
            "site_pct": if users >= MIN_SENDERS { st.and_then(|s| s.site_pct).map_or(Value::Null, js::jnum) } else { Value::Null },
            "tip": tip, "pcpl_tip": pcpl_tip,
        }),
    )
}

/// Label every source, best shared results first (shared databases stay last). Optionally reorders.
pub async fn rank_sources(
    db: &PgPool,
    ws: &str,
    b: &Value,
    sources: &[Value],
    reorder: bool,
) -> Result<(Vec<Value>, SharedView)> {
    let v = source_stats(db, ws, b, sources).await?;
    let mut tagged: Vec<Value> = sources
        .iter()
        .map(|x| {
            let (uniq, shared) = tag_of(x, &v);
            let mut o = x.as_object().cloned().unwrap_or_default();
            // A null `uniq` is the source's own (absent stays absent).
            if !uniq.is_null() {
                o.insert("uniq".into(), uniq);
            }
            o.insert("shared".into(), shared);
            Value::Object(o)
        })
        .collect();
    if reorder {
        let score = |x: &Value| -> f64 {
            if x["kind"] == "database" {
                return 9.;
            }
            if let Some(p) = x["shared"]["pcpl"].as_f64().filter(|p| *p != 0.) {
                return p / 1e6;
            }
            match x["shared"]["users"].as_f64().filter(|u| *u != 0.) {
                Some(u) => 1. - u / 1e4,
                None => 2.,
            }
        };
        tagged.sort_by(|a, b| {
            score(a)
                .partial_cmp(&score(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    Ok((tagged, v))
}

/// Pages other senders in this market pulled (3+ of them) that this plan doesn't have.
pub fn suggestions_for(sources: &[Value], v: &SharedView) -> Vec<Value> {
    let have: HashSet<String> = sources.iter().map(source_key).collect();
    let mut xs: Vec<&SourceStat> = v
        .stats
        .iter()
        .filter(|s| {
            s.kind == "directory"
                && s.users >= MIN_SENDERS
                && s.url.is_some()
                && !have.contains(&s.key)
        })
        .collect();
    xs.sort_by(|a, b| {
        a.pcpl
            .unwrap_or(1e9)
            .partial_cmp(&b.pcpl.unwrap_or(1e9))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.users.cmp(&a.users))
    });
    xs.into_iter()
        .take(3)
        .map(|s| {
            json!({
                "url": s.url, "name": s.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| s.key.clone()), "users": s.users, "pcpl": s.pcpl.map_or(Value::Null, js::jnum),
                "tip": format!("{} senders in {} pulled it{}", fmt(s.users as f64), v.market, s.pcpl.filter(|p| *p != 0.).map_or(String::new(), |p| format!(" · 1 lead per {} for them", fmt(p)))),
            })
        })
        .collect()
}

// ---- Benchmarks ---------------------------------------------------------------------------------------------------
fn median(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let i = s.len() / 2;
    Some(if s.len() % 2 == 1 {
        s[i]
    } else {
        (s[i - 1] + s[i]) / 2.
    })
}
struct Four {
    emailed: f64,
    reply_rate: f64,
    positive_rate: f64,
    bounce_rate: f64,
    pcpl: Option<f64>,
}
fn four(emailed: f64, replies: f64, leads: f64, bounces: f64) -> Four {
    let r = |a: f64| if emailed != 0. { a / emailed } else { 0. };
    Four {
        emailed,
        reply_rate: r(replies),
        positive_rate: r(leads),
        bounce_rate: r(bounces),
        pcpl: (leads != 0.).then(|| js::round(emailed / leads)),
    }
}
fn four_json(f: &Four) -> Value {
    json!({ "reply_rate": js::jnum(f.reply_rate), "positive_rate": js::jnum(f.positive_rate), "pcpl": f.pcpl.map_or(Value::Null, js::jnum), "bounce_rate": js::jnum(f.bounce_rate), "emailed": js::jnum(f.emailed) })
}

/// Median reply rate, positive rate, contacts per lead and bounce of other senders in this market (3+ with 100+).
pub async fn benchmark_for(
    db: &PgPool,
    ws: &str,
    m: &MarketKey,
    own: Option<&[OwnBench]>,
) -> Result<Option<Value>> {
    if seed_on() {
        seed_demo(db, m, &[]).await?;
    }
    let me = who_of(ws, &m.broad, "bench");
    for broad in [false, true] {
        let mut order: Vec<String> = vec![];
        let mut per: HashMap<String, [f64; 4]> = HashMap::new();
        for (who, e, r, l, b) in bench_rows(db, m, broad).await? {
            if who == me {
                continue;
            }
            if !per.contains_key(&who) {
                order.push(who.clone());
            }
            let x = per.entry(who).or_insert([0.; 4]);
            x[0] += e;
            x[1] += r;
            x[2] += l;
            x[3] += b;
        }
        let ok: Vec<Four> = order
            .iter()
            .map(|w| per[w])
            .filter(|x| x[0] >= MIN_EMAILED)
            .map(|x| four(x[0], x[1], x[2], x[3]))
            .collect();
        if ok.len() < MIN_SENDERS {
            continue;
        }
        let pcpls: Vec<f64> = ok.iter().filter_map(|x| x.pcpl).collect();
        let med = |f: fn(&Four) -> f64| median(&ok.iter().map(f).collect::<Vec<_>>()).unwrap_or(0.);
        let others = Four {
            emailed: js::round(med(|x| x.emailed)),
            reply_rate: med(|x| x.reply_rate),
            positive_rate: med(|x| x.positive_rate),
            bounce_rate: med(|x| x.bounce_rate),
            pcpl: (pcpls.len() >= MIN_SENDERS).then(|| js::round(median(&pcpls).unwrap_or(0.))),
        };
        let measured;
        let own = match own {
            Some(o) => o,
            None => {
                measured = measure(db, ws).await?.1;
                &measured
            }
        };
        let mine: Vec<&OwnBench> = own
            .iter()
            .filter(|b| {
                if broad {
                    b.market.broad == m.broad
                } else {
                    b.market.key == m.key
                }
            })
            .collect();
        let tot = mine.iter().fold([0.; 4], |a, b| {
            [
                a[0] + b.emailed,
                a[1] + b.replies,
                a[2] + b.leads,
                a[3] + b.bounces,
            ]
        });
        let market = level_label(m, broad).to_owned();
        return Ok(Some(json!({
            "market": market, "senders": ok.len(), "others": four_json(&others),
            "mine": if tot[0] != 0. { four_json(&four(tot[0], tot[1], tot[2], tot[3])) } else { Value::Null },
            "tip": format!("Median of {} other senders in {market} with {}+ emailed. Anonymous counts only: no contacts, replies or names leave a workspace", fmt(ok.len() as f64), fmt(MIN_EMAILED)),
        })));
    }
    Ok(None)
}

/// Results: the market this workspace emails most in (its plans, else its ICP).
pub async fn results_benchmark(db: &PgPool, ws: &str) -> Result<Option<Value>> {
    let (_, bench) = measure(db, ws).await?;
    let mut sorted: Vec<&OwnBench> = bench.iter().collect();
    sorted.sort_by(|a, b| {
        b.emailed
            .partial_cmp(&a.emailed)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut pick = sorted.first().map(|b| b.market.clone());
    if pick.is_none() {
        let icp: Option<Value> =
            sqlx::query_scalar("select icp from outbound_settings where workspace_id::text = $1")
                .bind(ws)
                .fetch_optional(db)
                .await?;
        let icp = icp.unwrap_or_default();
        if icp["industries"].as_array().is_some_and(|a| !a.is_empty()) {
            pick = Some(market_of(
                &json!({ "industries": icp["industries"], "niche": "", "locations": icp.get("countries").cloned().unwrap_or(json!([])), "places": [] }),
            ));
        }
    }
    match pick {
        Some(m) => benchmark_for(db, ws, &m, Some(&bench)).await,
        None => Ok(None),
    }
}

// ---- Mock seed (mock providers only) ------------------------------------------------------------------------------
/// Believable senders for a market, so mock runs show shared figures. Real runs never read `seed` rows. Idempotent.
pub async fn seed_demo(db: &PgPool, m: &MarketKey, sources: &[Value]) -> Result<()> {
    let has = sqlx::query_scalar::<_, i32>(
        "select 1 from shared_benchmarks where market = $1 and seed limit 1",
    )
    .bind(&m.key)
    .fetch_optional(db)
    .await?
    .is_some();
    let x = hn(&m.key);
    let senders = 7 + (x % 6);
    let who = |i: u64, part: &str| hx(&format!("seed|{}|{i}|{part}", m.key));
    if !has {
        for i in 0..senders {
            let y = hn(&format!("{}|{i}", m.key));
            let emailed = 600 + (y % 2400);
            let ef = emailed as f64;
            let replies = js::round(ef * (0.012 + (y % 30) as f64 / 1000.));
            let leads = js::round(ef / (180 + ((y >> 5) % 420)) as f64).max(1.);
            let bounces = js::round(ef * ((y >> 9) % 25) as f64 / 1000.);
            sqlx::query(
                "insert into shared_benchmarks (market, who, emailed, replies, leads, bounces, seed) values ($1,$2,$3,$4,$5,$6,true) on conflict do nothing",
            )
            .bind(&m.key)
            .bind(who(i, "bench"))
            .bind(emailed as i32)
            .bind(replies as i32)
            .bind(leads as i32)
            .bind(bounces as i32)
            .execute(db)
            .await?;
        }
    }
    let ind = m.broad.split('|').next().unwrap_or("");
    let slug: String = ind
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect();
    let word = cap(ind);
    struct Extra {
        kind: String,
        key: String,
        url: Option<String>,
        name: Option<String>,
        usage: f64,
        pcpl: f64,
    }
    let mut all = vec![
        Extra {
            kind: "directory".into(),
            key: format!("{slug}guild.org/find-a-member"),
            url: Some(format!("https://www.{slug}guild.org/find-a-member")),
            name: Some(format!("{word} Guild: Find a Member")),
            usage: 0.6,
            pcpl: 210.,
        },
        Extra {
            kind: "directory".into(),
            key: format!("{slug}council.org/members/directory"),
            url: Some(format!("https://{slug}council.org/members/directory")),
            name: Some(format!("{word} Council: Member Directory")),
            usage: 0.4,
            pcpl: 330.,
        },
    ];
    for (i, src) in sources
        .iter()
        .filter(|x| x["why"] != "Added by you")
        .enumerate()
    {
        let kind = s(&src["kind"]);
        let (url, name) = public_of(src);
        let (usage, pcpl) = match kind.as_str() {
            "database" => (0.85, 1300.),
            "maps" => (0.5, 450.),
            _ => (
                [0.75, 0.45, 0.3, 0.2, 0.35][i % 5],
                [240., 380., 620., 900., 300.][i % 5],
            ),
        };
        all.push(Extra {
            key: source_key(src),
            kind,
            url,
            name,
            usage,
            pcpl,
        });
    }
    for x in all {
        if x.key.is_empty() {
            continue;
        }
        let seeded = sqlx::query_scalar::<_, i32>(
            "select 1 from shared_sources where market = $1 and source_key = $2 and seed limit 1",
        )
        .bind(&m.key)
        .bind(&x.key)
        .fetch_optional(db)
        .await?
        .is_some();
        if seeded {
            continue;
        }
        let n = js::round(senders as f64 * x.usage).max(1.) as u64;
        for i in 0..n {
            let y = hn(&format!("{}|{}|{i}", m.key, x.key));
            let rows = if x.kind == "database" {
                300 + (y % 700)
            } else {
                40 + (y % 160)
            } as f64;
            let emailed = js::round(rows * (0.6 + (y % 30) as f64 / 100.));
            let leads = js::round(emailed / (x.pcpl * (0.8 + (y % 40) as f64 / 100.))).max(0.);
            let with_site = js::round(
                rows * if x.kind == "directory" {
                    0.7 + (y % 25) as f64 / 100.
                } else {
                    0.97
                },
            );
            sqlx::query(
                "insert into shared_sources (market, source_key, who, kind, url, name, pulls, rows_found, with_site, emailed, leads, bounces, seed)
                 values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,true) on conflict do nothing",
            )
            .bind(&m.key)
            .bind(&x.key)
            .bind(who(i, &x.key))
            .bind(&x.kind)
            .bind(&x.url)
            .bind(&x.name)
            .bind((1 + (y % 4)) as i32)
            .bind(rows as i32)
            .bind(with_site as i32)
            .bind(emailed as i32)
            .bind(leads as i32)
            .bind(js::round(emailed * 0.012) as i32)
            .execute(db)
            .await?;
        }
    }
    Ok(())
}
