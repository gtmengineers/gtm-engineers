//! HubSpot → warehouse (Node `connectors/hubspot.ts`), read with the company's own key, or through its Composio connection (Node read it
//! through Nango; Nango is gone). First load: deals with their companies, then the companies and people
//! changed in the last 3 months, then the older ones when they are few or wanted (100 a page), 10 pages a run. After that: what changed since the last run, with the search endpoint (sorted by
//! last-modified; search stops at 10,000 results, so a big day restarts from the last record seen). A 429 waits
//! (Retry-After, else 10 s). Companies become accounts (entities, by website) and wh.identity; deals go to wh.deals
//! linked to their company's account, with "how did you hear about us" when the CRM has such a field.

use super::super::store::put_raw;
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh};
use super::domain_of;
use crate::toolkit::js;
use futures::future::BoxFuture;
use gtm_connections::hubspot_key;
use gtm_connections::proxy::{self, Req};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const PAGES_PER_RUN: usize = 10;
/// On the company's own key: straight on, chunk after chunk.
const PAGES_DIRECT: usize = 60;
pub const TOOL: &str = "hubspot";
const HS: &str = "https://api.hubapi.com";
const OBJECTS: [&str; 3] = ["companies", "deals", "contacts"];
/// Search gives 10,000 records at most, 200 a page.
const SEARCH_END: f64 = 9_800.;
/// The people and companies changed in the last 3 months come in first, 50,000 of each at most.
const DAY: i64 = 86_400_000;
const RECENT_DAYS: i64 = 92;
const RECENT_MOST: i64 = 50_000;
/// What is older comes in by itself up to this many calls (250,000 records). Past that the person chooses.
pub const OLDER_CALLS: i64 = 2_500;
fn modified(o: &str) -> &'static str {
    if o == "contacts" {
        "lastmodifieddate"
    } else {
        "hs_lastmodifieddate"
    }
}
fn props(o: &str) -> &'static [&'static str] {
    match o {
        "companies" => &[
            "name",
            "domain",
            "website",
            "industry",
            "numberofemployees",
            "annualrevenue",
            "country",
            "lifecyclestage",
            "hs_lastmodifieddate",
            "createdate",
        ],
        "deals" => &[
            "dealname",
            "dealstage",
            "pipeline",
            "amount",
            "deal_currency_code",
            "createdate",
            "closedate",
            "hs_is_closed_won",
            "hs_is_closed",
            "hs_analytics_source",
            "hs_lastmodifieddate",
        ],
        _ => &[
            "email",
            "firstname",
            "lastname",
            "jobtitle",
            "company",
            "lifecyclestage",
            "hs_analytics_source",
            "lastmodifieddate",
            "createdate",
        ],
    }
}

pub struct Hubspot;

/// Retry-After in ms (seconds or an HTTP date), 0 when none.
pub fn retry_after_ms(h: Option<String>, now_ms: f64) -> i64 {
    let Some(h) = h else { return 0 };
    let h = h.trim();
    if let Ok(s) = h.parse::<f64>() {
        return (s * 1000.).max(0.) as i64;
    }
    chrono::DateTime::parse_from_rfc2822(h)
        .map(|t| (t.timestamp_millis() as f64 - now_ms).max(0.) as i64)
        .unwrap_or(0)
}

async fn call(w: &Wh, company: &str, method: &str, path: &str, body: Option<Value>) -> SR<Value> {
    let mut r = Req {
        endpoint: path.into(),
        method: Some(method.into()),
        body,
        ..Default::default()
    };
    // The company's own key first: none of it goes through Composio then.
    let got = match hubspot_key::of(&w.db, company).await? {
        Some(key) => hubspot_key::send(&w.hubspot_base, &key, &r).await,
        None => {
            r.endpoint = format!("{HS}{path}");
            proxy::proxy_raw(&w.db, &w.composio_base, company, TOOL, &r).await
        }
    };
    let got = got.map_err(|e| {
        if e.status == 404 {
            SyncError::NotConnected
        } else {
            SyncError::Failed(e.to_string())
        }
    })?;
    if got.status == 429 && got.data["policyName"] == "DAILY" {
        return Err(SyncError::RateLimited(3_600_000));
    }
    if got.status == 429 {
        let ms = retry_after_ms(
            got.header("retry-after"),
            chrono::Utc::now().timestamp_millis() as f64,
        );
        return Err(SyncError::RateLimited(if ms > 0 { ms } else { 10_000 }));
    }
    if got.status >= 400 {
        return Err(SyncError::Failed(format!(
            "{}: {}",
            got.status,
            got.message()
        )));
    }
    Ok(got.data)
}

static HEARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)hear about|heard about|how did you (find|hear)|referral source|lead source")
        .expect("re")
});

async fn find_heard_prop(w: &Wh, company: &str) -> Option<String> {
    let j = call(w, company, "GET", "/crm/v3/properties/deals", None)
        .await
        .ok()?;
    j["results"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| {
            !js::truthy(&p["hidden"])
                && HEARD.is_match(&format!("{} {}", js::tpl(&p["label"]), js::tpl(&p["name"])))
        })
        .map(|p| js::tpl(&p["name"]))
}

fn opt_text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        x => Some(js::string(x)),
    }
}
/// `x || null` for a string property.
fn or_null(v: &Value) -> Option<String> {
    opt_text(v).filter(|s| !s.is_empty())
}

/// Save one page: raw objects, then accounts or deals. Returns rows new or changed.
pub(crate) async fn save_company(
    w: &Wh,
    company: &str,
    source: &str,
    ext: &str,
    domain: &str,
    name: &Value,
) -> SR<()> {
    let id: String = sqlx::query_scalar(
        "insert into entities (workspace_id, kind, key, attrs) values ($1::uuid, 'company', $2, $3::jsonb)
         on conflict (workspace_id, kind, key) do update set updated_at = now() returning id::text",
    )
    .bind(company)
    .bind(domain)
    .bind(json!({ "name": name }))
    .fetch_one(&w.db)
    .await?;
    sqlx::query(
        "insert into wh.identity (company_id, source, external_id, entity_id, matched_by) values ($1::uuid, $2, $3, $4::uuid, 'domain')
         on conflict (company_id, source, external_id) do update set entity_id = excluded.entity_id",
    )
    .bind(company)
    .bind(source)
    .bind(ext)
    .bind(id)
    .execute(&w.db)
    .await?;
    Ok(())
}
pub(crate) async fn account_of(
    w: &Wh,
    company: &str,
    source: &str,
    ext: &str,
) -> SR<Option<String>> {
    Ok(sqlx::query_scalar(
        "select entity_id::text from wh.identity where company_id::text = $1 and source = $2 and external_id = $3",
    )
    .bind(company)
    .bind(source)
    .bind(ext)
    .fetch_optional(&w.db)
    .await?)
}
/// Deals read before their company was: linked once it is in. `at` finds the company's id in the deal as kept.
pub(crate) async fn link_deals(w: &Wh, company: &str, source: &str, at: &str) -> SR<()> {
    sqlx::query(&format!(
        "update wh.deals d set account_id = i.entity_id from wh.raw r join wh.identity i on i.company_id = r.company_id and i.source = r.source and i.external_id = 'account:' || ({at})
          where d.company_id = $1::uuid and d.source = $2 and d.account_id is null
            and r.company_id = d.company_id and r.source = d.source and r.object = 'deal' and r.external_id = d.external_id"
    ))
    .bind(company)
    .bind(source)
    .execute(&w.db)
    .await?;
    Ok(())
}
/// One deal row (the same upsert for every CRM).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn save_deal(
    w: &Wh,
    company: &str,
    source: &str,
    ext: &str,
    account: Option<String>,
    name: Option<String>,
    stage: Option<String>,
    amount: Option<f64>,
    currency: Option<String>,
    created: Option<String>,
    closed: Option<String>,
    won: Option<bool>,
    heard: Option<String>,
) -> SR<()> {
    sqlx::query(
        "insert into wh.deals (company_id, source, external_id, account_id, name, stage, amount, currency, created_at, closed_at, won, heard_about, updated_at)
         values ($1::uuid, $2, $3, $4::uuid, $5, $6, $7::float8::numeric, $8, $9::timestamptz, $10::timestamptz, $11, $12, now())
         on conflict (company_id, source, external_id) do update set account_id = coalesce(excluded.account_id, wh.deals.account_id), name = excluded.name, stage = excluded.stage,
           amount = excluded.amount, currency = excluded.currency, created_at = excluded.created_at, closed_at = excluded.closed_at, won = excluded.won, heard_about = excluded.heard_about, updated_at = now()",
    )
    .bind(company)
    .bind(source)
    .bind(ext)
    .bind(account)
    .bind(name)
    .bind(stage)
    .bind(amount)
    .bind(currency)
    .bind(created)
    .bind(closed)
    .bind(won)
    .bind(heard)
    .execute(&w.db)
    .await?;
    Ok(())
}

async fn save(w: &Wh, company: &str, obj: &str, items: &[Value], heard: Option<&str>) -> SR<i64> {
    let object = match obj {
        "companies" => "company",
        "deals" => "deal",
        _ => "contact",
    };
    let raw: Vec<(String, Value)> = items
        .iter()
        .map(|r| (js::tpl(&r["id"]), r.clone()))
        .collect();
    let n = put_raw(&w.db, company, "hubspot", object, &raw).await?;
    if obj == "companies" {
        for c in items {
            let p = &c["properties"];
            let d = domain_of(if js::truthy(&p["domain"]) {
                &p["domain"]
            } else {
                &p["website"]
            });
            if d.is_empty() {
                continue;
            }
            save_company(
                w,
                company,
                "hubspot",
                &format!("company:{}", js::tpl(&c["id"])),
                &d,
                &p["name"],
            )
            .await?;
        }
    }
    if obj == "deals" {
        for d in items {
            let p = &d["properties"];
            let co = match &d["associations"]["companies"]["results"][0]["id"] {
                Value::Null => d.get("__company").cloned().unwrap_or(Value::Null),
                v => v.clone(),
            };
            let acc = match &co {
                Value::Null => None,
                v => {
                    account_of(w, company, "hubspot", &format!("company:{}", js::string(v))).await?
                }
            };
            let closed = p["hs_is_closed"] == "true";
            let won = p["hs_is_closed_won"] == "true";
            let amount = if js::truthy(&p["amount"]) {
                Some(js::to_number(&p["amount"]))
            } else {
                None
            };
            let heard_v = match heard {
                Some(h) => opt_text(&p[h]),
                None => opt_text(&p["hs_analytics_source"]),
            };
            save_deal(
                w,
                company,
                "hubspot",
                &js::tpl(&d["id"]),
                acc,
                opt_text(&p["dealname"]),
                opt_text(&p["dealstage"]),
                amount,
                opt_text(&p["deal_currency_code"]),
                or_null(&p["createdate"]),
                if closed {
                    or_null(&p["closedate"])
                } else {
                    None
                },
                closed.then_some(won),
                heard_v,
            )
            .await?;
        }
    }
    Ok(n)
}

/// Deals found by search don't carry their company: read the links in one batch call.
async fn attach_companies(w: &Wh, company: &str, deals: &mut [Value]) {
    if deals.is_empty() {
        return;
    }
    let inputs: Vec<Value> = deals
        .iter()
        .map(|d| json!({ "id": js::tpl(&d["id"]) }))
        .collect();
    let j = call(
        w,
        company,
        "POST",
        "/crm/v4/associations/deals/companies/batch/read",
        Some(json!({ "inputs": inputs })),
    )
    .await
    .unwrap_or_else(|_| json!({ "results": [] }));
    let mut m: Vec<(String, String)> = vec![];
    for r in j["results"].as_array().into_iter().flatten() {
        let to = match &r["to"][0]["toObjectId"] {
            Value::Null => String::new(),
            v => js::string(v),
        };
        m.push((js::tpl(&r["from"]["id"]), to));
    }
    for d in deals.iter_mut() {
        let id = js::tpl(&d["id"]);
        let hit = m
            .iter()
            .rev()
            .find(|x| x.0 == id)
            .map(|x| x.1.clone())
            .filter(|s| !s.is_empty());
        if let Value::Object(o) = d {
            o.insert("__company".into(), hit.map_or(Value::Null, Value::String));
        }
    }
}

/// The first load, so that a large HubSpot is useful within minutes: every deal with its company, then the companies and
/// people changed in the last 3 months. Anything older comes in behind that (`rest`, see [`older`]).
async fn first_load(
    w: &Wh,
    co: &str,
    mut c: Map<String, Value>,
    heard: Option<&str>,
    ctx: &RunCtx,
    pages: usize,
) -> SR<RunResult> {
    let mut rows = 0;
    if !c.get("started").is_some_and(js::truthy) {
        c.insert("started".into(), json!(ctx.now.timestamp_millis()));
    }
    let obj = match c.get("stage").and_then(Value::as_str) {
        Some("companies") => "companies",
        Some("contacts") => "contacts",
        _ => "deals",
    };
    if !ctx.room && obj == "deals" {
        c.insert("paused".into(), json!(true));
        return Ok(RunResult {
            rows,
            cursor: Value::Object(c),
            more: false,
        });
    }
    let mut after = c.get("after").and_then(Value::as_str).map(str::to_owned);
    let mut whole = false;
    for _ in 0..pages {
        if obj == "deals" {
            let j = page(w, co, obj, after.as_deref(), heard).await?;
            let res = j["results"].as_array().cloned().unwrap_or_default();
            companies_of(w, co, &res).await?;
            rows += save(w, co, obj, &res, heard).await?;
            after = after_of(&j);
        } else {
            let from = ctx.now.timestamp_millis() - RECENT_DAYS * DAY;
            let until = c.get("until").and_then(Value::as_i64);
            let mut filters = vec![
                json!({ "propertyName": modified(obj), "operator": "GTE", "value": from.to_string() }),
            ];
            if let Some(u) = until {
                filters.push(json!({ "propertyName": modified(obj), "operator": "LTE", "value": u.to_string() }));
            }
            let mut body = json!({ "filterGroups": [{ "filters": filters }], "sorts": [{ "propertyName": modified(obj), "direction": "DESCENDING" }],
                "properties": props(obj), "limit": 200 });
            if let Some(a) = &after {
                body["after"] = json!(a);
            }
            let j = call(
                w,
                co,
                "POST",
                &format!("/crm/v3/objects/{obj}/search"),
                Some(body),
            )
            .await?;
            let res = j["results"].as_array().cloned().unwrap_or_default();
            rows += save(w, co, obj, &res, heard).await?;
            let got = c.get("got").and_then(Value::as_i64).unwrap_or(0) + res.len() as i64;
            c.insert("got".into(), json!(got));
            after = after_of(&j);
            if after.is_some() && got >= RECENT_MOST {
                after = None;
            } else if after
                .as_ref()
                .is_some_and(|a| js::to_number(&json!(a)) > SEARCH_END)
            {
                // Search's 10,000 cap: on from the oldest seen, unless all of them changed at the same moment.
                let oldest = res
                    .last()
                    .and_then(|r| {
                        js::parse_date(
                            &opt_text(&r["properties"][modified(obj)]).unwrap_or_default(),
                        )
                    })
                    .map(|t| t as i64);
                after = None;
                if let Some(o) = oldest.filter(|o| until.is_none_or(|u| *o < u)) {
                    c.insert("until".into(), json!(o));
                    continue;
                }
            }
        }
        if after.is_none() {
            whole = true;
            break;
        }
    }
    let more = |c: Map<String, Value>| RunResult {
        rows,
        cursor: Value::Object(c),
        more: true,
    };
    if !whole {
        c.insert("stage".into(), json!(obj));
        match after {
            Some(a) => c.insert("after".into(), json!(a)),
            // The next search window starts at its first page.
            None => c.remove("after"),
        };
        return Ok(more(c));
    }
    for k in ["after", "until", "got"] {
        c.remove(k);
    }
    if obj != "deals" {
        // How many there are in all: one search, no filter.
        let j = call(
            w,
            co,
            "POST",
            &format!("/crm/v3/objects/{obj}/search"),
            Some(json!({ "limit": 1, "properties": ["createdate"] })),
        )
        .await?;
        let total = j["total"].as_i64().unwrap_or(0);
        let have: i64 = sqlx::query_scalar("select count(*) from wh.raw where company_id = $1::uuid and source = 'hubspot' and object = $2")
            .bind(co)
            .bind(if obj == "companies" { "company" } else { "contact" })
            .fetch_one(&w.db)
            .await?;
        if total > have {
            let r = c
                .entry("rest")
                .or_insert_with(|| json!({ "list": [], "totals": {} }));
            if let Some(l) = r["list"].as_array_mut() {
                l.push(json!(obj));
            }
            r["totals"][obj] = json!(total);
        }
    }
    let next = match obj {
        "deals" => "companies",
        "companies" => "contacts",
        _ => {
            // Changes are read from when the first load started (minus a minute), so nothing edited during it is missed.
            let started = js::to_number(&c["started"]) - 60_000.;
            let since: Map<String, Value> = OBJECTS
                .iter()
                .map(|o| ((*o).to_owned(), js::jnum(started)))
                .collect();
            c.insert("since".into(), json!(since));
            c.insert("stage".into(), json!("changes"));
            c.insert("read".into(), json!(ctx.now.timestamp_millis()));
            c.remove("started");
            let rest = c.get("rest").and_then(Value::as_object).cloned();
            let go = rest.as_ref().is_some_and(|r| wanted(r, ctx));
            let mut out = with_rest(rows, c, rest);
            out.more = go;
            return Ok(out);
        }
    };
    c.insert("stage".into(), json!(next));
    Ok(more(c))
}

/// 100 of a kind, by HubSpot's own list (it has no limit, and no order).
async fn page(w: &Wh, co: &str, obj: &str, after: Option<&str>, heard: Option<&str>) -> SR<Value> {
    let mut p: Vec<&str> = props(obj).to_vec();
    let mut tail = String::new();
    if obj == "deals" {
        p.extend(heard);
        tail.push_str("&associations=companies");
    }
    if let Some(a) = after {
        tail.push_str(&format!("&after={a}"));
    }
    call(
        w,
        co,
        "GET",
        &format!(
            "/crm/v3/objects/{obj}?limit=100&archived=false&properties={}{tail}",
            p.join(",")
        ),
        None,
    )
    .await
}

/// The companies these deals belong to, read before them, so each deal is linked at once.
async fn companies_of(w: &Wh, co: &str, deals: &[Value]) -> SR<()> {
    let mut ids: Vec<String> = deals
        .iter()
        .map(|d| &d["associations"]["companies"]["results"][0]["id"])
        .filter(|v| !v.is_null())
        .map(js::string)
        .collect();
    ids.sort();
    ids.dedup();
    let known: Vec<String> = sqlx::query_scalar("select external_id from wh.raw where company_id = $1::uuid and source = 'hubspot' and object = 'company' and external_id = any($2)")
        .bind(co)
        .bind(&ids)
        .fetch_all(&w.db)
        .await?;
    ids.retain(|i| !known.contains(i));
    if ids.is_empty() {
        return Ok(());
    }
    let inputs: Vec<Value> = ids.iter().map(|i| json!({ "id": i })).collect();
    let j = call(
        w,
        co,
        "POST",
        "/crm/v3/objects/companies/batch/read",
        Some(json!({ "properties": props("companies"), "inputs": inputs })),
    )
    .await?;
    let res = j["results"].as_array().cloned().unwrap_or_default();
    save(w, co, "companies", &res, None).await?;
    Ok(())
}

/// Calls the older records of a large CRM still need: HubSpot's list gives everything, 100 at a time.
pub fn calls_left(rest: &Map<String, Value>) -> i64 {
    let done = rest.get("pages").and_then(Value::as_i64).unwrap_or(0);
    let all: i64 = rest["list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| rest["totals"][o.as_str()?].as_i64())
        .map(|n| (n + 99) / 100)
        .sum();
    (all - done).max(0)
}
/// Do the older ones come in? All of them when the person said so; by themselves when they are few enough.
fn wanted(rest: &Map<String, Value>, ctx: &RunCtx) -> bool {
    match ctx.older.as_deref() {
        Some("all") => true,
        Some(_) => false,
        None => {
            calls_left(rest) + rest.get("pages").and_then(Value::as_i64).unwrap_or(0) <= OLDER_CALLS
        }
    }
}

/// The next pages of what is older than the last 3 months.
async fn older(
    w: &Wh,
    co: &str,
    rest: &mut Map<String, Value>,
    heard: Option<&str>,
    pages: usize,
) -> SR<i64> {
    let mut rows = 0;
    let Some(obj) = rest["list"][0].as_str().map(str::to_owned) else {
        return Ok(0);
    };
    let mut after = rest.get("after").and_then(Value::as_str).map(str::to_owned);
    for _ in 0..pages {
        let j = page(w, co, &obj, after.as_deref(), heard).await?;
        let res = j["results"].as_array().cloned().unwrap_or_default();
        rows += save(w, co, &obj, &res, heard).await?;
        let read = rest.get("pages").and_then(Value::as_i64).unwrap_or(0) + 1;
        rest.insert("pages".into(), json!(read));
        after = after_of(&j);
        if after.is_none() {
            break;
        }
    }
    match after {
        Some(a) => {
            rest.insert("after".into(), json!(a));
        }
        None => {
            for k in ["after", "pages"] {
                rest.remove(k);
            }
            if let Some(l) = rest.get_mut("list").and_then(Value::as_array_mut) {
                l.remove(0);
            }
        }
    }
    Ok(rows)
}

fn with_rest(rows: i64, mut c: Map<String, Value>, rest: Option<Map<String, Value>>) -> RunResult {
    let rest = rest.filter(|r| r["list"].as_array().is_some_and(|l| !l.is_empty()));
    let more = rest.is_some();
    match rest {
        Some(r) => c.insert("rest".into(), Value::Object(r)),
        None => c.remove("rest"),
    };
    RunResult {
        rows,
        cursor: Value::Object(c),
        more,
    }
}

fn after_of(j: &Value) -> Option<String> {
    match &j["paging"]["next"]["after"] {
        Value::Null => None,
        v => Some(js::string(v)).filter(|s| !s.is_empty()),
    }
}

impl Connector for Hubspot {
    fn meta(&self) -> Meta {
        super::meta("hubspot")
    }
    fn run<'a>(&'a self, w: &'a Wh, ctx: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            if ctx.connection.is_none() {
                return Err(SyncError::NotConnected);
            }
            let mut ctx = ctx;
            let co = &ctx.company.clone();
            let mut c: Map<String, Value> = ctx.cursor.clone();
            // Connected again: another HubSpot's deals must never mix with this one's.
            let key = hubspot_key::of(&w.db, co).await?;
            let direct = key.is_some();
            let via = match &key {
                Some(k) => Some(hubspot_key::mark(k)),
                None => super::super::store::sign_in_of(&w.db, co, TOOL).await,
            };
            if c.get("via").and_then(Value::as_str) != via.as_deref() {
                let again = c.get("via").is_some_and(|v| !v.is_null());
                let now = match call(w, co, "GET", "/account-info/v3/details", None).await {
                    Ok(d) if !d["portalId"].is_null() => Some(d["portalId"].clone()),
                    // A key that may not say which HubSpot it is for: counted as another one, and read from the start.
                    Err(SyncError::Failed(m)) if direct && m.starts_with("403") => Some(json!(via)),
                    // Signed in anew and not known to which HubSpot: nothing is read until that's sure.
                    Err(e) if again => return Err(e),
                    Ok(_) if again => {
                        return Err(SyncError::Failed(
                            "HubSpot didn't say which account this is · it's tried again".into(),
                        ));
                    }
                    _ => None,
                };
                if let Some(now) = now {
                    // Not known which one was read before: with a key that is counted as another too.
                    let other = match c.get("portal").filter(|was| !was.is_null()) {
                        Some(was) => *was != now,
                        None => direct && c.contains_key("stage"),
                    };
                    if other {
                        super::super::store::start_over(&w.db, co, "hubspot").await?;
                        c.clear();
                    }
                    c.insert("portal".into(), now);
                    c.insert("via".into(), json!(via));
                }
            }
            // On its own key nothing is counted against Composio: all of it comes in, unless they keep the last 3 months.
            if direct {
                ctx.room = true;
                ctx.older.get_or_insert_with(|| "all".into());
                c.insert("direct".into(), json!(true));
            } else {
                c.remove("direct");
            }
            let pages = if direct { PAGES_DIRECT } else { PAGES_PER_RUN };
            if !c.contains_key("heard") {
                c.insert(
                    "heard".into(),
                    find_heard_prop(w, co)
                        .await
                        .map_or(Value::Null, Value::String),
                );
            }
            let heard = c["heard"].as_str().map(str::to_owned);
            let mut rows = 0;
            let stage = c.get("stage").and_then(Value::as_str).unwrap_or("");
            // A first load begun by an older version, in another order, starts over: what is in stays.
            if stage != "changes" && c.get("v") != Some(&json!(2)) {
                for k in ["stage", "after", "started"] {
                    c.remove(k);
                }
                c.insert("v".into(), json!(2));
            }
            if c.get("stage").and_then(Value::as_str) != Some("changes") {
                return first_load(w, co, c, heard.as_deref(), &ctx, pages).await;
            }
            let mut rest = c.get("rest").and_then(Value::as_object).cloned();
            // While the older records come in, chunk after chunk, what changed is read once an hour.
            let go = rest.as_ref().is_some_and(|r| wanted(r, &ctx));
            if go
                && ctx.room
                && ctx.now.timestamp_millis() - c.get("read").and_then(Value::as_i64).unwrap_or(0)
                    < 55 * 60_000
            {
                rows += older(w, co, rest.as_mut().expect("rest"), heard.as_deref(), pages).await?;
                return Ok(with_rest(rows, c, rest));
            }
            // Changes since the last run.
            let mut since = c
                .get("since")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut more = false;
            for obj in OBJECTS {
                let mut after: Option<String> = None;
                let mut read = 0;
                let from = since.get(obj).cloned().unwrap_or(json!(0));
                let mut last = js::to_number(&from);
                let mut seen = 0;
                loop {
                    let mut p: Vec<&str> = props(obj).to_vec();
                    if obj == "deals"
                        && let Some(h) = &heard
                    {
                        p.push(h);
                    }
                    let mut body = json!({
                        "filterGroups": [{ "filters": [{ "propertyName": modified(obj), "operator": "GTE", "value": js::string(&from) }] }],
                        "sorts": [{ "propertyName": modified(obj), "direction": "ASCENDING" }], "properties": p, "limit": 200,
                    });
                    if let Some(a) = &after {
                        body["after"] = json!(a);
                    }
                    let j = call(
                        w,
                        co,
                        "POST",
                        &format!("/crm/v3/objects/{obj}/search"),
                        Some(body),
                    )
                    .await?;
                    let mut res = j["results"].as_array().cloned().unwrap_or_default();
                    if obj == "deals" {
                        attach_companies(w, co, &mut res).await;
                    }
                    rows += save(w, co, obj, &res, heard.as_deref()).await?;
                    seen += res.len();
                    for r in &res {
                        let at = match &r["properties"][modified(obj)] {
                            Value::Null => r.get("updatedAt").cloned().unwrap_or(Value::Null),
                            v => v.clone(),
                        };
                        if let Some(t) = js::parse_date(&opt_text(&at).unwrap_or_default())
                            && t > last
                        {
                            last = t;
                        }
                    }
                    after = after_of(&j);
                    read += 1;
                    if after
                        .as_ref()
                        .is_some_and(|a| js::to_number(&json!(a)) >= SEARCH_END)
                    {
                        // Search's 10,000 cap: restart from the newest seen.
                        after = None;
                        more = true;
                    }
                    if after.is_none() || read >= PAGES_PER_RUN * 5 {
                        break;
                    }
                }
                if after.is_some() {
                    more = true;
                }
                if seen > 0 {
                    since.insert(obj.into(), js::jnum(last));
                }
            }
            let mut now = json!({ "heard": heard, "stage": "changes", "since": since, "portal": c.get("portal"), "via": c.get("via"),
                "read": ctx.now.timestamp_millis() });
            if direct {
                now["direct"] = json!(true);
            }
            if let Some(mut r) = rest {
                if go && ctx.room {
                    rows += older(w, co, &mut r, heard.as_deref(), pages).await?;
                } else if go {
                    now["paused"] = json!(true);
                }
                let mut out =
                    with_rest(rows, now.as_object().cloned().unwrap_or_default(), Some(r));
                out.more = more || (out.more && go && ctx.room);
                return Ok(out);
            }
            Ok(RunResult {
                rows,
                cursor: now,
                more,
            })
        })
    }
}
