//! HubSpot → warehouse (Node `connectors/hubspot.ts`), read through the company's Composio connection (Node read it
//! through Nango; Nango is gone). First load: companies, then deals, then contacts, with HubSpot's list endpoint (100 a
//! page), 10 pages a run. After that: what changed since the last run, with the search endpoint (sorted by
//! last-modified; search stops at 10,000 results, so a big day restarts from the last record seen). A 429 waits
//! (Retry-After, else 10 s). Companies become accounts (entities, by website) and wh.identity; deals go to wh.deals
//! linked to their company's account, with "how did you hear about us" when the CRM has such a field.

use super::super::store::put_raw;
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh};
use super::domain_of;
use crate::toolkit::js;
use futures::future::BoxFuture;
use gtm_connections::proxy::{self, Req};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const PAGES_PER_RUN: usize = 10;
pub const TOOL: &str = "hubspot";
const HS: &str = "https://api.hubapi.com";
const OBJECTS: [&str; 3] = ["companies", "deals", "contacts"];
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
    let r = Req {
        endpoint: format!("{HS}{path}"),
        method: Some(method.into()),
        body,
        ..Default::default()
    };
    let got = proxy::proxy_raw(&w.db, &w.composio_base, company, TOOL, &r)
        .await
        .map_err(|e| {
            if e.status == 404 {
                SyncError::NotConnected
            } else {
                SyncError::Failed(e.to_string())
            }
        })?;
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
            let co = &ctx.company;
            let mut c: Map<String, Value> = ctx.cursor.clone();
            // Connected again: another HubSpot's deals must never mix with this one's.
            let via = super::super::store::sign_in_of(&w.db, co, TOOL).await;
            if c.get("via").and_then(Value::as_str) != via.as_deref() {
                let again = c.get("via").is_some_and(|v| !v.is_null());
                let now = match call(w, co, "GET", "/account-info/v3/details", None).await {
                    Ok(d) if !d["portalId"].is_null() => Some(d["portalId"].clone()),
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
                    if c.get("portal")
                        .is_some_and(|was| !was.is_null() && *was != now)
                    {
                        super::super::store::start_over(&w.db, co, "hubspot").await?;
                        c.clear();
                    }
                    c.insert("portal".into(), now);
                    c.insert("via".into(), json!(via));
                }
            }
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
            if c.get("stage").and_then(Value::as_str) != Some("changes") {
                // First load, object by object.
                let obj = c
                    .get("stage")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("companies")
                    .to_owned();
                if !c.get("started").is_some_and(js::truthy) {
                    c.insert("started".into(), json!(ctx.now.timestamp_millis()));
                }
                let mut after = c.get("after").and_then(Value::as_str).map(str::to_owned);
                for _ in 0..PAGES_PER_RUN {
                    let mut p: Vec<&str> = props(&obj).to_vec();
                    if obj == "deals"
                        && let Some(h) = &heard
                    {
                        p.push(h);
                    }
                    let assoc = if obj == "deals" {
                        "&associations=companies"
                    } else {
                        ""
                    };
                    let tail = after
                        .as_ref()
                        .map(|a| format!("&after={a}"))
                        .unwrap_or_default();
                    let j = call(w, co, "GET", &format!("/crm/v3/objects/{obj}?limit=100&archived=false&properties={}{assoc}{tail}", p.join(",")), None).await?;
                    let res = j["results"].as_array().cloned().unwrap_or_default();
                    rows += save(w, co, &obj, &res, heard.as_deref()).await?;
                    after = after_of(&j);
                    if after.is_none() {
                        break;
                    }
                }
                if let Some(a) = after {
                    c.insert("stage".into(), json!(obj));
                    c.insert("after".into(), json!(a));
                    return Ok(RunResult {
                        rows,
                        cursor: Value::Object(c),
                        more: true,
                    });
                }
                let i = OBJECTS.iter().position(|o| *o == obj).map_or(0, |i| i + 1);
                let Some(next) = OBJECTS.get(i) else {
                    // Changes are read from when the first load started (minus a minute), so nothing edited during it is missed.
                    let started = js::to_number(&c["started"]) - 60_000.;
                    let since: Map<String, Value> = OBJECTS
                        .iter()
                        .map(|o| ((*o).to_owned(), js::jnum(started)))
                        .collect();
                    return Ok(RunResult {
                        rows,
                        cursor: json!({ "heard": heard, "stage": "changes", "since": since, "portal": c.get("portal"), "via": c.get("via") }),
                        more: false,
                    });
                };
                c.insert("stage".into(), json!(next));
                c.remove("after");
                return Ok(RunResult {
                    rows,
                    cursor: Value::Object(c),
                    more: true,
                });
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
                let mut pages = 0;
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
                    pages += 1;
                    if after
                        .as_ref()
                        .is_some_and(|a| js::to_number(&json!(a)) >= 9_800.)
                    {
                        // Search's 10,000 cap: restart from the newest seen.
                        after = None;
                        more = true;
                    }
                    if after.is_none() || pages >= PAGES_PER_RUN * 5 {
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
            Ok(RunResult {
                rows,
                cursor: json!({ "heard": heard, "stage": "changes", "since": since, "portal": c.get("portal"), "via": c.get("via") }),
                more,
            })
        })
    }
}
