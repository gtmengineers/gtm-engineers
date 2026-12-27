//! Plan a list from the offer (Node `pipeline/outbound/listplan.ts`): (1) break the offer down with the AI, (2) size
//! the market and pick a mode (wide / focused / few), (3) find where the buyers are listed, (4) pull any source into one
//! table, deduped on the domain. Every source shows its count and cost before anything is pulled. Search sources stay
//! unnamed. Look-ups go through [`Lookup`] so the pure flow can be checked against Node with canned answers.

use super::registries::{not_a_company, registries_for};
use super::tbl::{cfu, jnum, s, truthy};
use super::{Error, Result, say};
use crate::toolkit::js;
use gtm_engine::OpResult;
use gtm_providers::Providers;
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::future::Future;

/// One paid look-up (Node `callOperation(getOperation(op), input, { workspaceId, columnKey })`).
pub trait Lookup: Sync {
    fn call(
        &self,
        op: &str,
        input: &Value,
        column_key: &str,
    ) -> impl Future<Output = Result<OpResult>> + Send;
}
/// The workspace's look-ups: the data gateway, or the demo answers when `data` is `None`.
pub struct Live<'a> {
    pub db: &'a PgPool,
    pub data: Option<&'a Providers>,
    pub ws: &'a str,
}
impl Lookup for Live<'_> {
    async fn call(&self, op: &str, input: &Value, column_key: &str) -> Result<OpResult> {
        super::tbl::call(self.db, self.data, self.ws, op, input, column_key).await
    }
}

/// Node `think`: the AI's one JSON answer, or `mock()` when the writer is the stand-in (`WRITER=mock`).
pub(crate) async fn think(
    mock_ai: bool,
    prompt: &str,
    mock: impl FnOnce() -> Value,
) -> Result<Value> {
    if mock_ai {
        return Ok(mock());
    }
    super::think(prompt, mock).await
}

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("re")
}
const LOCAL: &str = r"(?i)dent|orthodont|clinic|salon|spa(?-u:\b)|hvac|plumb|roof|landscap|law firm|attorney|restaurant|gym|fitness|realt|real estate|contractor|property manag|veterin|chiropract|physio|pharmac|auto repair|cleaning|security install";
const METROS: [&str; 10] = [
    "New York",
    "Los Angeles",
    "Chicago",
    "Houston",
    "Phoenix",
    "Dallas",
    "Austin",
    "Atlanta",
    "Miami",
    "Denver",
];
const SKIP_HOST: &str = r"(?i)(^|\.)(wikipedia\.org|linkedin\.com|facebook\.com|instagram\.com|youtube\.com|reddit\.com|quora\.com|medium\.com|amazon\.com|indeed\.com|glassdoor\.com|x\.com|twitter\.com|tiktok\.com|pinterest\.com)$";
const LISTY: &str = r"(?i)member|directory|find an?(?-u:\b)|exhibitor|listing|registry|association|provider|locator|search|members|roster|find a";

/// The first 10 hex characters of the SHA-1 (Node `sid`).
pub fn sid(x: &str) -> String {
    hex::encode(Sha1::digest(x.as_bytes()))[..10].to_string()
}
/// `new URL(u).hostname` without `www.` ("" when it isn't a link).
pub fn host_of(u: &str) -> String {
    url::Url::parse(u)
        .ok()
        .and_then(|x| x.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").map(str::to_owned).unwrap_or(h))
        .unwrap_or_default()
}
/// `String(x)` for an element of a list (null → "null").
fn jstr(v: &Value) -> String {
    js::string(v)
}
/// `arr(x, n)`: a list of trimmed, non-empty strings.
fn arr(x: &Value, n: usize) -> Vec<String> {
    x.as_array()
        .map(|a| {
            a.iter()
                .map(|v| js::trim(&jstr(v)).to_string())
                .filter(|v| !v.is_empty())
                .take(n)
                .collect()
        })
        .unwrap_or_default()
}
/// `xs.join(sep)` (null and undefined read as "").
fn join(v: &Value, sep: &str) -> String {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| if x.is_null() { String::new() } else { jstr(x) })
                .collect::<Vec<_>>()
                .join(sep)
        })
        .unwrap_or_default()
}
/// `s.split(/\s+/)`.
fn split_ws(x: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut gap = false;
    for c in x.chars() {
        if js::is_ws(c) {
            gap = true;
        } else {
            if gap {
                out.push(String::new());
                gap = false;
            }
            out.last_mut().expect("one").push(c);
        }
    }
    if gap {
        out.push(String::new());
    }
    out
}
fn len16(x: &str) -> usize {
    x.encode_utf16().count()
}

// ---- 1. Break the offer down -------------------------------------------------------------------------------------------
/// The stand-in answer (Node `breakDown`'s mock) from the offer and the ICP so far.
pub fn mock_breakdown(offer: &str, icp: &Value) -> Value {
    let i = if icp.is_object() {
        icp.clone()
    } else {
        json!({})
    };
    let industries: Vec<Value> = match i["industries"].as_array() {
        Some(a) if !a.is_empty() => a.clone(),
        _ => vec![json!(
            split_ws(offer)
                .into_iter()
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        )],
    };
    let ind = Value::Array(industries.clone());
    let object = re(r"(?i)(?-u:\b)(software|platform|tool|tools|app|services?|solution)(?-u:\b)")
        .replace_all(offer, "")
        .into_owned();
    let object = js::trim(&object).to_string();
    let object = if object.is_empty() {
        offer.to_string()
    } else {
        object
    };
    let local = re(LOCAL).is_match(&format!("{offer} {}", join(&ind, " ")));
    let niche = upper_first_word(&format!("{} firms", join(&ind, " and ")));
    let titles = if i["titles"].is_null() {
        json!(["Owners"])
    } else {
        i["titles"].clone()
    };
    let words: Vec<String> = split_ws(&object.to_lowercase())
        .into_iter()
        .filter(|w| len16(w) > 3)
        .take(4)
        .collect();
    let mut queries: Vec<String> = industries
        .iter()
        .take(2)
        .flat_map(|x| {
            let x = js::tpl(x);
            [
                format!("{x} association member directory"),
                format!("find a {x} firm directory"),
            ]
        })
        .collect();
    queries.push(format!("{} exhibitors list", js::tpl(&industries[0])));
    json!({
        "who": format!("{} at {}", join(&titles, " or "), niche.to_lowercase()), "niche": niche, "industries": industries,
        "titles": if i["titles"].is_null() { json!([]) } else { i["titles"].clone() },
        "locations": if i["countries"].is_null() { json!([]) } else { i["countries"].clone() },
        "size_min": i["employees_min"].clone(), "size_max": i["employees_max"].clone(),
        "pain": format!("Keeping on top of {} without a proper tool", object.to_lowercase()),
        "why_now": "A new person in the role, a busy quarter coming, or a recent miss",
        "words": words, "local": local,
        "too_broad": if industries.len() > 3 { json!(format!("{} industries in one offer: pick one per list", industries.len())) } else { Value::Null },
        "source_queries": queries,
        "maps_query": if local { industries[0].clone() } else { Value::Null },
        "places": if local { json!(METROS) } else { json!([]) },
    })
}
/// `.replace(/\b(\w)/, c => c.toUpperCase())`: the first ASCII word character, upper-cased.
fn upper_first_word(x: &str) -> String {
    let mut out = String::with_capacity(x.len());
    let mut done = false;
    for c in x.chars() {
        if !done && (c.is_ascii_alphanumeric() || c == '_') {
            out.push(c.to_ascii_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// Node `breakDown`'s clean-up of the AI's answer.
pub fn normalize_breakdown(raw: &Value, offer: &str) -> Value {
    let mut o = Map::new();
    o.insert("who".into(), json!(s(&raw["who"])));
    let niche = if raw["niche"].is_null() {
        offer.to_string()
    } else {
        jstr(&raw["niche"])
    };
    o.insert("niche".into(), json!(js::slice(&niche, 80)));
    o.insert("industries".into(), json!(arr(&raw["industries"], 6)));
    o.insert("titles".into(), json!(arr(&raw["titles"], 8)));
    o.insert("locations".into(), json!(arr(&raw["locations"], 6)));
    for k in ["size_min", "size_max"] {
        let n = js::to_number(&raw[k]);
        if n.is_finite() && n != 0. {
            o.insert(k.into(), jnum(n));
        } else if n.is_infinite() {
            o.insert(k.into(), Value::Null);
        }
    }
    o.insert("pain".into(), json!(s(&raw["pain"])));
    o.insert("why_now".into(), json!(s(&raw["why_now"])));
    o.insert("words".into(), json!(arr(&raw["words"], 5)));
    o.insert("local".into(), json!(truthy(&raw["local"])));
    o.insert(
        "too_broad".into(),
        if truthy(&raw["too_broad"]) {
            json!(jstr(&raw["too_broad"]))
        } else {
            Value::Null
        },
    );
    o.insert(
        "source_queries".into(),
        json!(arr(&raw["source_queries"], 6)),
    );
    o.insert(
        "maps_query".into(),
        if truthy(&raw["maps_query"]) {
            json!(jstr(&raw["maps_query"]))
        } else {
            Value::Null
        },
    );
    o.insert("places".into(), json!(arr(&raw["places"], 10)));
    Value::Object(o)
}

async fn break_down(mock_ai: bool, offer: &str, icp: &Value) -> Result<Value> {
    let i = if icp.is_object() {
        icp.clone()
    } else {
        json!({})
    };
    let so_far = json!({ "industries": i["industries"], "titles": i["titles"], "countries": i["countries"], "employees_min": i["employees_min"], "employees_max": i["employees_max"] });
    let so_far = Value::Object(
        so_far
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| i.get(k.as_str()).is_some())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let prompt = format!(
        r#"You plan a B2B prospect list the way the best outbound agencies do: start from the offer, then find where these buyers are listed online (the directory, association, member list, exhibitor list, registry or portal their own customers use to find them), not a shared contact database.
Offer: {offer}
ICP so far (may be empty): {so_far}
Return: {{"who": one line naming the buyer, "niche": a short noun phrase for the kind of business, "industries": [..], "titles": [..], "locations": [..], "size_min": number|null, "size_max": number|null, "pain": one line, "why_now": one line, "words": up to 5 words these buyers use for the problem, "local": true if they are local businesses (clinics, trades, shops), "too_broad": null or one line if the offer names several unrelated buyers, "source_queries": 4 to 6 web searches that surface pages LISTING these businesses (member directories, find-a-provider pages, exhibitor lists, registries), "maps_query": a Google Maps search for them if local else null, "places": up to 10 cities if local else []}}"#
    );
    let raw = think(mock_ai, &prompt, || mock_breakdown(offer, &i)).await?;
    Ok(normalize_breakdown(&raw, offer))
}

// ---- 2. Size the market ------------------------------------------------------------------------------------------------
/// Node `modeFor`.
pub fn mode_for(about: f64) -> &'static str {
    if about >= 200_000. {
        "wide"
    } else if about >= 3_000. {
        "focused"
    } else {
        "few"
    }
}
/// Node `sizeMarket`'s answer for a count: `{ about, mode, why, signals, per_day, segment }`.
pub fn market_for(about: f64) -> Value {
    let mode = mode_for(about);
    let (why, signals, per_day, segment) = match mode {
        "wide" => (
            format!(
                "Reach all {} in many small segments. Signals would only shrink a market this size.",
                js::locale(about)
            ),
            false,
            10000,
            "2,000–10,000",
        ),
        "focused" => (
            "A tight market: the segment itself makes the email relevant, so no signals needed."
                .into(),
            false,
            1000,
            "1,000–5,000",
        ),
        _ => (
            "A small market: wait for a signal so every email has a reason to go now.".into(),
            true,
            100,
            "50–500",
        ),
    };
    json!({ "about": jnum(about), "mode": mode, "why": why, "signals": signals, "per_day": per_day, "segment": segment })
}
/// Node `filtersOf`.
pub fn filters_of(b: &Value) -> Value {
    let mut f =
        json!({ "kind": "companies", "industries": b["industries"], "locations": b["locations"] });
    for k in ["size_min", "size_max"] {
        if truthy(&b[k]) {
            f[k] = b[k].clone();
        }
    }
    if b.get("industries").is_none() {
        f.as_object_mut().expect("obj").shift_remove("industries");
    }
    if b.get("locations").is_none() {
        f.as_object_mut().expect("obj").shift_remove("locations");
    }
    f
}

// ---- 3. Find where they're listed --------------------------------------------------------------------------------------
/// Search results (one list per query, in query order) → the first 30 distinct pages, social sites and the like left
/// out.
pub fn candidates(results: &[(String, Vec<Value>)]) -> Vec<Value> {
    let skip = re(SKIP_HOST);
    let tail = re(r"[?#].*$");
    let slashes = re(r"/+$");
    let mut seen: Vec<(String, Value)> = vec![];
    for (query, rows) in results {
        for x in rows {
            let url = s(&x["url"]);
            let h = host_of(&url);
            if h.is_empty() || skip.is_match(&h) {
                continue;
            }
            let k = slashes.replace(&tail.replace(&url, ""), "").to_lowercase();
            if !seen.iter().any(|(kk, _)| *kk == k) {
                let mut c = x.as_object().cloned().unwrap_or_default();
                c.insert("q".into(), json!(query));
                seen.push((k, Value::Object(c)));
            }
        }
    }
    seen.into_iter().take(30).map(|(_, v)| v).collect()
}
/// The stand-in pick: pages that look like lists, at most 4.
pub fn mock_pick(cands: &[Value]) -> Value {
    let listy = re(LISTY);
    let sep = re(r"\s*[|–-]\s*.*$");
    let picked: Vec<Value> = cands
        .iter()
        .filter(|c| {
            listy.is_match(&format!(
                "{} {} {}",
                js::tpl(&c["title"]),
                js::tpl(&c["url"]),
                js::tpl(&c["snippet"])
            ))
        })
        .take(4)
        .map(|c| {
            let url = s(&c["url"]);
            let name = js::slice(&sep.replace(&s(&c["title"]), ""), 70);
            let why = js::slice(&s(&c["snippet"]), 120);
            json!({ "url": c["url"], "name": if name.is_empty() { host_of(&url) } else { name },
                "why": if why.is_empty() { "Lists businesses in this niche".to_string() } else { why } })
        })
        .collect();
    json!({ "sources": picked })
}
fn page_source(id: String, name: String, url: Value, why: String) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("id".into(), json!(id));
    o.insert("kind".into(), json!("directory"));
    o.insert("name".into(), json!(name));
    o.insert("url".into(), url);
    o.insert("why".into(), json!(why));
    o
}
fn page_tail(o: &mut Map<String, Value>) {
    o.insert("uniq".into(), json!("few"));
    o.insert("unit".into(), json!("page"));
    o.insert("unit_credits".into(), jnum(cfu(0.01)));
    o.insert("est".into(), Value::Null);
    o.insert("status".into(), json!("new"));
}
/// The plan's sources from the picked pages: directories, then public registries, Google Maps for local buyers, and
/// the shared databases last (before ranking).
pub fn sources_from(picked: &Value, b: &Value, market: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    let http = re(r"^https?://");
    for x in picked["sources"].as_array().into_iter().flatten().take(5) {
        let url = if x["url"].is_null() {
            String::new()
        } else {
            jstr(&x["url"])
        };
        if !http.is_match(&url) {
            continue;
        }
        let name = if truthy(&x["name"]) {
            jstr(&x["name"])
        } else {
            host_of(&url)
        };
        let mut o = page_source(
            sid(&url),
            js::slice(&name, 80),
            x["url"].clone(),
            js::slice(&s(&x["why"]), 160),
        );
        page_tail(&mut o);
        out.push(Value::Object(o));
    }
    for r in registries_for(b, "") {
        let mut o = Map::new();
        o.insert("id".into(), json!(sid(&s(&r["url"]))));
        o.insert("kind".into(), json!("directory"));
        o.insert("registry".into(), r["key"].clone());
        o.insert("hint".into(), r["hint"].clone());
        o.insert("name".into(), r["name"].clone());
        o.insert("url".into(), r["url"].clone());
        o.insert(
            "why".into(),
            json!(format!("Public registry · {}", s(&r["why"]))),
        );
        page_tail(&mut o);
        out.push(Value::Object(o));
    }
    let places = b["places"].as_array().map_or(0, Vec::len);
    if truthy(&b["local"]) && truthy(&b["maps_query"]) && places > 0 {
        let q = js::tpl(&b["maps_query"]);
        out.push(json!({ "id": sid(&format!("maps:{q}")), "kind": "maps", "name": format!("Google Maps: \"{q}\" in {places} cities"),
            "query": b["maps_query"], "places": b["places"], "why": "Local businesses with their site and phone. Owners read the info@ inbox.",
            "uniq": "some", "unit": "search", "unit_credits": jnum(cfu(0.002)), "est": places * 20, "status": "new" }));
    }
    out.push(json!({ "id": "database", "kind": "database", "name": "Shared databases", "why": "Fastest to pull. It's also the list most senders already email.",
        "uniq": "most", "unit": "row", "unit_credits": jnum(cfu(0.01)), "est": market["about"], "status": "new" }));
    out
}

/// Node `findSources` before the shared ranking: web searches for the plan's queries, the AI's pick of list pages,
/// then registries, Maps and the shared databases.
pub async fn find_sources_raw<L: Lookup>(
    look: &L,
    mock_ai: bool,
    b: &Value,
    market: &Value,
) -> Result<Vec<Value>> {
    let mut results: Vec<(String, Vec<Value>)> = vec![];
    for query in super::tbl::strs(&b["source_queries"]).into_iter().take(5) {
        let r = look
            .call("web.search", &json!({ "q": query, "limit": 10 }), "_plan")
            .await?;
        if r.kind != "hit" {
            continue;
        }
        let rows = r
            .data
            .and_then(|d| d.as_array().cloned())
            .unwrap_or_default();
        results.push((query, rows));
    }
    let cands = candidates(&results);
    let shown: Vec<Value> = cands
        .iter()
        .map(|c| json!({ "url": c["url"], "title": c["title"], "snippet": c["snippet"] }))
        .collect();
    let prompt = format!(
        r#"These search results may include pages that LIST businesses who are: {}. Pick at most 5 pages that are member directories, find-a-provider pages, exhibitor lists or registries listing many such businesses (not articles, not vendors, not single company sites). Prefer the ones these buyers' own customers use to find them.
Results: {}
Return {{"sources": [{{"url": "...", "name": short name of the list, "why": one line on why these buyers are listed there}}]}}"#,
        js::tpl(&b["who"]),
        Value::Array(shown)
    );
    let picked = think(mock_ai, &prompt, || mock_pick(&cands)).await?;
    Ok(sources_from(&picked, b, market))
}

/// Node `findSources`: the sources, best shared results first (the shared labels are left off).
pub async fn find_sources(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    mock_ai: bool,
    b: &Value,
    market: &Value,
) -> Result<Vec<Value>> {
    let out = find_sources_raw(&Live { db, data, ws }, mock_ai, b, market).await?;
    let (ranked, _) = super::shared::rank_sources(db, ws, b, &out, true).await?;
    Ok(ranked
        .into_iter()
        .map(|mut x| {
            if let Some(o) = x.as_object_mut() {
                o.shift_remove("shared");
            }
            x
        })
        .collect())
}

// ---- Plans -------------------------------------------------------------------------------------------------------------
fn uuid_or_pg(x: &str) -> Result<()> {
    if uuid::Uuid::parse_str(x).is_err() {
        return say(format!("invalid input syntax for type uuid: \"{x}\""));
    }
    Ok(())
}

/// Node `createPlan(ws, { offer, icp_id, table_id })`.
pub async fn create_plan(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    mock_ai: bool,
    offer: &Value,
    icp_id: Option<&str>,
    table_id: Option<&str>,
) -> Result<Value> {
    let icp: Value = match icp_id {
        Some(id) => {
            uuid_or_pg(id)?;
            sqlx::query_scalar::<_, Value>(
                "select fields from outbound_icps where id::text = $1 and workspace_id::text = $2",
            )
            .bind(id)
            .bind(ws)
            .fetch_optional(db)
            .await?
            .unwrap_or(Value::Null)
        }
        None => super::settings::get_settings(db, ws).await?["icp"].clone(),
    };
    let offer = js::trim(&s(offer)).to_string();
    let offer = if offer.is_empty() {
        js::trim(&s(&icp["offer"])).to_string()
    } else {
        offer
    };
    if offer.is_empty() {
        return say("Say what you sell, or pick an ICP");
    }
    // Where the buyers are isn't said yet: the company's own country is the start (never the US by default).
    let mut icp = icp;
    if icp["countries"].as_array().is_none_or(Vec::is_empty)
        && let Ok(p) = crate::market::company(db, ws).await
    {
        if !icp.is_object() {
            icp = json!({});
        }
        icp["countries"] = json!([p.name]);
    }
    let breakdown = break_down(mock_ai, &offer, &icp).await?;
    let c = super::search::count(db, data, ws, &filters_of(&breakdown), false).await?;
    let market = market_for(js::to_number(&c["about"]));
    let sources = find_sources(db, data, ws, mock_ai, &breakdown, &market).await?;
    // Started from a table: its pulls fill that table.
    let into: Option<(String, String)> = match table_id {
        Some(t) => {
            uuid_or_pg(t)?;
            sqlx::query_as(
                "select id::text, name from tables where id::text = $1 and workspace_id::text = $2",
            )
            .bind(t)
            .bind(ws)
            .fetch_optional(db)
            .await?
        }
        None => None,
    };
    if table_id.is_some() && into.is_none() {
        return say("Unknown table");
    }
    let id: String = sqlx::query_scalar("insert into list_plans (workspace_id, offer, icp_id, breakdown, market, sources, table_id) values ($1::uuid,$2,$3::uuid,$4,$5,$6,$7::uuid) returning id::text")
        .bind(ws).bind(&offer).bind(icp_id).bind(&breakdown).bind(&market).bind(Value::Array(sources)).bind(into.as_ref().map(|x| x.0.clone()))
        .fetch_one(db).await?;
    if let Some((tid, name)) = into {
        super::tableio::set_dedupe_key(db, &tid, Some("domain")).await?;
        if name == "Untitled table" {
            let n = js::slice(&format!("List · {}", s(&breakdown["niche"])), 80);
            sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2, name = $3 where id::text = $1")
                .bind(&tid)
                .bind(json!({ "plan_id": id }))
                .bind(n)
                .execute(db)
                .await?;
        } else {
            sqlx::query(
                "update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id::text = $1",
            )
            .bind(&tid)
            .bind(json!({ "plan_id": id }))
            .execute(db)
            .await?;
        }
    }
    get_plan(db, ws, &id).await
}

/// Node `getPlan`: the plan with its sources labelled from what other senders got, and the market's benchmark.
pub async fn get_plan(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let r: Option<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('id', id::text, 'offer', offer, 'icp_id', icp_id::text, 'breakdown', breakdown, 'market', market, 'sources', sources, 'table_id', table_id::text, 'created_at', {}) from list_plans where id::text = $1 and workspace_id::text = $2",
        super::tbl::ts("created_at")
    ))
    .bind(id)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let Some(r) = r else {
        return say("That plan isn't here");
    };
    let sources: Vec<Value> = r["sources"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut x| {
            if let Some(o) = x.as_object_mut() {
                o.shift_remove("page1");
            }
            x
        })
        .collect();
    let (ranked, view) =
        super::shared::rank_sources(db, ws, &r["breakdown"], &sources, false).await?;
    let m = super::shared::market_of(&r["breakdown"]);
    let benchmark = super::shared::benchmark_for(db, ws, &m, None).await?;
    let suggested = super::shared::suggestions_for(&sources, &view);
    let mut out = Map::new();
    for k in ["id", "offer", "icp_id", "breakdown", "market"] {
        out.insert(k.into(), r[k].clone());
    }
    out.insert("sources".into(), Value::Array(ranked));
    out.insert("table_id".into(), r["table_id"].clone());
    out.insert("created_at".into(), r["created_at"].clone());
    out.insert(
        "shared".into(),
        json!({ "market": view.market, "senders": view.senders, "suggested": suggested, "benchmark": benchmark.unwrap_or(Value::Null) }),
    );
    Ok(Value::Object(out))
}

/// Node `listPlans`: the latest 50.
pub async fn list_plans(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select json_build_object('id', p.id::text, 'offer', p.offer, 'niche', p.breakdown->>'niche', 'mode', p.market->>'mode', 'about', (p.market->>'about')::int,
                'table_id', p.table_id::text, 'created_at', {}, 'rows', (select count(*)::int from rows r where r.table_id = p.table_id))
           from list_plans p where p.workspace_id::text = $1 order by p.created_at desc limit 50",
        super::tbl::ts("p.created_at")
    ))
    .bind(ws)
    .fetch_all(db)
    .await?)
}

/// Node `raw`: the plan's row as stored.
pub async fn raw(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let r: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(p) from list_plans p where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    match r {
        Some(r) => Ok(r),
        None => say("That plan isn't here"),
    }
}
fn sources_of(p: &Value) -> Vec<Value> {
    p["sources"].as_array().cloned().unwrap_or_default()
}
/// Node `saveSources`.
pub async fn save_sources(db: &PgPool, id: &str, sources: &[Value]) -> Result<()> {
    sqlx::query("update list_plans set sources = $2, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(Value::Array(sources.to_vec()))
        .execute(db)
        .await?;
    Ok(())
}

/// Node `addSource`: a page added by hand (any directory or member list link).
pub async fn add_source(
    db: &PgPool,
    ws: &str,
    id: &str,
    url: &Value,
    name: &Value,
) -> Result<Value> {
    let u = js::trim(&s(url)).to_string();
    if !re(r"^https?://[^\s]+\.[^\s]+").is_match(&u) {
        return say("Paste the page's full link, starting with https://");
    }
    let p = raw(db, ws, id).await?;
    let mut sources = sources_of(&p);
    if sources
        .iter()
        .any(|x| x["url"].as_str() == Some(u.as_str()))
    {
        return say("That page is already in the plan");
    }
    let n = js::slice(js::trim(&s(name)), 80);
    let mut o = page_source(
        sid(&u),
        if n.is_empty() { host_of(&u) } else { n },
        json!(u),
        "Added by you".into(),
    );
    page_tail(&mut o);
    let at = sources
        .iter()
        .position(|x| x["kind"] != "directory")
        .unwrap_or(sources.len());
    sources.insert(at, Value::Object(o));
    save_sources(db, id, &sources).await?;
    get_plan(db, ws, id).await
}

fn add_credits(x: &mut Value, usd: f64) {
    let had = if x["credits_used"].is_null() {
        0.
    } else {
        js::to_number(&x["credits_used"])
    };
    x["credits_used"] = jnum(had + cfu(usd));
}
fn drop_key(x: &mut Value, k: &str) {
    if let Some(o) = x.as_object_mut() {
        o.shift_remove(k);
    }
}

/// Node `previewSource`: the first page of a directory (who's listed and how many). One page, one page's cost.
pub async fn preview_source(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    id: &str,
    source: &Value,
) -> Result<Value> {
    let p = raw(db, ws, id).await?;
    let mut sources = sources_of(&p);
    let Some(i) = sources.iter().position(|x| x["id"] == *source) else {
        return say("That source isn't in the plan");
    };
    if sources[i]["kind"] != "directory" {
        return say("Only directory pages have a preview");
    }
    let x = &sources[i];
    let mut hint: Vec<String> = vec![];
    if truthy(&x["hint"]) {
        hint.push(jstr(&x["hint"]));
    }
    if truthy(&p["breakdown"]["who"]) {
        hint.push(format!(
            "Businesses like: {}.",
            jstr(&p["breakdown"]["who"])
        ));
    }
    let mut input = json!({ "url": x["url"] });
    if !hint.is_empty() {
        input["hint"] = json!(hint.join(" "));
    }
    let r = super::tbl::call(db, data, ws, "web.list", &input, "_plan").await?;
    let x = &mut sources[i];
    if r.kind != "hit" {
        x["status"] = json!("error");
        x["note"] = json!(if r.kind == "miss" {
            "Nothing listed could be read on this page"
        } else {
            "Couldn't read this page"
        });
        save_sources(db, id, &sources).await?;
        return get_plan(db, ws, id).await;
    }
    let mut d = r.data.clone().unwrap_or(Value::Null);
    let items = d["items"].as_array().cloned().unwrap_or_default();
    if truthy(&d["index"]) {
        // The page lists the directory's categories: say so, and offer the categories as pages to add.
        x["status"] = json!("error");
        x["note"] = json!(format!(
            "This page lists {} categories, not businesses · add the category your buyers are in",
            items.len()
        ));
        match d.get("categories") {
            Some(c) => x["categories"] = c.clone(),
            None => drop_key(x, "categories"),
        }
        add_credits(x, r.cost_usd);
        save_sources(db, id, &sources).await?;
        return get_plan(db, ws, id).await;
    }
    let mut items = items;
    if truthy(&x["registry"]) {
        let key = s(&x["registry"]);
        items.retain(|it| !not_a_company(Some(&key), &s(&it["company"])));
        d["items"] = json!(items);
        if items.is_empty() {
            x["status"] = json!("error");
            x["note"] = json!(
                "This registry's page didn't list companies this time · try again later or another source"
            );
            save_sources(db, id, &sources).await?;
            return get_plan(db, ws, id).await;
        }
    }
    x["page1"] = d.clone();
    x["status"] = json!("previewed");
    drop_key(x, "note");
    add_credits(x, r.cost_usd);
    x["preview"] = json!(
        items
            .iter()
            .take(5)
            .map(|it| {
                let mut o = Map::new();
                for k in ["company", "domain", "city"] {
                    if let Some(v) = it.get(k) {
                        o.insert(k.into(), v.clone());
                    }
                }
                Value::Object(o)
            })
            .collect::<Vec<_>>()
    );
    x["est"] = if !d["total"].is_null() {
        d["total"].clone()
    } else if truthy(&d["next"]) {
        Value::Null
    } else {
        json!(items.len())
    };
    if !truthy(&d["total"]) && truthy(&d["next"]) {
        x["est_note"] = json!(format!("{} a page, more pages", items.len()));
    } else {
        drop_key(x, "est_note");
    }
    save_sources(db, id, &sources).await?;
    get_plan(db, ws, id).await
}

const ORDER: [&str; 15] = [
    "company",
    "domain",
    "listed_in",
    "category",
    "industry",
    "employees",
    "city",
    "region",
    "country",
    "address",
    "phone",
    "rating",
    "reviews",
    "profile_url",
    "source",
];
/// A row's known fields in the list's column order.
pub fn ordered(r: &Map<String, Value>) -> Value {
    Value::Object(
        ORDER
            .iter()
            .filter_map(|k| r.get(*k).map(|v| ((*k).to_string(), v.clone())))
            .collect(),
    )
}

/// Node `planTable`: the plan's table, made on the first pull (deduped on the domain).
pub async fn plan_table(db: &PgPool, ws: &str, id: &str, p: &mut Value) -> Result<String> {
    if truthy(&p["table_id"]) {
        return Ok(s(&p["table_id"]));
    }
    let name = js::slice(&format!("List · {}", js::tpl(&p["breakdown"]["niche"])), 80);
    let t = gtm_engine::tables::create_table(db, ws, &name, "company")
        .await?
        .to_string();
    super::tableio::set_dedupe_key(db, &t, Some("domain")).await?;
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id::text = $1")
        .bind(&t)
        .bind(json!({ "plan_id": id }))
        .execute(db)
        .await?;
    sqlx::query("update list_plans set table_id = $2::uuid where id::text = $1")
        .bind(id)
        .bind(&t)
        .execute(db)
        .await?;
    p["table_id"] = json!(t);
    Ok(t)
}

/// How much to read (`pages` for directories; `limit` rows from `offset` for shared databases, narrowed by `extra`).
#[derive(Default, Clone)]
pub struct Gather {
    pub pages: Value,
    pub limit: Value,
    pub offset: Value,
    pub extra: Option<Value>,
}
/// `Math.max(lo, Math.min(hi, Math.round(x ?? d)))` (NaN stays NaN).
fn bound(x: &Value, d: f64, lo: f64, hi: f64) -> f64 {
    let n = if x.is_null() {
        d
    } else {
        js::round(js::to_number(x))
    };
    if n.is_nan() { n } else { n.min(hi).max(lo) }
}

struct Taker {
    rows: Vec<Value>,
    seen: HashSet<String>,
}
impl Taker {
    fn take(&mut self, r: Map<String, Value>) {
        let d = &r.get("domain").cloned().unwrap_or(Value::Null);
        let k = if truthy(d) {
            jstr(d)
        } else {
            let city = r
                .get("city")
                .filter(|c| !c.is_null())
                .map_or(String::new(), js::string);
            format!(
                "{}|{city}",
                r.get("company").map_or("undefined".into(), js::string)
            )
        }
        .to_lowercase();
        if !r.get("company").is_some_and(truthy) || self.seen.contains(&k) {
            return;
        }
        self.seen.insert(k);
        self.rows.push(ordered(&r));
    }
}
fn with(x: &Value, extra: &[(&str, Value)]) -> Map<String, Value> {
    let mut o = x.as_object().cloned().unwrap_or_default();
    for (k, v) in extra {
        o.insert((*k).into(), v.clone());
    }
    o
}

/// Node `gatherFrom`: a source's companies, read without adding them. Directories follow their pages up to `pages`
/// and keep the next page on the source; Maps reads each city; shared databases take `limit` rows from `offset`.
pub async fn gather_from<L: Lookup>(
    look: &L,
    b: &Value,
    src: &mut Value,
    o: &Gather,
) -> Result<(Vec<Value>, f64)> {
    let mut t = Taker {
        rows: vec![],
        seen: HashSet::new(),
    };
    let mut usd = 0.;
    let kind = s(&src["kind"]);
    if kind == "directory" {
        if src["origin"].is_null() {
            src["origin"] = src["url"].clone();
        }
        let pages = bound(&o.pages, 10., 1., 50.);
        let mut url = src["url"].clone();
        let first = src.get("page1").filter(|v| !v.is_null()).cloned();
        let registry = src.get("registry").filter(|v| !v.is_null()).map(s);
        let (listed, source) = (
            src["name"].clone(),
            if truthy(&src["registry"]) {
                "Public registry"
            } else {
                "Directory"
            },
        );
        let mut i = 0.;
        while i < pages && truthy(&url) {
            let d = if i == 0. && first.is_some() {
                first.clone().unwrap_or_default()
            } else {
                let mut input = json!({ "url": url });
                if truthy(&b["who"]) {
                    input["hint"] = json!(format!("Businesses like: {}.", jstr(&b["who"])));
                }
                let r = look.call("web.list", &input, "_plan").await?;
                usd += r.cost_usd;
                if r.kind != "hit" {
                    break;
                }
                r.data.unwrap_or(Value::Null)
            };
            for x in d["items"].as_array().into_iter().flatten() {
                if !not_a_company(registry.as_deref(), &s(&x["company"])) {
                    t.take(with(
                        x,
                        &[("listed_in", listed.clone()), ("source", json!(source))],
                    ));
                }
            }
            url = d.get("next").cloned().unwrap_or(Value::Null);
            i += 1.;
        }
        if truthy(&url) {
            src["note"] = json!("More pages left: pull again for the next ones");
            src["url"] = url;
        } else {
            drop_key(src, "note");
        }
        drop_key(src, "page1");
    } else if kind == "maps" {
        for place in src["places"].as_array().cloned().unwrap_or_default() {
            let input = json!({ "q": format!("{} in {}", js::tpl(&src["query"]), js::tpl(&place)), "limit": 20 });
            let r = look.call("maps.search", &input, "_plan").await?;
            usd += r.cost_usd;
            if r.kind == "hit" {
                for x in r
                    .data
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default()
                {
                    t.take(with(
                        &x,
                        &[
                            ("listed_in", json!("Google Maps")),
                            ("source", json!("Google Maps")),
                        ],
                    ));
                }
            }
        }
    } else {
        let want = bound(&o.limit, 100., 1., 1000.);
        let mut f = filters_of(b);
        for (k, v) in o
            .extra
            .as_ref()
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            f[k] = v.clone();
        }
        let offset = bound(&o.offset, 0., 0., f64::INFINITY);
        // One search gives 100 at most: a bigger number goes on through narrower ones (by industry, country and size),
        // never reading more companies than the count priced. Going on from an earlier pull starts at the next search.
        let many = want > 100.;
        let slices = if many {
            super::search::slices_of(&f)
        } else {
            vec![f]
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let skip = if many { (offset / 100.) as usize } else { 0 };
        let (mut read, mut dry) = (0., 0);
        for (n, sl) in slices.iter().skip(skip).enumerate() {
            if many && (t.rows.len() as f64 >= want || read >= want || dry >= 20) {
                break;
            }
            let qs = super::search::describe(sl);
            let before = t.rows.len();
            let mut served: Option<String> = None;
            let mut whole = true;
            for pass in 0..2 {
                if (t.rows.len() as f64) >= want || want.is_nan() || (many && read >= want) {
                    break;
                }
                let mut ask = (want - t.rows.len() as f64 + 10.).min(100.);
                if many {
                    ask = ask.min(want - read);
                }
                let mut input = json!({ "q": qs, "limit": jnum(ask) });
                let from = match n {
                    _ if !many => offset,
                    0 => offset % 100.,
                    _ => 0.,
                };
                if from != 0. && !from.is_nan() {
                    input["offset"] = jnum(from);
                }
                if pass == 1
                    && let Some(p) = &served
                {
                    input["exclude"] = json!(p);
                }
                let r = look
                    .call("companies.find", &input, &format!("_plan:{pass}"))
                    .await?;
                usd += r.cost_usd;
                if r.provider.is_some() {
                    served.clone_from(&r.provider);
                }
                if r.kind == "hit" {
                    let rows = r
                        .data
                        .as_ref()
                        .and_then(|d| d["rows"].as_array().cloned())
                        .unwrap_or_default();
                    let got = rows.len() as f64;
                    let count = r.data.as_ref().and_then(|d| d["count"].as_f64());
                    whole &= got < ask.min(100. - from) && count.is_none_or(|c| c <= from + got);
                    read += got;
                    for x in rows {
                        if (t.rows.len() as f64) < want {
                            t.take(with(&x, &[("source", json!("Shared database"))]));
                        }
                    }
                }
            }
            // The whole search came back in one go: narrower ones can't add anyone.
            if n == 0 && skip == 0 && whole {
                break;
            }
            dry = if t.rows.len() > before { 0 } else { dry + 1 };
        }
    }
    Ok((t.rows, usd))
}

/// Node `pullSource`: a source into the plan's table (made on the first pull).
pub async fn pull_source(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    id: &str,
    source: &Value,
    o: &Gather,
) -> Result<Value> {
    let mut p = raw(db, ws, id).await?;
    let mut sources = sources_of(&p);
    let Some(i) = sources.iter().position(|x| x["id"] == *source) else {
        return say("That source isn't in the plan");
    };
    let table = plan_table(db, ws, id, &mut p).await?;
    let (rows, usd) =
        gather_from(&Live { db, data, ws }, &p["breakdown"], &mut sources[i], o).await?;
    let with_domain: Vec<Value> = rows
        .iter()
        .filter(|r| truthy(&r["domain"]))
        .cloned()
        .collect();
    super::search::index_companies(db, &with_domain).await?;
    let before = super::tbl::row_count(db, &table).await?;
    gtm_engine::tables::add_rows(db, &table, &rows, "plan").await?;
    let after = super::tbl::row_count(db, &table).await?;
    let x = &mut sources[i];
    x["status"] = json!("pulled");
    x["pulled"] = jnum(super::tbl::numd(&x["pulled"], 0.) + (after - before) as f64);
    x["pulls"] = jnum(super::tbl::numd(&x["pulls"], 0.) + 1.);
    add_credits(x, usd);
    save_sources(db, id, &sources).await?;
    super::shared::contribute_quietly(db, ws).await; // Anonymous counts for others in this market.
    Ok(
        json!({ "plan": get_plan(db, ws, id).await?, "added": after - before, "found": rows.len(), "table_id": table }),
    )
}

async fn domain_col(db: &PgPool, table: &str) -> Result<Option<uuid::Uuid>> {
    Ok(super::tbl::cols(db, table)
        .await?
        .into_iter()
        .find(|c| c.key == "domain")
        .map(|c| c.id))
}
const NO_DOMAIN: &str = "r.table_id::text = $1 and not exists (select 1 from cells c where c.row_id = r.id and c.column_id = $2 and coalesce(c.value->>'display','') <> '')";

/// Node `findMissingDomains`: rows that came without a website get the Domain waterfall, run on those rows only.
pub async fn find_missing_domains(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let p = raw(db, ws, id).await?;
    if !truthy(&p["table_id"]) {
        return say("Pull a source first");
    }
    let table = s(&p["table_id"]);
    let cols = super::tbl::cols(db, &table).await?;
    let dom = cols.iter().find(|c| c.key == "domain").map(|c| c.id);
    let missing: Vec<String> =
        sqlx::query_scalar(&format!("select r.id::text from rows r where {NO_DOMAIN}"))
            .bind(&table)
            .bind(dom)
            .fetch_all(db)
            .await?;
    if missing.is_empty() {
        return Ok(json!({ "ran": 0 }));
    }
    let key = match cols.iter().find(|c| c.config["wtype"] == "domain") {
        Some(c) => c.key.clone(),
        None => {
            let item = super::columns::item("domain")
                .ok_or_else(|| Error::Say("Unknown column".into()))?;
            let mapping = super::columns::guess_mapping(
                item,
                &super::columns::map_options(db, &table).await?,
            );
            let r = super::columns::add_by_hand(
                db,
                ws,
                &table,
                &json!({ "item": "domain", "mapping": mapping, "run": "none" }),
            )
            .await?;
            s(&r["key"])
        }
    };
    super::tbl::run(db, &table, std::slice::from_ref(&key), "ui", Some(&missing)).await?;
    Ok(json!({ "ran": missing.len(), "key": key }))
}

/// Node `missingDomains`: rows without a website.
pub async fn missing_domains(db: &PgPool, table: &Value) -> Result<i64> {
    if !truthy(table) {
        return Ok(0);
    }
    let t = s(table);
    let dom = domain_col(db, &t).await?;
    Ok(sqlx::query_scalar(&format!(
        "select count(*)::int8 from rows r where {NO_DOMAIN}"
    ))
    .bind(&t)
    .bind(dom)
    .fetch_one(db)
    .await?)
}

/// Canned look-ups for checks: answers served in order per operation, every call recorded.
pub struct Canned {
    pub answers: std::sync::Mutex<HashMap<String, std::collections::VecDeque<Value>>>,
    pub calls: std::sync::Mutex<Vec<Value>>,
}
impl Canned {
    /// `answers`: `{ op: [{ kind, data, costUsd, provider }] }`.
    pub fn new(answers: &Value) -> Self {
        let mut m = HashMap::new();
        for (k, v) in answers.as_object().into_iter().flatten() {
            m.insert(k.clone(), v.as_array().cloned().unwrap_or_default().into());
        }
        Self {
            answers: std::sync::Mutex::new(m),
            calls: std::sync::Mutex::new(vec![]),
        }
    }
}
impl Lookup for Canned {
    async fn call(&self, op: &str, input: &Value, column_key: &str) -> Result<OpResult> {
        self.calls
            .lock()
            .expect("lock")
            .push(json!({ "op": op, "input": input, "col": column_key }));
        let a = self
            .answers
            .lock()
            .expect("lock")
            .get_mut(op)
            .and_then(std::collections::VecDeque::pop_front)
            .unwrap_or_else(|| json!({ "kind": "miss", "costUsd": 0 }));
        Ok(OpResult {
            kind: s(&a["kind"]),
            data: a.get("data").cloned(),
            raw: None,
            cost_usd: js::to_number(&a["costUsd"]),
            provider: a.get("provider").and_then(Value::as_str).map(str::to_owned),
            treg_call_id: None,
            retryable: None,
            message: a.get("message").and_then(Value::as_str).map(str::to_owned),
        })
    }
}
