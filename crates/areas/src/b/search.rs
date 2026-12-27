//! Search & AI answers on the chat-first app's server (the app's `pipeline/views/search.ts`,
//! `pipeline/views/search-workspace.ts`, `pipeline/providers/search-data.ts`, `search-connections.ts` and the
//! competitor numbers of `providers/data.ts`): its views, tables and item pages from the company's warehouse records
//! (area search) and competitors, the engine's saved workspace, and the outside reads its jobs and tools make.
//! The recorded answers here stand in for the demo company only (outside a live app); every other company's reads go
//! out on its own data key (server `actions/search_jobs.rs`), parsed by the same code. Publishing is a dry run while
//! connections are off.
use super::ai::live_for;
use super::records::{Rec, area_records, area_version, of};
use super::search_build::{Build, Pager, SearchData};
use super::{CompanySession, Error, R, ViewQuery, same};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};
use std::sync::LazyLock;

/// The views Search serves (GET /api/v/<id>).
pub const VIEWS: &[&str] = &[
    "search.competitors",
    "search.rankings",
    "search.rankingsDetail",
    "search.ai",
    "search.pages",
    "search.plan",
    "search.profile",
    "search.workspace",
];
/// Its tables (GET /api/l/<id>).
pub const LISTS: &[&str] = &[
    "search.tracked",
    "search.prompts",
    "search.compRankings",
    "search.audit",
];
/// Its item pages (GET /api/t/<kind>/<id>).
pub const THINGS: &[&str] = &["search.competitor", "search.prompt"];

// ---- reading the company's Search data ---------------------------------------------------------------------------

/// `toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "America/New_York" })`.
pub fn short_ny(ms: i64) -> String {
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, m, d, _) = super::schedules::local("America/New_York", ms);
    format!("{} {d}", M[m as usize % 12])
}

fn docs(m: &[(String, Vec<Rec>)], kind: &str) -> Vec<Value> {
    of(m, kind).iter().map(|r| r.doc.clone()).collect()
}
/// `(records of kind "setting").find(key)?.doc?.value ?? dflt`.
fn setting(m: &[(String, Vec<Rec>)], key: &str, dflt: Value) -> Value {
    of(m, "setting")
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.doc["value"].clone())
        .filter(|v| !v.is_null())
        .unwrap_or(dflt)
}

/// The company's Search data (inside the company wall).
pub async fn load(c: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> R<SearchData> {
    let m = area_records(c, "search").await?;
    let rows = sqlx::query(
        "select domain, name, dr, traffic, keywords, pages, links, gaps, watch, failed, read_at, ads, ai_named from wh_mart.competitors order by sort, domain",
    )
    .fetch_all(&mut **c)
    .await?;
    let competitors = rows
        .iter()
        .map(|r| {
            let int = |k: &str| r.get::<Option<i32>, _>(k).unwrap_or(0);
            let read = r
                .get::<Option<chrono::DateTime<chrono::Utc>>, _>("read_at")
                .map_or_else(String::new, |t| short_ny(super::js_ms(t)));
            let mut o = Map::new();
            o.insert("domain".into(), json!(r.get::<String, _>("domain")));
            o.insert("name".into(), json!(r.get::<String, _>("name")));
            for k in ["dr", "traffic", "keywords", "pages", "links"] {
                o.insert(k.into(), json!(int(k)));
            }
            o.insert("read".into(), json!(read));
            o.insert("gaps".into(), json!(int("gaps")));
            o.insert("watch".into(), json!(r.get::<bool, _>("watch")));
            if r.get::<bool, _>("failed") {
                o.insert("failed".into(), json!(true));
            }
            o.insert("ads".into(), json!(int("ads")));
            o.insert("ai".into(), json!(int("ai_named")));
            Value::Object(o)
        })
        .collect();
    let list = |v: Value| v.as_array().cloned().unwrap_or_default();
    Ok(SearchData {
        site: js::string(&setting(&m, "site", json!(""))),
        competitors,
        changes: docs(&m, "comp_change"),
        comp_keywords: docs(&m, "comp_keyword"),
        comp_pages: docs(&m, "comp_page"),
        comp_links: docs(&m, "comp_link"),
        comp_structure: docs(&m, "comp_structure"),
        comp_ads: docs(&m, "comp_ad"),
        prompts: docs(&m, "prompt"),
        prompt_suggestions: setting(&m, "promptSuggestions", json!([])),
        answers: docs(&m, "answer"),
        fanout: docs(&m, "fanout"),
        named_weeks: docs(&m, "named_week"),
        tracked: docs(&m, "tracked"),
        kw_research: docs(&m, "kw_research"),
        clicks_weeks: docs(&m, "clicks_week"),
        queries: docs(&m, "gsc_query"),
        rank_pages: docs(&m, "gsc_page"),
        bands: list(Value::Array(docs(&m, "band"))),
        goal: setting(
            &m,
            "goal",
            json!({ "goal": "", "now": "", "nowSub": "", "path": "" }),
        ),
        bing: setting(&m, "bing", json!("Not connected.")),
        audit: docs(&m, "audit"),
        pages_on_site: setting(&m, "pagesOnSite", json!(0)),
        plan: docs(&m, "plan"),
        serp: docs(&m, "serp"),
        cannibal: docs(&m, "cannibal"),
    })
}

/// The most competitors watched at once (Settings › Competitors' "N of 50").
pub const COMPETITOR_LIMIT: usize = 50;
/// How many are switched on without asking (a site read finds dozens). Past this, a person adding one agrees to its new
/// monthly cost first (`addCompetitor`'s second argument, checked in `search.act`).
pub const COMPETITOR_ASK: usize = 10;

/// The company's one list of competitors (the site read found 40, Library said none, Search "0 of 0",
/// Settings "42 of 10"). It is Search's workspace list, the one Settings › Competitors edits and every agent reads;
/// before anything is kept there, the company profile's (the site read's). Each `{ domain, name, on }`, domains bare
/// and lower case, once each; `on` = watched. Every screen that counts or lists competitors reads this.
pub async fn competitor_list(db: &PgPool, company: &str) -> Vec<Value> {
    let doc = load_state(db, company)
        .await
        .map(|x| x.0)
        .unwrap_or_else(|_| initial());
    let raw = super::profile::competitors_or_a(db, company, &doc["competitors"]).await;
    let site = js::string(&doc["context"]["site"]).to_lowercase();
    let host = |d: &str| {
        let d = d.trim().to_lowercase();
        let d = d
            .strip_prefix("https://")
            .or_else(|| d.strip_prefix("http://"))
            .unwrap_or(&d)
            .to_owned();
        let d = d.strip_prefix("www.").unwrap_or(&d).to_owned();
        d.split('/').next().unwrap_or("").to_owned()
    };
    let own = host(&site);
    let mut out: Vec<Value> = vec![];
    for c in raw {
        let d = host(&js::string(&c["domain"]));
        if d.is_empty()
            || !d.contains('.')
            || d == own
            || out.iter().any(|x| x["domain"] == json!(d))
        {
            continue;
        }
        let name = js::string(&c["name"]);
        let name = if name.trim().is_empty() {
            d.split('.').next().unwrap_or("").to_owned()
        } else {
            name
        };
        out.push(json!({ "domain": d, "name": name, "on": c["on"] != json!(false) }));
    }
    out
}

/// The workspace's pages with only what the plan board shows of them (never their texts).
async fn plan_pages(db: &PgPool, company: &str) -> R<Vec<Value>> {
    let got: Option<Value> = sqlx::query_scalar::<_, Option<Value>>(
        "select jsonb_agg(jsonb_build_object('id', p->'id', 'keyword', p->'keyword', 'state', p->'state', 'order', p->'order', 'due', p->'due',
                'planTitle', p->'planTitle', 'outline', jsonb_build_object('title', p->'outline'->'title')))
           from company_state s, jsonb_array_elements(case when jsonb_typeof(s.doc->'pages') = 'array' then s.doc->'pages' else '[]'::jsonb end) p
          where s.company_id = $1 and s.key = 'search'",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    Ok(got.and_then(|v| v.as_array().cloned()).unwrap_or_default())
}

/// The articles the chat kept as plan items of their own before 27 Dec (`search_act::article::with_old_plan`).
pub async fn old_plan(db: &PgPool, company: &str) -> R<Vec<Value>> {
    Ok(super::records::of_kind(db, company, "plan")
        .await?
        .into_iter()
        .map(|r| r.doc)
        .collect())
}

/// Search's workspace as the editor has it, the old plan items in it as pages.
pub async fn with_articles(db: &PgPool, company: &str) -> R<Value> {
    let mut doc = load_state(db, company).await?.0;
    super::search_act::article::with_old_plan(&mut doc, &old_plan(db, company).await?);
    Ok(doc)
}

/// The app's `withSearch`: "same" from the area's version alone, else the data read once and `pick` answers.
pub async fn with_search<T>(
    db: &PgPool,
    company: &str,
    since: Option<i64>,
    pick: impl FnOnce(&Build<'_>) -> T,
) -> R<Result<T, Value>> {
    // The one competitor list is part of the answer (its changes are saved outside the area's records).
    let list = competitor_list(db, company).await;
    // So are the articles: they live in Search's workspace, where the editor and the chat write them. (Read before the
    // wall holds its connection: one may be all there is.)
    let pages = plan_pages(db, company).await?;
    let mut c = crate::wh::store::wall(db, company).await?;
    let (area, updated_at) = area_version(&mut c, "search").await?;
    let version = if list.is_empty() && pages.is_empty() {
        area
    } else {
        area * 4096 + i64::from(super::hash_of(&json!([list, pages])) % 4096)
    };
    if since == Some(version) {
        c.commit().await?;
        return Ok(Err(same(version)));
    }
    let mut d = load(&mut c).await?;
    c.commit().await?;
    d.competitors = merge_competitors(&d.competitors, &list);
    d.plan = super::search_act::article::plan_rows(&pages, &d.plan);
    let p = Pager {
        version,
        updated_at,
    };
    Ok(Ok(pick(&Build { d: &d, p: &p })))
}

/// Search's competitor rows from the one list: each listed competitor once (watched = on), with the numbers its last
/// read found when there was one; a read site no longer on the list is left out. No list yet: the reads as they are.
pub fn merge_competitors(read: &[Value], list: &[Value]) -> Vec<Value> {
    if list.is_empty() {
        return read.to_vec();
    }
    list.iter()
        .map(|c| {
            let d = &c["domain"];
            let mut row = read.iter().find(|r| &r["domain"] == d).cloned().unwrap_or_else(|| {
                json!({ "domain": d, "name": c["name"], "dr": 0, "traffic": 0, "keywords": 0, "pages": 0, "links": 0, "read": "", "gaps": 0, "ads": 0, "ai": 0 })
            });
            row["watch"] = json!(c["on"] != json!(false));
            if js::string(&row["name"]).is_empty() {
                row["name"] = c["name"].clone();
            }
            row
        })
        .collect()
}

static PROFILE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("search-fixtures/new-company-profile.json"))
        .unwrap_or(Value::Null)
});

/// GET /api/v/search.* for the signed-in company.
pub async fn view(db: &PgPool, s: &CompanySession, id: &str, q: &ViewQuery) -> R<Value> {
    let co = s.company_id.as_str();
    match id {
        "search.workspace" => workspace(db, co, q).await,
        "search.profile" => {
            let own: Option<Value> = sqlx::query_scalar(
                "select doc from wh.records where company_id = $1::uuid and kind = 'search.PROFILE' order by sort, key limit 1",
            )
            .bind(co)
            .fetch_optional(db)
            .await?;
            let own = own.map(|d| d["value"].clone()).filter(js::truthy);
            let v = if own.is_some() { 2 } else { 1 };
            if q.since == Some(v) {
                return Ok(same(v));
            }
            Ok(super::page(
                v,
                json!({ "profile": own.unwrap_or_else(|| PROFILE.clone()) }),
                vec![],
                super::EPOCH,
            ))
        }
        _ => Ok(
            with_search(db, co, q.since, |b| b.view(id).unwrap_or(Value::Null))
                .await?
                .unwrap_or_else(|s| s),
        ),
    }
}

/// GET /api/l/search.*: one page of a table; None when it isn't one of Search's.
pub async fn list(
    db: &PgPool,
    company: &str,
    id: &str,
    cursor: Option<&str>,
    since: Option<i64>,
) -> Option<R<Value>> {
    if !LISTS.contains(&id) {
        return None;
    }
    Some(
        with_search(db, company, since, |b| {
            b.list(id, cursor).unwrap_or(Value::Null)
        })
        .await
        .map(|r| r.unwrap_or_else(|s| s)),
    )
}

/// GET /api/t/search.competitor|search.prompt/<id>: an item page; None when the kind isn't Search's.
pub async fn thing(
    db: &PgPool,
    company: &str,
    kind: &str,
    id: &str,
    since: Option<i64>,
) -> Option<R<Value>> {
    if !THINGS.contains(&kind) {
        return None;
    }
    let r = with_search(db, company, since, |b| match kind {
        "search.competitor" => Some(b.competitor_thing(id)),
        _ => b.prompt_thing(id),
    })
    .await;
    Some(match r {
        Ok(Ok(Some(v))) => Ok(v),
        Ok(Ok(None)) => Err(Error::Other(
            "Cannot read properties of undefined (reading 'id')".into(),
        )),
        Ok(Err(s)) => Ok(s),
        Err(e) => Err(e),
    })
}

// ---- the engine's saved workspace (search.workspace) --------------------------------------------------------------

/// A new workspace (the app's `lib/store/state.ts` initial()).
pub fn initial() -> Value {
    json!({
        "setup": "website", "readingSite": false, "context": null, "proofSources": [], "proof": [],
        "connections": { "searchConsole": false, "claude": false, "publish": null }, "competitors": [], "prompts": [], "cadence": 4,
        "discovery": "idle", "discoveryStep": 0, "candidates": [], "keywordNotes": [], "keywordRound": 1, "pages": [], "rules": [], "paused": false, "notifs": [], "demoSpeed": true, "pending": [], "topics": [], "kwStep": "map",
    })
}

/// The company's saved workspace (company_state, key "search") over a new one, and its version (0 when never saved).
pub async fn load_state(db: &PgPool, company: &str) -> R<(Value, i64)> {
    let r = sqlx::query(
        "select doc, version from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    let mut doc = initial();
    let mut version = 0;
    if let Some(r) = r {
        version = i64::from(r.get::<i32, _>("version"));
        if let (Value::Object(m), Value::Object(saved)) = (&mut doc, r.get::<Value, _>("doc")) {
            for (k, v) in saved {
                m.insert(k, v);
            }
        }
    }
    Ok((doc, version))
}

/// The JS `list.slice(-n)` of an array value (an empty one when it isn't a list).
fn last_n(v: &Value, n: usize) -> Value {
    let a = v.as_array().cloned().unwrap_or_default();
    Value::Array(a[a.len().saturating_sub(n)..].to_vec())
}

/// Pages come light (no research, results or older versions, the last few log lines) unless the screen has them open.
pub fn lighten(mut s: Value, full: &[String]) -> Value {
    if let Some(pages) = s.get_mut("pages").and_then(Value::as_array_mut) {
        for p in pages.iter_mut() {
            let id = p.get("id").map(js::string).unwrap_or_default();
            if full.contains(&id) {
                continue;
            }
            if let Value::Object(m) = p {
                m.shift_remove("research");
                m.shift_remove("results");
                let versions = last_n(m.get("versions").unwrap_or(&Value::Null), 1);
                let log = last_n(m.get("log").unwrap_or(&Value::Null), 5);
                m.insert("versions".into(), versions);
                m.insert("log".into(), log);
            }
        }
    }
    s
}

/// GET /api/v/search.workspace?full=<page ids>: the engine's state for Search's chat, setup, plan board, page review
/// and publishing. Version = the saved version × 10 + how many pages come whole.
pub async fn workspace(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let (mut doc, version) = load_state(db, company).await?;
    super::search_act::article::with_old_plan(&mut doc, &old_plan(db, company).await?);
    // A company set up the other way (Company profile, the first run) shows what it already said.
    if doc.is_object() {
        let ctx = super::profile::context_or_a(db, company, &doc["context"]).await;
        if !ctx.is_null() {
            doc["context"] = ctx;
        }
        let comps = super::profile::competitors_or_a(db, company, &doc["competitors"]).await;
        if !comps.is_empty() {
            doc["competitors"] = Value::Array(comps);
        }
    }
    let mut full: Vec<String> = vec![];
    for id in q
        .param("full")
        .unwrap_or("")
        .split(',')
        .filter(|x| !x.is_empty())
    {
        if full.len() < 4 {
            full.push(id.to_owned());
        }
    }
    let set: std::collections::HashSet<&String> = full.iter().collect();
    let v = version * 10 + set.len() as i64;
    if q.since == Some(v) {
        return Ok(same(v));
    }
    Ok(super::page(
        v,
        lighten(doc, &full),
        vec![],
        &super::now_iso(),
    ))
}

// ---- outside reads: keyword ideas, a SERP, the rank check, AI answers ---------------------------------------------

fn fixture(name: &str) -> &'static Value {
    static F: LazyLock<Vec<(&str, Value)>> = LazyLock::new(|| {
        let p = |s: &str| serde_json::from_str(s).unwrap_or(Value::Null);
        vec![
            (
                "keyword-ideas",
                p(include_str!("search-fixtures/keyword-ideas.json")),
            ),
            ("serp", p(include_str!("search-fixtures/serp.json"))),
            (
                "rank-check",
                p(include_str!("search-fixtures/rank-check.json")),
            ),
            (
                "ai-answers",
                p(include_str!("search-fixtures/ai-answers.json")),
            ),
            ("gsc", p(include_str!("search-fixtures/gsc.json"))),
            (
                "competitor-overview",
                p(include_str!("search-fixtures/competitor-overview.json")),
            ),
        ]
    });
    static NULL: Value = Value::Null;
    F.iter().find(|(k, _)| *k == name).map_or(&NULL, |(_, v)| v)
}

/// The app's `num`: a finite number, or a numeric string, else None.
pub fn num(x: &Value) -> Option<f64> {
    match x {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) if !js::trim(s).is_empty() => {
            Some(js::to_number(x)).filter(|f| f.is_finite())
        }
        _ => None,
    }
}
/// The first of these that's neither null nor missing (`a ?? b ?? c`).
fn first<'a>(xs: &[&'a Value]) -> &'a Value {
    static NULL: Value = Value::Null;
    xs.iter().find(|x| !x.is_null()).copied().unwrap_or(&NULL)
}
fn rows_of<'a>(b: &'a Value, key: &str) -> Vec<&'a Value> {
    let r = first(&[&b["output"][key], &b["tasks"][0]["result"][0]["items"]]);
    r.as_array().map(|a| a.iter().collect()).unwrap_or_default()
}
/// A Google redirect link instead of the page's own address.
fn is_redirect(url: &str, domain: &str) -> bool {
    let d = domain.strip_prefix("www.").unwrap_or(domain);
    d == "google.com" || url.contains("google.com/goto") || url.contains("google.com/url?")
}
/// The page's address from a SERP breadcrumb: "https://www.x.com › a › b" → "https://www.x.com/a/b" (a cut-off
/// "…" part is dropped).
fn from_breadcrumb(b: &Value) -> Option<String> {
    let b = b.as_str()?.trim();
    let mut parts = b
        .split('›')
        .map(str::trim)
        .filter(|p| !p.is_empty() && !p.contains('…') && *p != "...");
    let base = parts.next()?;
    if !base.starts_with("http") {
        return None;
    }
    let mut out = base.trim_end_matches('/').to_owned();
    for p in parts {
        out.push('/');
        out.push_str(p);
    }
    Some(out)
}
fn host_of(u: &str) -> String {
    url::Url::parse(u)
        .ok()
        .and_then(|x| {
            x.host_str()
                .map(|h| h.strip_prefix("www.").unwrap_or(h).to_owned())
        })
        .unwrap_or_default()
}

/// A keyword idea: `{ keyword, sv, kd, cpc, intent }`.
pub fn parse_ideas(b: &Value) -> Vec<Value> {
    rows_of(b, "keywords")
        .into_iter()
        .map(|x| {
            let intent = first(&[&x["search_intent_info"]["main_intent"], &x["intent"]]);
            let kw = first(&[&x["keyword"], &x["text"]]);
            let sv = num(first(&[&x["keyword_info"]["search_volume"], &x["search_volume"], &x["volume"]])).unwrap_or(0.);
            let kd = num(first(&[&x["keyword_properties"]["keyword_difficulty"], &x["keyword_difficulty"], &x["difficulty"], &x["kd"]])).unwrap_or(0.);
            let cpc = num(first(&[&x["keyword_info"]["cpc"], &x["cpc"]])).unwrap_or(0.);
            json!({
                "keyword": if kw.is_null() { String::new() } else { js::string(kw) }, "sv": js::jnum(sv), "kd": js::jnum(kd),
                "cpc": format!("${}", js::to_fixed(cpc, 2)),
                "intent": if intent == "commercial" || intent == "transactional" { "Choosing a tool" } else { "Learning" },
            })
        })
        .filter(|x| x["keyword"] != "")
        .collect()
}
/// A SERP's organic results: `{ pos, domain, url, title }`.
pub fn parse_serp(b: &Value) -> Vec<Value> {
    rows_of(b, "results")
        .into_iter()
        .filter(|x| !js::truthy(&x["type"]) || x["type"] == "organic")
        .enumerate()
        .map(|(i, x)| {
            let u = first(&[&x["url"], &x["link"]]);
            let mut url = if u.is_null() { String::new() } else { js::string(u) };
            let d = &x["domain"];
            let mut domain = if d.is_null() { host_of(&url) } else { js::string(d) };
            // Google now links results through google.com/goto redirects, and the data tool passes them on: the real
            // address is only in the breadcrumb ("https://www.hubspot.com › products › crm"). First live run, 23 Dec.
            if is_redirect(&url, &domain)
                && let Some(real) = from_breadcrumb(&x["breadcrumb"]) {
                    domain = host_of(&real);
                    url = real;
                }
            let t = &x["title"];
            json!({
                "pos": js::jnum(num(first(&[&x["rank_group"], &x["position"], &x["rank"]])).unwrap_or((i + 1) as f64)),
                "domain": domain, "url": url, "title": if t.is_null() { String::new() } else { js::string(t) },
            })
        })
        .collect()
}
/// The SERP's features (its non-organic rows' types).
pub fn serp_features(b: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for x in rows_of(b, "results") {
        if js::truthy(&x["type"]) && x["type"] != "organic" {
            let t = js::string(&x["type"]);
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}
/// An AI answer: its text and the pages it cites.
pub struct Answer {
    pub text: String,
    pub cites: Vec<String>,
}
fn str_of(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn cites_of(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    let u = str_of(first(&[&c["url"], &c["link"]]));
                    // A Google redirect (AI Overview references): the breadcrumb if any, else the source's name.
                    if is_redirect(&u, &str_of(&c["domain"])) {
                        from_breadcrumb(&c["breadcrumb"])
                            .unwrap_or_else(|| str_of(first(&[&c["source"], &c["title"]])))
                    } else {
                        u
                    }
                })
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}
pub fn parse_answer(b: &Value) -> Answer {
    Answer {
        text: str_of(first(&[&b["output"]["answer"], &b["output"]["markdown"]])),
        cites: cites_of(&b["output"]["sources"]),
    }
}
/// The AI Overview in a SERP answer (its row of type ai_overview).
pub fn parse_overview(b: &Value) -> Answer {
    static NULL: Value = Value::Null;
    let o = rows_of(b, "results")
        .into_iter()
        .find(|x| x["type"] == "ai_overview")
        .unwrap_or(&NULL);
    Answer {
        text: str_of(first(&[&o["text"], &o["markdown"]])),
        cites: cites_of(first(&[&o["references"], &o["sources"]])),
    }
}

/// Where a site ranks in a SERP answer: `(pos, url, features)` (its first result on the site, `www.` ignored).
pub fn rank_in(b: &Value, site: &str) -> (Option<f64>, Option<String>, Vec<String>) {
    let bare = |s: &str| s.strip_prefix("www.").unwrap_or(s).to_owned();
    let hit = parse_serp(b)
        .into_iter()
        .find(|x| bare(&js::string(&x["domain"])) == bare(site));
    (
        hit.as_ref().and_then(|h| h["pos"].as_f64()),
        hit.as_ref().map(|h| js::string(&h["url"])),
        serp_features(b),
    )
}

// The recorded answers (the demo company outside a live app only).

/// Keyword ideas for a seed (the first one is the seed itself, as the recorded answer is for another seed).
pub fn keyword_ideas(seed: &str) -> R<Vec<Value>> {
    let mut ideas = parse_ideas(fixture("keyword-ideas"));
    if let Some(x) = ideas.first_mut().filter(|_| !seed.is_empty()) {
        x["keyword"] = json!(seed);
    }
    Ok(ideas)
}
/// A keyword's SERP: `(results, features)`.
pub fn serp(_keyword: &str) -> R<(Vec<Value>, Vec<String>)> {
    let b = fixture("serp");
    Ok((parse_serp(b), serp_features(b)))
}
/// Where the site ranks for a keyword: `(pos, url, features)`.
pub fn rank(keyword: &str, site: &str) -> R<(Option<f64>, Option<String>, Vec<String>)> {
    let b = &fixture("rank-check")["byKeyword"][keyword];
    if b.is_null() {
        return Ok((None, None, vec![]));
    }
    Ok(rank_in(b, site))
}
/// A prompt's answer on one engine (chatgpt, gemini or overview).
pub fn ai_answer(prompt_id: &str, engine: &str) -> R<Answer> {
    let b = &fixture("ai-answers")["byPrompt"][prompt_id][engine];
    let empty = json!({});
    let b = if b.is_null() { &empty } else { b };
    Ok(if engine == "overview" {
        parse_overview(b)
    } else {
        parse_answer(b)
    })
}

/// A competitor's search numbers: `{ domain, traffic, keywords, top10, links, dr }` (Err: couldn't read it).
pub fn competitor_overview(domain: &str) -> R<Value> {
    let f = &fixture("competitor-overview")[domain];
    if f.is_null() || !f.is_object() {
        return Err(Error::Other(format!(
            "No recorded answer for {domain} (fixture)"
        )));
    }
    Ok(competitor_numbers(domain, &f["keywords"], &f["links"]))
}
/// A site's numbers from its ranked-keywords answer and its backlinks summary (the app's `parseOverview`).
pub fn competitor_numbers(domain: &str, kw: &Value, bl: &Value) -> Value {
    let rows: Vec<Value> = first(&[&kw["result"]["data"], &kw["output"]["rows"]])
        .as_array()
        .cloned()
        .unwrap_or_default();
    let traffic = js::round(rows.iter().map(|x| num(&x["traff"]).unwrap_or(0.)).sum());
    let keywords = num(&kw["result"]["summary_info"]["total"]).unwrap_or(rows.len() as f64);
    let top10 = rows
        .iter()
        .filter(|x| {
            let p = num(&x["position"]).unwrap_or(0.);
            p > 0. && p <= 10.
        })
        .count();
    let empty = json!({});
    let o = if bl["output"].is_null() {
        if bl.is_null() { &empty } else { bl }
    } else {
        &bl["output"]
    };
    let s = if o["summary"].is_null() {
        &empty
    } else {
        &o["summary"]
    };
    let links = num(&o["referring_domains"]).or_else(|| num(&s["referring_domains"]));
    let dr = num(&s["domain_rank"])
        .or_else(|| num(&s["domain_authority"]))
        .or_else(|| num(&o["authority"]));
    json!({ "domain": domain, "traffic": js::jnum(traffic), "keywords": js::jnum(keywords), "top10": top10, "links": links.map(js::jnum), "dr": dr.map(js::jnum) })
}

// ---- the company's own tools: Search Console, publishing ----------------------------------------------------------

/// The recorded Search Console rows by queries, pages or weeks: `(rows, recorded)`.
pub fn gsc_report(by: &str) -> R<(Vec<Value>, bool)> {
    Ok((
        fixture("gsc")[by]["data"]["rows"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        true,
    ))
}

/// Publishing a page as a file in the site's GitHub repository. Off: a dry run, `{ dryRun: true, data: the request }`
/// (its key masked).
pub fn publish_to_github(
    company: &str,
    repo: &str,
    path: &str,
    content: &str,
    message: &str,
) -> R<(bool, Value)> {
    use base64::Engine;
    if live_for("connections") {
        return Err(Error::Other(
            "Publishing to GitHub isn't available on this server yet".into(),
        ));
    }
    let mut parts = repo.split('/');
    let mut args = Map::new();
    if let Some(o) = parts.next() {
        args.insert("owner".into(), json!(o));
    }
    if let Some(r) = parts.next() {
        args.insert("repo".into(), json!(r));
    }
    args.insert("path".into(), json!(path));
    args.insert("message".into(), json!(message));
    args.insert(
        "content".into(),
        json!(base64::engine::general_purpose::STANDARD.encode(content.as_bytes())),
    );
    let base = std::env::var("COMPOSIO_BASE_URL")
        .unwrap_or_else(|_| "https://backend.composio.dev".into());
    let base = base.strip_suffix('/').unwrap_or(&base).to_owned();
    let tool = "GITHUB_CREATE_OR_UPDATE_FILE_CONTENTS";
    Ok((
        true,
        json!({
            "method": "POST", "url": format!("{base}/api/v3/tools/execute/{tool}"),
            "headers": { "x-api-key": "•••", "content-type": "application/json" },
            "body": { "user_id": company, "arguments": args },
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_reads_parse_like_the_app() {
        let ideas = keyword_ideas("my seed").expect("ideas");
        assert_eq!(ideas[0]["keyword"], "my seed");
        assert_eq!(ideas[0]["cpc"], "$6.10");
        let (items, _) = serp("x").expect("serp");
        assert_eq!(items[0]["domain"], "ironclad.com");
        let (pos, url, feats) = rank("contract renewal checklist", "fernway.io").expect("rank");
        assert_eq!(pos, Some(13.));
        assert!(url.is_some_and(|u| u.ends_with("contract-renewal-checklist")));
        assert_eq!(feats, vec!["ai_overview".to_owned()]);
        assert!(
            ai_answer("q1", "overview")
                .expect("ai")
                .text
                .starts_with("Common picks")
        );
        assert!(competitor_overview("ironclad.com").is_ok());
        assert!(competitor_overview("nobody.example").is_err());
    }
    #[test]
    fn light_pages_keep_the_last_log_lines() {
        let s = json!({ "pages": [{ "id": "a", "research": 1, "versions": [1, 2], "log": [1, 2, 3, 4, 5, 6] }, { "id": "b", "research": 1, "versions": [1, 2], "log": [] }] });
        let l = lighten(s, &["b".into()]);
        assert_eq!(
            l["pages"][0],
            json!({ "id": "a", "versions": [2], "log": [2, 3, 4, 5, 6] })
        );
        assert_eq!(l["pages"][1]["research"], 1);
    }
}

#[cfg(test)]
mod redirect_tests {
    use super::*;
    // The shape of the first live answer: Google redirect links, the real site only in the breadcrumb.
    #[test]
    fn rank_reads_the_site_from_the_breadcrumb() {
        let b = json!({ "output": { "results": [
            { "type": "ai_overview", "rank_group": 1 },
            { "type": "organic", "rank_group": 1, "domain": "google.com", "url": "https://google.com/goto?url=CAES1",
              "breadcrumb": "https://www.hubspot.com › products › crm", "title": "Free CRM" },
            { "type": "organic", "rank_group": 2, "domain": "google.com", "url": "https://google.com/goto?url=CAES2",
              "breadcrumb": "https://www.freecrm.com", "title": "FreeCRM" }
        ] } });
        let (pos, url, _) = rank_in(&b, "hubspot.com");
        assert_eq!(pos, Some(1.0));
        assert_eq!(url.as_deref(), Some("https://www.hubspot.com/products/crm"));
        assert_eq!(rank_in(&b, "freecrm.com").0, Some(2.0));
        assert_eq!(
            rank_in(&b, "google.com").0,
            None,
            "a redirect never counts as google.com ranking"
        );
    }
    #[test]
    fn overview_cites_name_the_source_not_google() {
        let c = cites_of(
            &json!([{ "url": "https://google.com/goto?url=X", "domain": "google.com", "source": "Reddit" },
                                 { "url": "https://www.zoho.com/crm", "domain": "zoho.com" }]),
        );
        assert_eq!(
            c,
            vec!["Reddit".to_string(), "https://www.zoho.com/crm".to_string()]
        );
    }
}
