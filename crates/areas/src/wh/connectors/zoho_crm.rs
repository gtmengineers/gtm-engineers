//! Zoho CRM → warehouse (Node `connectors/zoho-crm.ts`), read through the company's Composio connection (Node read it
//! through Nango; Nango is gone). Paths are relative so Composio sends them to the account's own Zoho region. Zoho API
//! v8: at most 200 records a page, `fields` required, past 2,000 records only with page_token. Daily API credits are
//! shared with everything else the customer runs on Zoho: when fewer than KEEP_CREDITS are left (the
//! X-API-CREDITS-REMAINING header) the sync stops until tomorrow. First load: Accounts → Deals → Contacts → Leads, 10
//! pages a run. Then hourly: what changed (If-Modified-Since; 304 = nothing).

use super::super::store::put_raw;
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh};
use super::domain_of;
use super::hubspot::{account_of, link_deals, retry_after_ms, save_company, save_deal};
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use futures::future::BoxFuture;
use gtm_connections::proxy::{self, Req};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const PAGES_PER_RUN: usize = 10;
pub const KEEP_CREDITS: f64 = 2_000.;
pub const TOOL: &str = "zoho-crm";
const MODULES: [&str; 4] = ["Deals", "Accounts", "Contacts", "Leads"];
fn fields(m: &str) -> &'static [&'static str] {
    match m {
        "Accounts" => &[
            "Account_Name",
            "Website",
            "Industry",
            "Employees",
            "Annual_Revenue",
            "Billing_Country",
            "Account_Type",
            "Created_Time",
            "Modified_Time",
        ],
        "Deals" => &[
            "Deal_Name",
            "Stage",
            "Amount",
            "Currency",
            "Closing_Date",
            "Account_Name",
            "Lead_Source",
            "Probability",
            "Created_Time",
            "Modified_Time",
        ],
        "Contacts" => &[
            "First_Name",
            "Last_Name",
            "Email",
            "Title",
            "Account_Name",
            "Lead_Source",
            "Created_Time",
            "Modified_Time",
        ],
        _ => &[
            "First_Name",
            "Last_Name",
            "Email",
            "Company",
            "Website",
            "Lead_Source",
            "Lead_Status",
            "Created_Time",
            "Modified_Time",
        ],
    }
}

pub struct ZohoCrm;

/// Why a call stopped (credits running low is its own case: wait until tomorrow, never "failing").
enum Stop {
    Sync(SyncError),
    OutOfCredits,
}
impl From<SyncError> for Stop {
    fn from(e: SyncError) -> Self {
        Stop::Sync(e)
    }
}
impl From<sqlx::Error> for Stop {
    fn from(e: sqlx::Error) -> Self {
        Stop::Sync(e.into())
    }
}

static CREDITS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)LIMIT_REACHED|limit exceeded|credits").expect("re"));

async fn call(
    w: &Wh,
    company: &str,
    path: &str,
    headers: Vec<(String, String)>,
) -> Result<Value, Stop> {
    let r = Req {
        endpoint: path.into(),
        method: Some("GET".into()),
        headers,
        ..Default::default()
    };
    let got = proxy::proxy_raw(&w.db, &w.composio_base, company, TOOL, &r)
        .await
        .map_err(|e| {
            if e.status == 404 {
                Stop::Sync(SyncError::NotConnected)
            } else {
                Stop::Sync(SyncError::Failed(e.to_string()))
            }
        })?;
    if got.status == 429 {
        let ms = retry_after_ms(
            got.header("retry-after"),
            Utc::now().timestamp_millis() as f64,
        );
        return Err(Stop::Sync(SyncError::RateLimited(if ms > 0 {
            ms
        } else {
            60_000
        })));
    }
    if got.status >= 400 {
        let m = got.message();
        if CREDITS.is_match(&m) {
            return Err(Stop::OutOfCredits);
        }
        return Err(Stop::Sync(SyncError::Failed(format!(
            "{}: {m}",
            got.status
        ))));
    }
    if let Some(left) = got
        .header("x-api-credits-remaining")
        .and_then(|h| h.trim().parse::<f64>().ok())
        && left < KEEP_CREDITS
    {
        return Err(Stop::OutOfCredits);
    }
    Ok(if got.status == 304 {
        Value::Null
    } else {
        got.data
    })
}

/// Credits reset over 24 h: tomorrow 00:30 UTC.
fn until_tomorrow(now: DateTime<Utc>) -> i64 {
    let t = (now.date_naive() + chrono::Duration::days(1))
        .and_hms_opt(0, 30, 0)
        .map(|d| d.and_utc())
        .unwrap_or(now);
    (t - now).num_milliseconds()
}

static HEARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)hear about|heard about|how did you (find|hear)").expect("re")
});
async fn find_heard(w: &Wh, company: &str) -> Option<String> {
    let j = call(w, company, "/crm/v8/settings/fields?module=Deals", vec![])
        .await
        .ok()?;
    j["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|f| HEARD.is_match(&js::tpl(&f["field_label"])))
        .map(|f| js::tpl(&f["api_name"]))
}

static WON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)closed.?won|\bwon\b").expect("re"));
static CLOSED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)closed").expect("re"));
static LOST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)closed.?lost|\blost\b").expect("re"));
/// Won / lost from the stage (and probability); None while open.
pub fn stage_won(stage: &Value, prob: &Value) -> Option<bool> {
    let s = match stage {
        Value::Null => String::new(),
        v => js::string(v),
    };
    if WON.is_match(&s) || (js::to_number(prob) == 100. && !prob.is_null() && CLOSED.is_match(&s)) {
        return Some(true);
    }
    if LOST.is_match(&s) {
        return Some(false);
    }
    None
}

fn opt_text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        x => Some(js::string(x)),
    }
}

async fn save(w: &Wh, company: &str, m: &str, items: &[Value], heard: Option<&str>) -> SR<i64> {
    let object = m.to_lowercase();
    let object = object.strip_suffix('s').unwrap_or(&object);
    let raw: Vec<(String, Value)> = items
        .iter()
        .map(|r| (js::tpl(&r["id"]), r.clone()))
        .collect();
    let n = put_raw(&w.db, company, "zoho_crm", object, &raw).await?;
    if m == "Accounts" {
        for a in items {
            let d = domain_of(&a["Website"]);
            if d.is_empty() {
                continue;
            }
            save_company(
                w,
                company,
                "zoho_crm",
                &format!("account:{}", js::tpl(&a["id"])),
                &d,
                &a["Account_Name"],
            )
            .await?;
        }
    }
    if m == "Deals" {
        for d in items {
            let acc = match &d["Account_Name"]["id"] {
                Value::Null => None,
                v => {
                    account_of(
                        w,
                        company,
                        "zoho_crm",
                        &format!("account:{}", js::string(v)),
                    )
                    .await?
                }
            };
            let won = stage_won(&d["Stage"], &d["Probability"]);
            let heard_v = heard
                .and_then(|h| opt_text(&d[h]))
                .or_else(|| opt_text(&d["Lead_Source"]));
            let truthy_text = |v: &Value| opt_text(v).filter(|s| !s.is_empty() && js::truthy(v));
            save_deal(
                w,
                company,
                "zoho_crm",
                &js::tpl(&d["id"]),
                acc,
                opt_text(&d["Deal_Name"]),
                opt_text(&d["Stage"]),
                (!d["Amount"].is_null()).then(|| js::to_number(&d["Amount"])),
                opt_text(&d["Currency"]),
                truthy_text(&d["Created_Time"]),
                if won.is_none() {
                    None
                } else {
                    truthy_text(&d["Closing_Date"])
                },
                won,
                heard_v,
            )
            .await?;
        }
    }
    Ok(n)
}

fn list_path(m: &str, heard: Option<&str>, token: Option<&str>) -> String {
    let mut f: Vec<&str> = fields(m).to_vec();
    if m == "Deals"
        && let Some(h) = heard
    {
        f.push(h);
    }
    let tail = token
        .map(|t| {
            format!(
                "&page_token={}",
                crate::abm_linkedin::util::encode_uri_component(t)
            )
        })
        .unwrap_or_default();
    format!(
        "/crm/v8/{m}?fields={}&per_page=200&sort_by=Modified_Time&sort_order=asc{tail}",
        f.join(",")
    )
}
fn next_token(j: &Value) -> Option<String> {
    if js::truthy(&j["info"]["more_records"]) {
        j["info"]["next_page_token"].as_str().map(str::to_owned)
    } else {
        None
    }
}

/// The account a deal names, in the deal as kept.
const ACCOUNT: &str = "r.data->'Account_Name'->>'id'";

/// What changed in these modules since each was last read.
async fn changes(
    w: &Wh,
    co: &str,
    heard: Option<&str>,
    since: &mut Map<String, Value>,
    modules: &[&str],
) -> Result<(i64, bool), Stop> {
    let mut rows = 0;
    let mut more = false;
    for m in modules.iter().copied() {
        let (mut token, mut pages): (Option<String>, usize) = (None, 0);
        let mut last = since.get(m).and_then(opt_text);
        let since_m = since
            .get(m)
            .map(js::tpl)
            .unwrap_or_else(|| "undefined".into());
        loop {
            let j = call(
                w,
                co,
                &list_path(m, heard, token.as_deref()),
                vec![("If-Modified-Since".into(), since_m.clone())],
            )
            .await?;
            let data = j["data"].as_array().cloned().unwrap_or_default();
            rows += save(w, co, m, &data, heard).await?;
            for r in &data {
                if !js::truthy(&r["Modified_Time"]) {
                    continue;
                }
                let t = js::parse_date(&js::tpl(&r["Modified_Time"]));
                let l = last.as_deref().and_then(js::parse_date);
                if let (Some(t), Some(l)) = (t, l)
                    && t > l
                {
                    last = js::iso(t);
                }
            }
            token = next_token(&j);
            pages += 1;
            if token.is_none() || pages >= PAGES_PER_RUN {
                break;
            }
        }
        if token.is_some() {
            more = true;
        }
        if let Some(l) = last.filter(|l| !l.is_empty()) {
            since.insert(m.into(), json!(l));
        }
    }
    Ok((rows, more))
}

async fn run_inner(w: &Wh, ctx: &RunCtx) -> Result<RunResult, Stop> {
    let co = &ctx.company;
    let mut c: Map<String, Value> = ctx.cursor.clone();
    let mut rows = 0;
    if !c.contains_key("heard") {
        c.insert(
            "heard".into(),
            find_heard(w, co).await.map_or(Value::Null, Value::String),
        );
    }
    let heard = c["heard"].as_str().map(str::to_owned);
    if c.get("stage").and_then(Value::as_str) != Some("changes") {
        let m = c
            .get("stage")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("Deals")
            .to_owned();
        if !c.get("started").is_some_and(js::truthy) {
            c.insert("started".into(), json!(super::now_iso(ctx.now)));
        }
        // Half of the month's free calls are used by a first load this large: it goes on next month.
        if !ctx.room {
            c.insert("paused".into(), json!(true));
            // What is in already (the deals first of all) is still kept up to date.
            let done = MODULES.iter().position(|x| *x == m).unwrap_or(0);
            let started = js::parse_date(&js::tpl(&c["started"])).unwrap_or(f64::NAN);
            let first = js::iso(started - 60_000.).map_or(Value::Null, Value::String);
            let mut since = c
                .get("since")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            for x in &MODULES[..done] {
                since.entry(*x).or_insert_with(|| first.clone());
            }
            let (rows, _) = changes(w, co, heard.as_deref(), &mut since, &MODULES[..done]).await?;
            c.insert("since".into(), Value::Object(since));
            return Ok(RunResult {
                rows,
                cursor: Value::Object(c),
                more: false,
            });
        }
        let mut token = c.get("token").and_then(Value::as_str).map(str::to_owned);
        // A page token lasts a day and 100,000 records: before either ends, the list goes on from the last change seen.
        let mut read = c.get("read").and_then(Value::as_i64).unwrap_or(0);
        let begun = c.get("token_at").and_then(Value::as_i64).unwrap_or(0);
        if token.is_none() {
            c.insert("token_at".into(), json!(ctx.now.timestamp_millis()));
        } else if (read >= 90_000 || ctx.now.timestamp_millis() - begun > 20 * 3_600_000)
            && let Some(seen) = c.get("seen").filter(|s| Some(*s) != c.get("from")).cloned()
        {
            c.insert("from".into(), seen);
            c.insert("token_at".into(), json!(ctx.now.timestamp_millis()));
            (token, read) = (None, 0);
        }
        let from: Vec<(String, String)> = c
            .get("from")
            .and_then(Value::as_str)
            .map(|f| ("If-Modified-Since".to_owned(), f.to_owned()))
            .into_iter()
            .collect();
        for _ in 0..PAGES_PER_RUN {
            let j = call(
                w,
                co,
                &list_path(&m, heard.as_deref(), token.as_deref()),
                from.clone(),
            )
            .await?;
            let data = j["data"].as_array().cloned().unwrap_or_default();
            read += data.len() as i64;
            if let Some(t) = data
                .iter()
                .rev()
                .find_map(|r| js::parse_date(&js::tpl(&r["Modified_Time"])))
                && let Some(t) = js::iso(t)
            {
                c.insert("seen".into(), json!(t));
            }
            rows += save(w, co, &m, &data, heard.as_deref()).await?;
            token = next_token(&j);
            if token.is_none() {
                break;
            }
        }
        c.insert("read".into(), json!(read));
        if m == "Accounts" {
            link_deals(w, co, "zoho_crm", ACCOUNT).await?;
        }
        if let Some(t) = token {
            c.insert("stage".into(), json!(m));
            c.insert("token".into(), json!(t));
            return Ok(RunResult {
                rows,
                cursor: Value::Object(c),
                more: true,
            });
        }
        let i = MODULES.iter().position(|x| *x == m).map_or(0, |i| i + 1);
        let Some(next) = MODULES.get(i) else {
            let started = js::parse_date(&js::tpl(&c["started"])).unwrap_or(f64::NAN);
            let since = js::iso(started - 60_000.).map_or(Value::Null, Value::String);
            let had = c
                .get("since")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let since: Map<String, Value> = MODULES
                .iter()
                .map(|x| {
                    (
                        (*x).to_owned(),
                        had.get(*x).cloned().unwrap_or(since.clone()),
                    )
                })
                .collect();
            return Ok(RunResult {
                rows,
                cursor: json!({ "heard": heard, "stage": "changes", "since": since }),
                more: false,
            });
        };
        c.insert("stage".into(), json!(next));
        for k in ["token", "token_at", "read", "seen", "from"] {
            c.remove(k);
        }
        return Ok(RunResult {
            rows,
            cursor: Value::Object(c),
            more: true,
        });
    }
    let mut since = c
        .get("since")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let (n, more) = changes(w, co, heard.as_deref(), &mut since, &MODULES).await?;
    rows += n;
    link_deals(w, co, "zoho_crm", ACCOUNT).await?;
    Ok(RunResult {
        rows,
        cursor: json!({ "heard": heard, "stage": "changes", "since": since }),
        more,
    })
}

impl Connector for ZohoCrm {
    fn meta(&self) -> Meta {
        super::meta("zoho_crm")
    }
    fn run<'a>(&'a self, w: &'a Wh, ctx: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            if ctx.connection.is_none() {
                return Err(SyncError::NotConnected);
            }
            match run_inner(w, &ctx).await {
                Ok(r) => Ok(r),
                // Out of the day's credits: keep what we have, carry on tomorrow (shown as waiting, not failing).
                Err(Stop::OutOfCredits) => Err(SyncError::RateLimited(until_tomorrow(Utc::now()))),
                Err(Stop::Sync(e)) => Err(e),
            }
        })
    }
}
