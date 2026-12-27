//! The customer's own visitor-ID product (Node `pipeline/abm/providers/`): Leadfeeder, Snitcher, RB2B and Warmly on
//! their API key, pulled on a schedule; HubSpot and any other tool push to a webhook URL with a random token (an older
//! RB2B webhook stays readable). Keys are
//! sealed (ABM's key, Node's wire format) and never sent back. Everything is company level.
use super::ctx::Ctx;
use super::{Error, Result, say, signals};
use crate::abm_linkedin::util::{seal, unseal};
use crate::toolkit::js;
use serde_json::{Map, Value, json};

/// One company a product identified: domain, name, when, the pages seen, the visitor id.
#[derive(Clone, Debug, PartialEq)]
pub struct Identified {
    pub domain: String,
    pub name: String,
    pub at: String,
    pub pages: Vec<(String, String)>,
    pub visitor: Option<String>,
}
impl Identified {
    pub fn to_json(&self) -> Value {
        json!({ "domain": self.domain, "name": self.name, "at": self.at,
            "pages": self.pages.iter().map(|(u, a)| json!({ "url": u, "at": a })).collect::<Vec<_>>(), "visitorId": self.visitor })
    }
}

/// (key, label, via, verified, fields: (key, label, secret, hint))
pub struct Product {
    pub key: &'static str,
    pub label: &'static str,
    pub via: &'static str,
    pub verified: bool,
    pub fields: &'static [(&'static str, &'static str, bool, &'static str)],
}
/// The products, in the app's order (Leadfeeder first: it's the one most customers have).
pub const PRODUCTS: [Product; 6] = [
    Product {
        key: "dealfront",
        label: "Leadfeeder",
        via: "api",
        verified: false,
        fields: &[(
            "apiKey",
            "API key",
            true,
            "Leadfeeder › Personal settings › API keys",
        )],
    },
    Product {
        key: "snitcher",
        label: "Snitcher",
        via: "api",
        verified: false,
        fields: &[(
            "apiKey",
            "API token",
            true,
            "Snitcher › Settings › Account › API",
        )],
    },
    Product {
        key: "rb2b",
        label: "RB2B",
        via: "api",
        verified: false,
        fields: &[(
            "apiKey",
            "API key",
            true,
            "RB2B › My Account › Account Settings › API Key (premium plans)",
        )],
    },
    Product {
        key: "warmly",
        label: "Warmly",
        via: "api",
        verified: false,
        fields: &[
            ("apiKey", "API key", true, "Warmly › Settings › API keys"),
            (
                "organization",
                "Organization ID",
                false,
                "Shown next to the API key in Warmly",
            ),
        ],
    },
    Product {
        key: "hubspot",
        label: "HubSpot",
        via: "webhook",
        verified: false,
        fields: &[],
    },
    Product {
        key: "generic",
        label: "Other (webhook)",
        via: "webhook",
        verified: true,
        fields: &[],
    },
];
/// The products pulled on a schedule (the app's `PULLED`).
pub fn pulled() -> Vec<&'static str> {
    PRODUCTS
        .iter()
        .filter(|p| p.via == "api")
        .map(|p| p.key)
        .collect()
}
fn product(k: &str) -> Option<&'static Product> {
    PRODUCTS.iter().find(|p| p.key == k)
}

/// A refusal from the customer's product, in words naming only that product. `status` 401 = the key.
#[derive(Debug)]
pub struct ProviderError {
    pub message: String,
    pub status: u16,
}

/// Node `iso(v, fallback)`: `new Date(String(v ?? "")).toISOString()`, else the fallback.
pub fn iso(v: &Value, fallback: &str) -> String {
    let s = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    js::parse_date(&s)
        .and_then(js::iso)
        .unwrap_or_else(|| fallback.to_owned())
}
fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn first<'a>(v: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .map(|k| &v[*k])
        .find(|x| !x.is_null())
        .unwrap_or(&Value::Null)
}
fn as_list(body: &Value) -> Vec<Value> {
    match body {
        Value::Array(a) => a.clone(),
        v => vec![v.clone()],
    }
}

/// One webhook body → identified companies (push products). `now`: the fallback time.
pub fn parse(provider: &str, body: &Value, now: &str) -> Vec<Identified> {
    let one = |domain: String, name: String, at: String, url: String, visitor: Option<String>| {
        if domain.is_empty() {
            return None;
        }
        Some(Identified {
            domain,
            name,
            pages: if url.is_empty() {
                vec![]
            } else {
                vec![(url, at.clone())]
            },
            at,
            visitor,
        })
    };
    match provider {
        "rb2b" => as_list(body)
            .iter()
            .filter_map(|b| rb2b_company(b, now))
            .collect(),
        "hubspot" => as_list(body)
            .iter()
            .filter_map(|b| {
                let p = if b["properties"].is_null() {
                    b
                } else {
                    &b["properties"]
                };
                let at_v = first(p, &["hs_analytics_last_visit_timestamp", "at"]);
                let at_v = if at_v.is_null() {
                    &b["occurredAt"]
                } else {
                    at_v
                };
                one(
                    s(first(p, &["domain", "website"])),
                    s(&p["name"]),
                    iso(at_v, now),
                    s(first(p, &["hs_analytics_last_url", "url"])),
                    None,
                )
            })
            .collect(),
        "generic" => {
            let list = match body {
                Value::Array(a) => a.clone(),
                v if v["visits"].is_array() => v["visits"].as_array().cloned().unwrap_or_default(),
                v => vec![v.clone()],
            };
            list.iter()
                .take(500)
                .filter_map(|b| {
                    let at = iso(first(b, &["at", "seen_at", "timestamp"]), now);
                    one(
                        s(first(b, &["domain", "company_domain", "website"])),
                        s(first(b, &["name", "company"])),
                        at,
                        s(first(b, &["url", "page"])),
                        js::truthy(&b["visitor"]).then(|| js::string(&b["visitor"])),
                    )
                })
                .collect()
        }
        _ => vec![],
    }
}

fn now_iso() -> String {
    js::iso(chrono::Utc::now().timestamp_millis() as f64).unwrap_or_default()
}
fn enc(s: &str) -> String {
    crate::abm_linkedin::util::encode_uri_component(s)
}
fn base(env: &str, fallback: &str) -> String {
    std::env::var(env)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}
fn pe(message: impl Into<String>, status: u16) -> ProviderError {
    ProviderError {
        message: message.into(),
        status,
    }
}
type Pr<T> = std::result::Result<T, ProviderError>;

/// The app's `sendJson`: GET, or POST with a JSON body; the product's refusals in words naming only it.
async fn send_json(
    c: &Ctx,
    url: &str,
    headers: &[(&str, String)],
    label: &str,
    body: Option<&Value>,
) -> Pr<Value> {
    let mut req = match body {
        Some(b) => c.http.post(url).json(b),
        None => c.http.get(url),
    }
    .header("accept", "application/json");
    for (k, v) in headers {
        req = req.header(*k, v);
    }
    let res = req
        .send()
        .await
        .map_err(|_| pe(format!("{label} didn't answer. Try again later."), 503))?;
    let st = res.status().as_u16();
    if st == 401 || st == 403 {
        return Err(pe(
            format!("{label} refused the key · check it and connect again"),
            401,
        ));
    }
    if st == 429 {
        return Err(pe(
            format!("{label} asked us to slow down · we'll try again at the next sync"),
            429,
        ));
    }
    if !(200..300).contains(&st) {
        return Err(pe(
            format!("{label} answered {st} · we'll try again at the next sync"),
            502,
        ));
    }
    res.json::<Value>()
        .await
        .map_err(|_| pe(format!("{label} sent something we couldn't read"), 502))
}

fn day(ms: i64) -> String {
    js::iso(ms as f64)
        .map(|x| x[..10].to_owned())
        .unwrap_or_default()
}
fn ms_of(at: &str) -> i64 {
    js::parse_date(at).unwrap_or(0.) as i64
}
fn list(j: &Value) -> Vec<Value> {
    match j {
        Value::Array(a) => a.clone(),
        v => v["data"].as_array().cloned().unwrap_or_default(),
    }
}

// ---- Leadfeeder API v1: `X-Api-Key`, the account found from the key ----------------------------------------------
async fn lf_account(c: &Ctx, cfg: &Map<String, Value>) -> Pr<String> {
    let acc = cfg.get("account").map(s).unwrap_or_default();
    if !acc.is_empty() {
        return Ok(acc);
    }
    let j = send_json(
        c,
        &format!("{}/v1/accounts", c.leadfeeder),
        &[("x-api-key", cfg.get("apiKey").map(s).unwrap_or_default())],
        "Leadfeeder",
        None,
    )
    .await?;
    let id = &j["data"][0]["id"];
    if !js::truthy(id) {
        return Err(pe("Leadfeeder has no account on this key", 400));
    }
    Ok(js::string(id))
}
async fn lf_poll(c: &Ctx, cfg: &Map<String, Value>, since_ms: i64) -> Pr<Vec<Identified>> {
    let h = [("x-api-key", cfg.get("apiKey").map(s).unwrap_or_default())];
    let acc = lf_account(c, cfg).await?;
    let now = now_iso();
    let mut by: Vec<(String, Identified)> = vec![];
    for page in 1..=20 {
        let j = send_json(
            c,
            &format!(
                "{}/v1/web-visits?account_id={}&include=company&page%5Bnum%5D={page}&page%5Bsize%5D=100",
                c.leadfeeder,
                enc(&acc)
            ),
            &h,
            "Leadfeeder",
            Some(&json!({ "start_date": day(since_ms), "end_date": day(chrono::Utc::now().timestamp_millis()) })),
        )
        .await?;
        for v in j["data"].as_array().into_iter().flatten() {
            let (a, co) = (&v["attributes"], &v["relationships"]["company"]);
            let domain = s(&co["attributes"]["url"]);
            let at = iso(&a["started_at"], &now);
            if domain.is_empty() || ms_of(&at) < since_ms {
                continue;
            }
            let key = if co["id"].is_null() {
                domain.clone()
            } else {
                js::string(&co["id"])
            };
            let i = match by.iter().position(|x| x.0 == key) {
                Some(i) => i,
                None => {
                    let vid = s(&v["id"]);
                    by.push((
                        key,
                        Identified {
                            domain,
                            name: s(&co["attributes"]["name"]),
                            at: at.clone(),
                            pages: vec![],
                            visitor: (!vid.is_empty()).then_some(vid),
                        },
                    ));
                    by.len() - 1
                }
            };
            let x = &mut by[i].1;
            if at > x.at {
                x.at = at.clone();
            }
            for e in a["engagements"].as_array().into_iter().flatten() {
                if e["event_type"] == "page-view" && js::truthy(&e["page"]["url"]) {
                    x.pages
                        .push((js::string(&e["page"]["url"]), iso(&e["time"], &at)));
                }
            }
        }
        let count = &j["meta"]["pagination"]["page_count"];
        if f64::from(page)
            >= if count.is_null() {
                1.0
            } else {
                js::to_number(count)
            }
        {
            break;
        }
    }
    Ok(by.into_iter().map(|x| x.1).collect())
}

// ---- Snitcher: Bearer token, the workspace found from the token -----------------------------------------------------
async fn sn_workspace(c: &Ctx, cfg: &Map<String, Value>) -> Pr<String> {
    let ws = cfg.get("workspace").map(s).unwrap_or_default();
    if !ws.is_empty() {
        return Ok(ws);
    }
    let j = send_json(
        c,
        &format!("{}/workspaces", c.snitcher),
        &[(
            "authorization",
            format!("Bearer {}", cfg.get("apiKey").map(s).unwrap_or_default()),
        )],
        "Snitcher",
        None,
    )
    .await?;
    let first = list(&j).into_iter().next().unwrap_or(Value::Null);
    if !js::truthy(&first["uuid"]) {
        return Err(pe("Snitcher has no workspace on this token", 400));
    }
    Ok(js::string(&first["uuid"]))
}
async fn sn_poll(c: &Ctx, cfg: &Map<String, Value>, since_ms: i64) -> Pr<Vec<Identified>> {
    let h = [(
        "authorization",
        format!("Bearer {}", cfg.get("apiKey").map(s).unwrap_or_default()),
    )];
    let ws = enc(&sn_workspace(c, cfg).await?);
    let range = format!(
        "date_from={}&date_to={}",
        day(since_ms),
        day(chrono::Utc::now().timestamp_millis())
    );
    let now = now_iso();
    let orgs = list(
        &send_json(
            c,
            &format!(
                "{}/workspaces/{ws}/organisations?{range}&size=1000",
                c.snitcher
            ),
            &h,
            "Snitcher",
            None,
        )
        .await?,
    );
    let mut out: Vec<Identified> = vec![];
    for page in 1..=5 {
        let j = send_json(
            c,
            &format!(
                "{}/workspaces/{ws}/sessions?{range}&size=1000&page={page}",
                c.snitcher
            ),
            &h,
            "Snitcher",
            None,
        )
        .await?;
        for sess in list(&j) {
            let org = orgs
                .iter()
                .rev()
                .find(|o| js::string(&o["uuid"]) == js::string(&sess["organisation_uuid"]));
            let domain = org
                .map(|o| s(first(o, &["website", "domain"])))
                .unwrap_or_default();
            if domain.is_empty() {
                continue;
            }
            let i = match out.iter().position(|x| x.domain == domain) {
                Some(i) => i,
                None => {
                    out.push(Identified {
                        domain: domain.clone(),
                        name: org.map(|o| s(&o["name"])).unwrap_or_default(),
                        at: iso(&sess["started_at"], &now),
                        pages: vec![],
                        visitor: js::truthy(&sess["visitor_uuid"])
                            .then(|| js::string(&sess["visitor_uuid"])),
                    });
                    out.len() - 1
                }
            };
            let x = &mut out[i];
            let evs = if sess["events"].is_null() {
                &sess["views"]
            } else {
                &sess["events"]
            };
            for e in evs.as_array().into_iter().flatten() {
                if js::truthy(&e["event_type"]) && e["event_type"] != "pageview" {
                    continue;
                }
                let at_v = first(e, &["triggered_at", "visited_at"]);
                let at_v = if at_v.is_null() {
                    &sess["started_at"]
                } else {
                    at_v
                };
                let at = iso(at_v, &x.at);
                if ms_of(&at) >= since_ms && js::truthy(&e["url"]) {
                    x.pages.push((js::string(&e["url"]), at.clone()));
                    if at > x.at {
                        x.at = at;
                    }
                }
            }
        }
        let last = &j["last_page"];
        if f64::from(page)
            >= if last.is_null() {
                1.0
            } else {
                js::to_number(last)
            }
        {
            break;
        }
    }
    Ok(out.into_iter().filter(|x| !x.pages.is_empty()).collect())
}

// ---- RB2B Profiles API: `Api-Key`, newest first, a cursor -----------------------------------------------------------
fn rb2b_head(key: &str) -> [(&'static str, String); 2] {
    [
        ("api-key", key.to_owned()),
        ("user-agent", "GTM-Engineers/1.0".into()),
    ]
}
fn rb2b_company(b: &Value, now: &str) -> Option<Identified> {
    let domain = s(first(b, &["Website", "website"]));
    if domain.is_empty() {
        return None;
    }
    let at = iso(first(b, &["Seen At", "seen_at"]), now);
    let url = s(first(b, &["Captured URL", "captured_url"]));
    Some(Identified {
        domain,
        name: s(first(b, &["Company Name", "company_name"])),
        pages: if url.is_empty() {
            vec![]
        } else {
            vec![(url, at.clone())]
        },
        at,
        visitor: (!b["id"].is_null()).then(|| js::string(&b["id"])),
    })
}
async fn rb2b_poll(c: &Ctx, cfg: &Map<String, Value>, since_ms: i64) -> Pr<Vec<Identified>> {
    let b = base("RB2B_BASE_URL", "https://app.rb2b.com/api/v1");
    let h = rb2b_head(&cfg.get("apiKey").map(s).unwrap_or_default());
    let since = js::iso(since_ms as f64).unwrap_or_default();
    let now = now_iso();
    let (mut out, mut cursor) = (vec![], String::new());
    for _ in 0..20 {
        let more = if cursor.is_empty() {
            String::new()
        } else {
            format!("&cursor={}", enc(&cursor))
        };
        let j = send_json(
            c,
            &format!("{b}/profiles?limit=100&since={}{more}", enc(&since)),
            &h,
            "RB2B",
            None,
        )
        .await?;
        out.extend(
            j["profiles"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| rb2b_company(p, &now)),
        );
        cursor = if js::truthy(&j["next_cursor"]) {
            js::string(&j["next_cursor"])
        } else {
            String::new()
        };
        if cursor.is_empty() {
            break;
        }
    }
    Ok(out)
}

// ---- Warmly: Bearer key, the list_warm_accounts tool ----------------------------------------------------------------
fn warmly_base() -> String {
    base("WARMLY_BASE_URL", "https://opps-api.getwarmly.com/api")
}
async fn warmly_run(c: &Ctx, b: &str, cfg: &Map<String, Value>, input: Value) -> Pr<Value> {
    let h = [(
        "authorization",
        format!("Bearer {}", cfg.get("apiKey").map(s).unwrap_or_default()),
    )];
    let body = json!({ "toolName": "list_warm_accounts", "organizationId": cfg.get("organization").cloned().unwrap_or(Value::Null), "input": input });
    let mut j = send_json(
        c,
        &format!("{b}/agent-tools/execute"),
        &h,
        "Warmly",
        Some(&body),
    )
    .await?;
    let going = |j: &Value| {
        let st = s(&j["status"]).to_lowercase();
        ["pending", "running", "queued"]
            .iter()
            .any(|x| st.contains(x))
    };
    for _ in 0..10 {
        if !(js::truthy(&j["id"]) && going(&j)) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        j = send_json(
            c,
            &format!("{b}/agent-tools/executions/{}", enc(&js::string(&j["id"]))),
            &h,
            "Warmly",
            None,
        )
        .await?;
    }
    let st = s(&j["status"]).to_lowercase();
    if st.contains("fail") || st.contains("error") || j["output"]["success"] == json!(false) {
        let why = [&j["output"]["error"], &j["error"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map_or_else(|| "the request failed".to_owned(), js::string);
        return Err(pe(format!("Warmly said: {}", js::slice(&why, 160)), 422));
    }
    Ok(if j["output"].is_null() {
        j
    } else {
        j["output"].clone()
    })
}
fn warmly_rows(o: &Value) -> Vec<Value> {
    for k in [
        "accounts",
        "companies",
        "visitors",
        "results",
        "data",
        "items",
    ] {
        if let Some(a) = o[k].as_array() {
            return a.clone();
        }
    }
    if let Some(a) = o["data"]["accounts"].as_array() {
        return a.clone();
    }
    o.as_array().cloned().unwrap_or_default()
}
/// The first of these (dotted) keys that has a value.
fn pick<'a>(o: &'a Value, keys: &[&str]) -> &'a Value {
    for k in keys {
        let v = k.split('.').fold(o, |a, p| &a[p]);
        if !v.is_null() && v != "" {
            return v;
        }
    }
    &Value::Null
}
fn warmly_company(r: &Value, since_ms: i64, now: &str) -> Option<Identified> {
    let c = [&r["company"], &r["account"]]
        .into_iter()
        .find(|v| !v.is_null())
        .unwrap_or(r);
    let domain = s(pick(c, &["domain", "website", "companyDomain"]));
    if domain.is_empty() {
        return None;
    }
    let at = iso(
        pick(
            r,
            &["lastSeen", "last_seen", "lastSeenAt", "seenAt", "Seen At"],
        ),
        now,
    );
    if ms_of(&at) < since_ms {
        return None;
    }
    let host = {
        let d = domain
            .trim_start_matches("https://")
            .trim_start_matches("http://");
        d.split('/').next().unwrap_or("").to_owned()
    };
    let pages = pick(r, &["pageVisits", "page_visits", "pages", "pagesVisited"])
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let path = if p.is_string() {
                s(p)
            } else {
                s(pick(p, &["url", "path", "page"]))
            };
            if path.is_empty() {
                return None;
            }
            let l = path.to_lowercase();
            let url = if l.starts_with("http:") || l.starts_with("https:") {
                path
            } else {
                format!(
                    "https://{host}{}{path}",
                    if path.starts_with('/') { "" } else { "/" }
                )
            };
            Some((url, at.clone()))
        })
        .collect();
    Some(Identified {
        domain,
        name: s(pick(c, &["name", "companyName"])),
        at,
        pages,
        visitor: None,
    })
}
async fn warmly_poll(
    c: &Ctx,
    b: &str,
    cfg: &Map<String, Value>,
    since_ms: i64,
) -> Pr<Vec<Identified>> {
    let window = if chrono::Utc::now().timestamp_millis() - since_ms <= 86_400_000 {
        "past_day"
    } else {
        "past_week"
    };
    let now = now_iso();
    let mut out = vec![];
    for page in 0..10 {
        let rows = warmly_rows(
            &warmly_run(
                c,
                b,
                cfg,
                json!({ "timeWindow": window, "take": 500, "offset": page * 500 }),
            )
            .await?,
        );
        out.extend(
            rows.iter()
                .filter_map(|r| warmly_company(r, since_ms, &now)),
        );
        if rows.len() < 500 {
            break;
        }
    }
    Ok(out)
}

/// Check the key works (one cheap call).
async fn check(c: &Ctx, p: &str, cfg: &Map<String, Value>) -> Pr<()> {
    let g = |k: &str| cfg.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    match p {
        "dealfront" => {
            if g("apiKey").is_empty() {
                return Err(pe("Add the API key", 400));
            }
            lf_account(c, cfg).await?;
        }
        "snitcher" => {
            if g("apiKey").is_empty() {
                return Err(pe("Add the API token", 400));
            }
            sn_workspace(c, cfg).await?;
        }
        "rb2b" => {
            if g("apiKey").is_empty() {
                return Err(pe("Add the API key", 400));
            }
            let b = base("RB2B_BASE_URL", "https://app.rb2b.com/api/v1");
            send_json(
                c,
                &format!("{b}/profiles?limit=1"),
                &rb2b_head(&g("apiKey")),
                "RB2B",
                None,
            )
            .await?;
        }
        "warmly" => {
            if g("apiKey").is_empty() || g("organization").is_empty() {
                return Err(pe("Add the API key and organization ID", 400));
            }
            warmly_run(
                c,
                &warmly_base(),
                cfg,
                json!({ "timeWindow": "past_day", "take": 1 }),
            )
            .await?;
        }
        _ => {}
    }
    Ok(())
}

/// Companies identified since `since` (API products).
async fn poll(c: &Ctx, p: &str, cfg: &Map<String, Value>, since_ms: i64) -> Pr<Vec<Identified>> {
    match p {
        "dealfront" => lf_poll(c, cfg, since_ms).await,
        "snitcher" => sn_poll(c, cfg, since_ms).await,
        "rb2b" => rb2b_poll(c, cfg, since_ms).await,
        "warmly" => warmly_poll(c, &warmly_base(), cfg, since_ms).await,
        _ => Ok(vec![]),
    }
}

/// Where a webhook product posts: the public address (PUBLIC_URL on the desktop app), else ours.
fn hook_url(c: &Ctx, token: &str) -> String {
    let origin = if crate::b::urls::public_url_set() {
        crate::b::urls::public_url()
    } else {
        c.app_url.clone()
    };
    format!("{origin}/api/abm/providers/hook/{token}")
}

/// The tiles for Settings. `staff`: owners and admins also see whether each product's API is checked.
pub async fn list_providers(c: &Ctx, company: &str, staff: bool) -> Result<Vec<Value>> {
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('provider', provider, 'sealed', sealed, 'config', config, 'status', status, 'last_sync_at', {}, 'last_error', last_error, 'synced', synced)
           from abm_providers where company_id = $1 and status <> 'off'",
        super::iso("last_sync_at")
    ))
    .bind(company)
    .fetch_all(&c.db)
    .await?;
    Ok(PRODUCTS
        .iter()
        .map(|p| {
            let r = rows.iter().find(|x| x["provider"] == p.key);
            let sec = r.and_then(|r| unseal(&c.key, &format!("abm_providers|{company}|{}", p.key), r["sealed"].as_str()));
            let config: Map<String, Value> = r
                .and_then(|r| r["config"].as_object())
                .map(|o| o.iter().map(|(k, v)| (k.clone(), json!(js::string(v)))).collect())
                .unwrap_or_default();
            let hook = sec
                .as_ref()
                .and_then(|s| s["hookToken"].as_str())
                .filter(|t| p.via == "webhook" && !t.is_empty())
                .map(|t| hook_url(c, t));
            let mut o = json!({
                "key": p.key, "label": p.label, "via": p.via,
                "fields": p.fields.iter().map(|f| json!({ "key": f.0, "label": f.1, "secret": f.2, "hint": f.3 })).collect::<Vec<_>>(),
                "connected": r.is_some(), "status": r.map_or(Value::Null, |r| r["status"].clone()),
                "lastSyncAt": r.map_or(Value::Null, |r| r["last_sync_at"].clone()), "error": r.map_or(Value::Null, |r| r["last_error"].clone()),
                "synced": r.map_or(json!(0), |r| r["synced"].clone()), "config": config, "hookUrl": hook,
            });
            if staff {
                o["verified"] = json!(p.verified);
            }
            o
        })
        .collect())
}

/// Connect (or reconnect) one product; API products are checked with one call first. One product at a time.
pub async fn connect_provider(c: &Ctx, company: &str, key: &str, input: &Value) -> Result<()> {
    let Some(p) = product(key) else {
        return say(400, "Pick a product");
    };
    let mut cfg = Map::new();
    for f in p.fields {
        let v = if input[f.0].is_null() {
            String::new()
        } else {
            js::string(&input[f.0])
        };
        cfg.insert(f.0.into(), json!(js::slice(js::trim(&v), 400)));
    }
    if p.via == "api"
        && let Err(e) = check(c, p.key, &cfg).await
    {
        return say(if e.status == 401 { 400 } else { 422 }, e.message);
    }
    let token = (p.via == "webhook").then(|| {
        let b: [u8; 24] = crate::abm_linkedin::util::rand_bytes();
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    });
    let mut secret = Map::new();
    let mut config = Map::new();
    for f in p.fields {
        let v = cfg[f.0].clone();
        if f.2 {
            secret.insert(f.0.into(), v);
        } else {
            config.insert(f.0.into(), v);
        }
    }
    if let Some(t) = &token {
        secret.insert("hookToken".into(), json!(t));
    }
    let sealed = seal(
        &c.key,
        &format!("abm_providers|{company}|{}", p.key),
        &Value::Object(secret),
    )
    .map_err(|e| Error::Other(e.message()))?;
    sqlx::query("update abm_providers set status = 'off', hook_hash = null where company_id = $1 and provider <> $2")
        .bind(company).bind(p.key).execute(&c.db).await?;
    sqlx::query("insert into abm_providers (company_id, provider, sealed, config, hook_hash, status, last_error, created_at) values ($1,$2,$3,$4,$5,'active',null,now())
        on conflict (company_id, provider) do update set sealed = excluded.sealed, config = excluded.config, hook_hash = excluded.hook_hash, status = 'active', last_error = null")
        .bind(company).bind(p.key).bind(sealed).bind(Value::Object(config)).bind(token.as_deref().map(crate::abm_linkedin::util::sha_hex))
        .execute(&c.db).await?;
    Ok(())
}

pub async fn disconnect_provider(c: &Ctx, company: &str, key: &str) -> Result<()> {
    sqlx::query("update abm_providers set status = 'off', sealed = null, hook_hash = null where company_id = $1 and provider = $2")
        .bind(company).bind(key).execute(&c.db).await?;
    Ok(())
}

/// One identified company → visits (pages become visits; without pages, one visit to the home page).
pub async fn record_identified(
    c: &Ctx,
    company: &str,
    provider: &str,
    x: &Identified,
) -> Result<(i64, i64)> {
    let d = super::norm_domain_str(&x.domain);
    if d.is_empty() {
        return Ok((0, 0));
    }
    let pages = if x.pages.is_empty() {
        vec![(format!("https://{d}/"), x.at.clone())]
    } else {
        x.pages.clone()
    };
    let (mut sg, mut un) = (0, 0);
    for (url, at) in pages.iter().take(30) {
        let path = match url::Url::parse(url) {
            Ok(u) => u.path().to_owned(),
            Err(_) => {
                if url.starts_with('/') {
                    url.clone()
                } else {
                    "/".into()
                }
            }
        };
        let at = js::parse_date(if at.is_empty() { &x.at } else { at })
            .and_then(|t| chrono::DateTime::from_timestamp_millis(t as i64));
        let r = signals::record_visit(
            &c.db,
            company,
            signals::Visit {
                domain: Some(&d),
                account: None,
                url,
                path: &path,
                at,
                source: "provider",
                session: x.visitor.as_deref(),
                name: &x.name,
                provider: Some(provider),
            },
        )
        .await?;
        match r["status"].as_str() {
            Some("signal") => sg += 1,
            Some("unmatched") => un += 1,
            _ => {}
        }
    }
    Ok((sg, un))
}

type ProviderRow = (
    String,
    Option<String>,
    Value,
    Option<chrono::DateTime<chrono::Utc>>,
);

/// One company's API product: companies identified since the last sync (first time: the last 24 hours).
pub async fn sync_provider(c: &Ctx, company: &str) -> Result<Value> {
    let r: Option<ProviderRow> = sqlx::query_as(
        "select provider, sealed, config, last_sync_at from abm_providers where company_id = $1 and status in ('active','failed') limit 1",
    )
    .bind(company)
    .fetch_optional(&c.db)
    .await?;
    let Some((key, sealed, config, last)) = r else {
        return Ok(Value::Null);
    };
    let Some(p) = product(&key).filter(|p| p.via == "api") else {
        return Ok(Value::Null);
    };
    let mut cfg: Map<String, Value> = config.as_object().cloned().unwrap_or_default();
    if let Some(Value::Object(sec)) = unseal(
        &c.key,
        &format!("abm_providers|{company}|{key}"),
        sealed.as_deref(),
    ) {
        for (k, v) in sec {
            cfg.insert(k, v);
        }
    }
    let now = chrono::Utc::now().timestamp_millis();
    let since = last.map_or(now - 86_400_000, |l| l.timestamp_millis() - 15 * 60_000);
    let run = async {
        let found = poll(c, p.key, &cfg, since).await.map_err(|e| e.message)?;
        let (mut sg, mut un) = (0, 0);
        for x in &found {
            let (a, b) = record_identified(c, company, p.key, x).await.map_err(|e| {
                eprintln!("abm provider sync {company}: {e}");
                format!(
                    "{} sync didn't work · we'll try again at the next sync",
                    p.label
                )
            })?;
            sg += a;
            un += b;
        }
        Ok::<_, String>((found.len(), sg, un))
    };
    match run.await {
        Ok((n, sg, un)) => {
            sqlx::query("update abm_providers set status = 'active', last_sync_at = now(), last_error = null, synced = synced + $3 where company_id = $1 and provider = $2")
                .bind(company).bind(p.key).bind(n as i32).execute(&c.db).await?;
            Ok(json!({ "provider": p.key, "companies": n, "signals": sg, "unmatched": un }))
        }
        Err(msg) => {
            sqlx::query("update abm_providers set status = 'failed', last_error = $3 where company_id = $1 and provider = $2")
                .bind(company).bind(p.key).bind(&msg).execute(&c.db).await?;
            Ok(json!({ "provider": p.key, "companies": 0, "signals": 0, "unmatched": 0 }))
        }
    }
}

/// The regular task: every ABM company with a pulled product connected.
pub async fn sync_all(c: &Ctx) -> Result<usize> {
    let cos = super::programs::abm_companies(&c.db).await?;
    let rows: Vec<String> = sqlx::query_scalar("select company_id from abm_providers where status in ('active','failed') and provider = any($1)")
        .bind(pulled())
        .fetch_all(&c.db).await?;
    let mut n = 0;
    for co in rows.iter().filter(|r| cos.contains(r)) {
        sync_provider(c, co).await?;
        n += 1;
    }
    Ok(n)
}

/// A push from a webhook product. Unknown token → None (the route answers 401).
pub async fn handle_hook(c: &Ctx, token: &str, body: &Value) -> Result<Option<Value>> {
    if token.encode_utf16().count() < 20 {
        return Ok(None);
    }
    let r: Option<(String, String)> = sqlx::query_as(
        "select company_id, provider from abm_providers where hook_hash = $1 and status = 'active'",
    )
    .bind(crate::abm_linkedin::util::sha_hex(token))
    .fetch_optional(&c.db)
    .await?;
    let Some((company, provider)) = r else {
        return Ok(None);
    };
    let found = parse(&provider, body, &now_iso());
    let (mut sg, mut un) = (0, 0);
    for x in found.iter().take(200) {
        let (a, b) = record_identified(c, &company, &provider, x).await?;
        sg += a;
        un += b;
    }
    sqlx::query("update abm_providers set last_sync_at = now(), synced = synced + $3 where company_id = $1 and provider = $2")
        .bind(&company).bind(&provider).bind(found.len() as i32).execute(&c.db).await?;
    if sg > 0 {
        signals::after_signals(&c.db, &company, None).await?;
    }
    Ok(Some(
        json!({ "companies": found.len(), "signals": sg, "unmatched": un }),
    ))
}

#[cfg(test)]
mod warmly_tests {
    //! Warmly on a fake Warmly, against what the app makes of the same answers (`vectors/warmly.json`, made by
    //! `vectors/gen-warmly.mts`).
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn warmly_reads_as_the_app() {
        let v: Value =
            serde_json::from_str(include_str!("../../vectors/warmly.json")).expect("vectors");
        let since = js::parse_date(v["since"].as_str().expect("since")).expect("date") as i64;
        let db = sqlx::PgPool::connect_lazy("postgres://localhost/none").expect("pool");
        let c = Ctx::from_env(db);
        let cfg: Map<String, Value> = json!({ "apiKey": "k", "organization": "o" })
            .as_object()
            .cloned()
            .expect("cfg");
        for case in v["cases"].as_array().expect("cases") {
            let server = MockServer::start().await;
            let resp = match case["http"].as_u64() {
                Some(st) => ResponseTemplate::new(st as u16).set_body_string("{}"),
                None => ResponseTemplate::new(202).set_body_json(case["answer"].clone()),
            };
            Mock::given(method("POST"))
                .and(path("/agent-tools/execute"))
                .respond_with(resp)
                .mount(&server)
                .await;
            let got = warmly_poll(&c, &server.uri(), &cfg, since).await;
            match (&case["found"], got) {
                (Value::Array(want), Ok(found)) => {
                    let found: Vec<Value> = found.iter().map(Identified::to_json).collect();
                    assert_eq!(&found, want);
                }
                (_, Err(e)) => {
                    assert_eq!(json!(e.message), case["error"]);
                    assert_eq!(json!(e.status), case["status"]);
                }
                (want, Ok(found)) => panic!("{want} but found {}", found.len()),
            }
        }
    }
}
