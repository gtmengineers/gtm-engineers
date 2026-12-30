//! Salesforce → warehouse, through the company's Composio connection (its address is the connection's own, so paths are
//! relative). One way of reading for the first load and for changes: each object in the order it last changed
//! (`SystemModstamp`, then id), 1,000 at a time, from the last record seen. Accounts become companies (by website),
//! opportunities become deals; contacts and leads are kept as they came. Deleted records come too (`queryAll`), and
//! a deleted deal goes. The columns are Salesforce's own names, as the shared CRM view reads them.

use super::super::store::{put_raw, sign_in_of, start_over};
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh};
use super::domain_of;
use super::hubspot::{account_of, link_deals, retry_after_ms, save_company, save_deal};
use futures::future::BoxFuture;
use gtm_connections::proxy::{self, Req};
use serde_json::{Map, Value, json};

pub const TOOL: &str = "salesforce";
const SOURCE: &str = "salesforce";
pub const PAGE: usize = 1000;
const PAGES_PER_RUN: usize = 20;
const API: &str = "/services/data/v60.0";
const EPOCH: &str = "1970-01-01T00:00:00Z";

/// (Salesforce's name, what it's kept as, its columns).
const OBJECTS: [(&str, &str, &str); 4] = [
    (
        "Opportunity",
        "deal",
        "Id, Name, AccountId, StageName, Amount, IsClosed, IsWon, CloseDate, Type, LeadSource, CreatedDate, SystemModstamp, IsDeleted",
    ),
    (
        "Account",
        "account",
        "Id, Name, Website, Industry, NumberOfEmployees, AnnualRevenue, BillingCountry, Type, CreatedDate, SystemModstamp, IsDeleted",
    ),
    (
        "Contact",
        "contact",
        "Id, AccountId, Email, FirstName, LastName, Title, LeadSource, CreatedDate, SystemModstamp, IsDeleted",
    ),
    (
        "Lead",
        "lead",
        "Id, Email, FirstName, LastName, Company, Title, Status, LeadSource, IsConverted, CreatedDate, SystemModstamp, IsDeleted",
    ),
];

pub struct Salesforce;

/// Salesforce's error code, and what it said.
fn said(d: &Value) -> (String, String) {
    let e = if d.is_array() { &d[0] } else { d };
    let s = |k: &str| e[k].as_str().unwrap_or("").to_owned();
    (s("errorCode"), s("message"))
}

enum No {
    /// This Salesforce has no such column or object (several currencies, or leads, are switched on per company).
    Unknown,
    Sync(SyncError),
}
async fn query(w: &Wh, co: &str, soql: &str) -> Result<Vec<Value>, No> {
    let r = Req {
        endpoint: format!("{API}/queryAll"),
        method: Some("GET".into()),
        query: vec![("q".into(), soql.into())],
        ..Default::default()
    };
    let got = proxy::proxy_raw(&w.db, &w.composio_base, co, TOOL, &r)
        .await
        .map_err(|e| {
            No::Sync(if e.status == 404 {
                SyncError::NotConnected
            } else {
                SyncError::Failed(e.to_string())
            })
        })?;
    if got.status >= 400 {
        let (code, words) = said(&got.data);
        return Err(match code.as_str() {
            "INVALID_FIELD" | "INVALID_TYPE" => No::Unknown,
            // The company's own daily calls are used up.
            "REQUEST_LIMIT_EXCEEDED" => No::Sync(SyncError::RateLimited(6 * 3_600_000)),
            _ if got.status == 429 => No::Sync(SyncError::RateLimited(
                retry_after_ms(
                    got.header("retry-after"),
                    chrono::Utc::now().timestamp_millis() as f64,
                )
                .max(60_000),
            )),
            _ => No::Sync(SyncError::Failed(format!(
                "{}: {}",
                got.status,
                if words.is_empty() {
                    got.message()
                } else {
                    words
                }
            ))),
        });
    }
    got.data["records"].as_array().cloned().ok_or_else(|| {
        No::Sync(SyncError::Failed(
            "Salesforce's answer had no records in it".into(),
        ))
    })
}
fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned).filter(|s| !s.is_empty())
}

async fn save(w: &Wh, co: &str, kept_as: &str, items: &[Value]) -> SR<i64> {
    let raw: Vec<(String, Value)> = items
        .iter()
        .filter_map(|r| {
            let mut d = r.as_object()?.clone();
            d.remove("attributes");
            Some((text(&r["Id"])?, Value::Object(d)))
        })
        .collect();
    let n = put_raw(&w.db, co, SOURCE, kept_as, &raw).await?;
    for (id, r) in &raw {
        let gone = r["IsDeleted"] == true;
        match kept_as {
            "account" if !gone => {
                let d = domain_of(&r["Website"]);
                if !d.is_empty() {
                    save_company(w, co, SOURCE, &format!("account:{id}"), &d, &r["Name"]).await?;
                }
            }
            "deal" if gone => {
                sqlx::query("delete from wh.deals where company_id = $1::uuid and source = $2 and external_id = $3")
                    .bind(co)
                    .bind(SOURCE)
                    .bind(id)
                    .execute(&w.db)
                    .await?;
            }
            "deal" => {
                let account = match text(&r["AccountId"]) {
                    Some(a) => account_of(w, co, SOURCE, &format!("account:{a}")).await?,
                    None => None,
                };
                let closed = r["IsClosed"] == true;
                save_deal(
                    w,
                    co,
                    SOURCE,
                    id,
                    account,
                    text(&r["Name"]),
                    text(&r["StageName"]),
                    r["Amount"].as_f64(),
                    text(&r["CurrencyIsoCode"]),
                    text(&r["CreatedDate"]),
                    if closed { text(&r["CloseDate"]) } else { None },
                    closed.then_some(r["IsWon"] == true),
                    text(&r["LeadSource"]),
                )
                .await?;
            }
            _ => {}
        }
    }
    Ok(n)
}

impl Connector for Salesforce {
    fn meta(&self) -> Meta {
        super::meta(SOURCE)
    }
    fn run<'a>(&'a self, w: &'a Wh, ctx: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            if ctx.connection.is_none() {
                return Err(SyncError::NotConnected);
            }
            let co = ctx.company.as_str();
            let mut c: Map<String, Value> = ctx.cursor.clone();
            // Connected again: another Salesforce's deals must never mix with this one's.
            let via = sign_in_of(&w.db, co, TOOL).await;
            if c.get("via").and_then(Value::as_str) != via.as_deref() || !c.contains_key("org") {
                let org = match query(w, co, "SELECT Id FROM Organization LIMIT 1").await {
                    Ok(r) => r.first().and_then(|o| text(&o["Id"])),
                    Err(No::Sync(e)) => return Err(e),
                    Err(No::Unknown) => None,
                };
                let Some(org) = org else {
                    return Err(SyncError::Failed(
                        "Salesforce didn't say which account this is · it's tried again".into(),
                    ));
                };
                if c.get("org").is_some_and(|was| was != &json!(org)) {
                    start_over(&w.db, co, SOURCE).await?;
                    c.clear();
                }
                c.insert("org".into(), json!(org));
                c.insert("via".into(), json!(via));
            }
            let mut at = c
                .get("at")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut currencies = c.get("currencies") != Some(&json!(false));
            // Half of the month's free calls are used by a first load this large: it goes on next month.
            if !ctx.room && c.get("whole") != Some(&json!(true)) {
                c.insert("paused".into(), json!(true));
                return Ok(RunResult {
                    rows: 0,
                    cursor: Value::Object(c),
                    more: false,
                });
            }
            let (mut rows, mut pages, mut more) = (0, 0, false);
            for (object, kept_as, columns) in OBJECTS {
                loop {
                    if pages >= PAGES_PER_RUN {
                        more = true;
                        break;
                    }
                    let when = at
                        .get(object)
                        .and_then(|x| x["when"].as_str())
                        .unwrap_or(EPOCH)
                        .to_owned();
                    let id = at
                        .get(object)
                        .and_then(|x| x["id"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    let money = if currencies && kept_as == "deal" {
                        ", CurrencyIsoCode"
                    } else {
                        ""
                    };
                    let soql = format!(
                        "SELECT {columns}{money} FROM {object} WHERE SystemModstamp > {when} OR (SystemModstamp = {when} AND Id > '{id}') ORDER BY SystemModstamp, Id LIMIT {PAGE}"
                    );
                    pages += 1;
                    let got = match query(w, co, &soql).await {
                        Ok(g) => g,
                        Err(No::Unknown) if !money.is_empty() => {
                            currencies = false;
                            continue;
                        }
                        // Leads can be switched off in a Salesforce.
                        Err(No::Unknown) if object == "Lead" => break,
                        Err(No::Unknown) => {
                            return Err(SyncError::Failed(
                                "403 no permission to read deals and accounts".into(),
                            ));
                        }
                        Err(No::Sync(e)) => return Err(e),
                    };
                    rows += save(w, co, kept_as, &got).await?;
                    if let Some(l) = got.last()
                        && let (Some(t), Some(i)) = (moment(&l["SystemModstamp"]), text(&l["Id"]))
                    {
                        at.insert(object.into(), json!({ "when": t, "id": i }));
                    }
                    if got.len() < PAGE {
                        break;
                    }
                }
            }
            if rows > 0 {
                link_deals(w, co, SOURCE, "r.data->>'AccountId'").await?;
            }
            c.insert("at".into(), Value::Object(at));
            if !more {
                c.insert("whole".into(), json!(true));
            }
            c.insert("currencies".into(), json!(currencies));
            Ok(RunResult {
                rows,
                cursor: Value::Object(c),
                more,
            })
        })
    }
}
/// "2026-12-01T10:00:00.000+0000", as Salesforce writes it, the way its queries take it. Anything else is left out: it
/// goes back into a query.
fn moment(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    chrono::DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%z")
        .ok()
        .map(|t| {
            t.to_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        })
}
