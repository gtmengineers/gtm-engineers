//! Tools connected with the customer's own API key (Node `outbound/ownkeys.ts`): LinkedIn automation and others. The
//! key is checked with the tool's free "who am I" call, sealed, and only its last four characters show. Several
//! accounts per tool, each with a name. Also the pick-lists (campaigns, lists) and sending one row to the tool.

use super::sender::Out;
use super::{Error, Result, s, say};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

/// app → (name, what, where, key_url, docs_url, placeholder), in Node's order.
pub const OWN_APPS: [(&str, &str, &str, &str, &str, &str, &str); 6] = [
    (
        "heyreach",
        "HeyReach",
        "LinkedIn campaigns and lead lists",
        "HeyReach › Settings › Integrations › Public API",
        "https://app.heyreach.io",
        "https://help.heyreach.io",
        "Paste your HeyReach API key",
    ),
    (
        "lemlist",
        "lemlist",
        "Email and LinkedIn campaigns",
        "lemlist › Settings › Integrations › API",
        "https://app.lemlist.com/settings/integrations",
        "https://developer.lemlist.com",
        "Paste your lemlist API key",
    ),
    (
        "attio",
        "Attio",
        "Your CRM: people and companies",
        "Attio › Workspace settings › Developers › Access tokens",
        "https://app.attio.com",
        "https://docs.attio.com",
        "Paste your Attio access token",
    ),
    (
        "luma",
        "Luma",
        "Event guests, and their status",
        "Luma › Calendar › Settings › API keys (Luma Plus)",
        "https://lu.ma/home",
        "https://docs.lu.ma",
        "Paste your Luma API key",
    ),
    (
        "mixmax",
        "Mixmax",
        "Email sequences",
        "Mixmax › Settings › Integrations › API",
        "https://app.mixmax.com",
        "https://developer.mixmax.com",
        "Paste your Mixmax API token",
    ),
    (
        "apify",
        "Apify",
        "Any Apify scraper's results as rows",
        "Apify › Settings › API & Integrations",
        "https://console.apify.com/settings/integrations",
        "https://docs.apify.com/api/v2",
        "apify_api_...",
    ),
];
pub fn own_name(app: &str) -> Option<&'static str> {
    OWN_APPS.iter().find(|a| a.0 == app).map(|a| a.1)
}

fn seal_key() -> gtm_auth::sealed::Keys {
    crate::abm_linkedin::util::abm_key_from_env()
}
/// What an own account's sealed key is tied to (its row).
fn ctx(ws: &str, app: &str, name: &str) -> String {
    format!("own_accounts|{}|{app}|{name}", ws.to_ascii_lowercase())
}

fn headers(app: &str, key: &str) -> Vec<(&'static str, String)> {
    use base64::Engine;
    match app {
        "heyreach" => vec![
            ("X-API-KEY", key.into()),
            ("Content-Type", "application/json".into()),
            ("Accept", "application/json".into()),
        ],
        "lemlist" => vec![
            (
                "Authorization",
                format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(format!(":{key}"))
                ),
            ),
            ("Content-Type", "application/json".into()),
        ],
        "attio" | "apify" => vec![
            ("Authorization", format!("Bearer {key}")),
            ("Content-Type", "application/json".into()),
        ],
        "mixmax" => vec![
            ("X-API-Token", key.into()),
            ("Content-Type", "application/json".into()),
        ],
        _ => vec![
            ("x-luma-api-key", key.into()),
            ("Accept", "application/json".into()),
            ("Content-Type", "application/json".into()),
        ],
    }
}

/// One call to the tool: 401/403 → "refused the key"; other failures in its own words; 20 s timeout.
async fn call(
    method: reqwest::Method,
    url: &str,
    app: &str,
    key: &str,
    body: Option<&Value>,
) -> Result<Value> {
    use super::goes::no_answer;
    let what = own_name(app).unwrap_or(app);
    let reads = method == reqwest::Method::GET;
    let mut rq = gtm_providers::http()
        .request(method, url)
        .timeout(std::time::Duration::from_secs(20));
    for (k, v) in headers(app, key) {
        rq = rq.header(k, v);
    }
    if let Some(b) = body {
        rq = rq.body(b.to_string());
    }
    let r = match rq.send().await {
        Ok(r) => r,
        Err(e) if reads && e.is_timeout() => return say(format!("{what} didn't answer in time")),
        Err(e) if reads || e.is_connect() => return say("fetch failed"),
        Err(_) => return say(no_answer(what, "")),
    };
    let st = r.status();
    let text = r.text().await.unwrap_or_default();
    let j: Value = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    };
    if st.as_u16() == 401 || st.as_u16() == 403 {
        return say(format!(
            "{what} refused the key: check it in your {what} settings"
        ));
    }
    if !st.is_success() {
        let m = if !j["message"].is_null() {
            js::string(&j["message"])
        } else if !j["error"].is_null() {
            js::string(&j["error"])
        } else if !text.is_empty() {
            text.clone()
        } else {
            st.canonical_reason().unwrap_or("").to_owned()
        };
        let m = js::slice(&m, 160);
        if !reads && (st.is_server_error() || st.as_u16() == 408) {
            return say(no_answer(what, &m));
        }
        return say(format!(
            "{what}: {}",
            if m.is_empty() {
                st.as_u16().to_string()
            } else {
                m
            }
        ));
    }
    Ok(j)
}

fn base(o: &Out, app: &str) -> String {
    o.own.get(app).cloned().unwrap_or_default()
}

/// The tool's own "who am I" call: free, and proves the key works.
async fn check(o: &Out, app: &str, key: &str) -> Result<Option<String>> {
    let b = base(o, app);
    let get = |path: &str| {
        let url = format!("{b}{path}");
        async move { call(reqwest::Method::GET, &url, app, key, None).await }
    };
    let pick = |v: &Value| (!v.is_null()).then(|| js::string(v));
    Ok(match app {
        "heyreach" => {
            get("/auth/CheckApiKey").await?;
            None
        }
        "lemlist" => pick(&get("/team").await?["name"]),
        "attio" => pick(&get("/self").await?["workspace_name"]),
        "mixmax" => {
            let j = get("/users/me").await?;
            pick(&j["email"]).or_else(|| pick(&j["name"]))
        }
        "apify" => pick(&get("/users/me").await?["data"]["username"]),
        _ => {
            let j = get("/users/get-self").await?;
            pick(&j["user"]["name"]).or_else(|| pick(&j["name"]))
        }
    })
}

pub async fn list_own(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select id, app, name, last4, label, checked_at, status, created_by, created_at from own_accounts where workspace_id::text = $1 order by created_at) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    Ok(OWN_APPS
        .iter()
        .map(|(app, name, what, wh, key_url, docs, ph)| {
            let accts: Vec<Value> = rows.iter().filter(|r| r["app"] == *app).cloned().collect();
            json!({ "app": app, "name": name, "what": what, "where": wh, "key_url": key_url, "docs_url": docs, "placeholder": ph,
                    "accounts": accts, "connected": accts.first().cloned().unwrap_or(Value::Null) })
        })
        .collect())
}

/// Several accounts per tool: each has a name ("Main", "Agency inbox"…); saving a name that exists replaces its key.
pub async fn save_own(
    db: &PgPool,
    ws: &str,
    app: &str,
    key: &str,
    name: &str,
    who: Option<&str>,
) -> Result<Value> {
    if own_name(app).is_none() {
        return say("Pick a tool");
    }
    let k = js::trim(key).to_owned();
    if k.encode_utf16().count() < 8 {
        return say("Paste the whole key");
    }
    let nm = js::slice(js::trim(name), 40);
    let nm = if nm.is_empty() { "Main".to_owned() } else { nm };
    let label = check(&Out::for_ws(ws), app, &k).await?;
    let sealed = crate::abm_linkedin::util::seal(&seal_key(), &ctx(ws, app, &nm), &json!(k))
        .map_err(|e| Error::Say(e.to_string()))?;
    let last4: String = {
        let c: Vec<char> = k.chars().collect();
        c[c.len().saturating_sub(4)..].iter().collect()
    };
    sqlx::query(
        "insert into own_accounts (workspace_id, app, name, sealed, last4, label, checked_at, status, created_by) values ($1::uuid,$2,$3,$4,$5,$6,now(),'ok',$7)
         on conflict (workspace_id, app, name) do update set sealed = $4, last4 = $5, label = $6, checked_at = now(), status = 'ok'",
    )
    .bind(ws)
    .bind(app)
    .bind(nm)
    .bind(sealed)
    .bind(last4)
    .bind(&label)
    .bind(who)
    .execute(db)
    .await?;
    Ok(json!({ "ok": true, "label": label }))
}

pub async fn remove_own(db: &PgPool, ws: &str, app: &str, id: Option<&str>) -> Result<Value> {
    sqlx::query("delete from own_accounts where workspace_id::text = $1 and app = $2 and ($3::uuid is null or id = $3::uuid)")
        .bind(ws)
        .bind(app)
        .bind(id.filter(|x| !x.is_empty()))
        .execute(db)
        .await?;
    Ok(json!({ "ok": true }))
}

pub async fn key_for(db: &PgPool, ws: &str, app: &str, account: Option<&str>) -> Result<String> {
    let r: Option<(String, String)> = sqlx::query_as(
        "select name, sealed from own_accounts where workspace_id::text = $1 and app = $2 and ($3::uuid is null or id = $3::uuid) order by created_at limit 1",
    )
    .bind(ws)
    .bind(app)
    .bind(account.filter(|x| !x.is_empty()))
    .fetch_optional(db)
    .await?;
    match r
        .and_then(|(n, s)| {
            crate::abm_linkedin::util::unseal(&seal_key(), &ctx(ws, app, &n), Some(&s))
        })
        .and_then(|v| v.as_str().map(str::to_owned))
    {
        Some(k) => Ok(k),
        None => say(format!(
            "Connect {} first: Outbound › Settings › Connections",
            own_name(app).unwrap_or(app)
        )),
    }
}

async fn mark(db: &PgPool, ws: &str, app: &str, status: &str) {
    let _ = sqlx::query(
        "update own_accounts set status = $3 where workspace_id::text = $1 and app = $2",
    )
    .bind(ws)
    .bind(app)
    .bind(status)
    .execute(db)
    .await;
}

fn pair(id: &Value, name: String) -> Value {
    json!([js::string(id), name])
}

/// Pick-lists for the Send and Sources forms: HeyReach campaigns and lists, lemlist campaigns, and the like.
pub async fn options_for(db: &PgPool, ws: &str, what: &str) -> Result<Vec<Value>> {
    let o = Out::for_ws(ws);
    if what == "icps" {
        return Ok(super::icps::list_icps(db, ws, false)
            .await?
            .iter()
            .filter(|i| !js::truthy(&i["archived"]))
            .map(|i| pair(&i["id"], s(&i["name"])))
            .collect());
    }
    if let Some(app) = what.strip_prefix("own_accounts_") {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "select id::text, name, last4 from own_accounts where workspace_id::text = $1 and app = $2 order by created_at",
        )
        .bind(ws)
        .bind(app)
        .fetch_all(db)
        .await?;
        return Ok(rows
            .into_iter()
            .map(|(id, n, l)| json!([id, format!("{n} (…{l})")]))
            .collect());
    }
    let post_all = json!({ "offset": 0, "limit": 100 });
    match what {
        "heyreach_accounts" => {
            let key = key_for(db, ws, "heyreach", None).await?;
            let j = call(
                reqwest::Method::POST,
                &format!("{}/li_account/GetAll", base(&o, "heyreach")),
                "heyreach",
                &key,
                Some(&post_all),
            )
            .await?;
            Ok(j["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    let full: Vec<String> = [&x["firstName"], &x["lastName"]]
                        .iter()
                        .filter(|v| js::truthy(v))
                        .map(|v| js::string(v))
                        .collect();
                    let name = if !full.is_empty() {
                        full.join(" ")
                    } else if js::truthy(&x["emailAddress"]) {
                        js::string(&x["emailAddress"])
                    } else {
                        format!("Account {}", js::string(&x["id"]))
                    };
                    pair(&x["id"], name)
                })
                .collect())
        }
        "mixmax_sequences" => {
            let key = key_for(db, ws, "mixmax", None).await?;
            let j = call(
                reqwest::Method::GET,
                &format!("{}/sequences?limit=100", base(&o, "mixmax")),
                "mixmax",
                &key,
                None,
            )
            .await?;
            let list = if j["results"].is_null() {
                if j.is_array() { j.clone() } else { json!([]) }
            } else {
                j["results"].clone()
            };
            Ok(list
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    pair(
                        if x["_id"].is_null() {
                            &x["id"]
                        } else {
                            &x["_id"]
                        },
                        js::string(&x["name"]),
                    )
                })
                .collect())
        }
        "heyreach_campaigns" | "heyreach_lists" => {
            let key = key_for(db, ws, "heyreach", None).await?;
            let path = if what == "heyreach_campaigns" {
                "campaign"
            } else {
                "list"
            };
            let j = call(
                reqwest::Method::POST,
                &format!("{}/{path}/GetAll", base(&o, "heyreach")),
                "heyreach",
                &key,
                Some(&post_all),
            )
            .await?;
            Ok(j["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    let st = if js::truthy(&x["status"]) && what == "heyreach_campaigns" {
                        format!(" · {}", js::string(&x["status"]).to_lowercase())
                    } else {
                        String::new()
                    };
                    pair(&x["id"], format!("{}{st}", js::string(&x["name"])))
                })
                .collect())
        }
        "instantly_campaigns" | "smartlead_campaigns" => {
            use crate::plays::destinations as D;
            let app = if what.starts_with("instantly") {
                "instantly"
            } else {
                "smartlead"
            };
            let Some(d) = D::list_destinations(db, ws)
                .await
                .into_iter()
                .find(|x| x.app == app)
            else {
                return say(format!(
                    "Connect {} first: Outbound › Settings › Connections",
                    D::app_name(app)
                ));
            };
            Ok(D::list_campaigns(db, &d)
                .await
                .map_err(Error::Say)?
                .iter()
                .map(|c| pair(&c["id"], s(&c["name"])))
                .collect())
        }
        // Slack channels and HubSpot lists come from the connections doorway (not yet in Rust for this route).
        "slack_channels" | "hubspot_lists" => say("That list isn't available yet"),
        "lemlist_campaigns" => {
            let key = key_for(db, ws, "lemlist", None).await?;
            let j = call(
                reqwest::Method::GET,
                &format!("{}/campaigns", base(&o, "lemlist")),
                "lemlist",
                &key,
                None,
            )
            .await?;
            let list = if j.is_array() {
                j.clone()
            } else {
                j["campaigns"].clone()
            };
            Ok(list
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    pair(
                        if x["_id"].is_null() {
                            &x["id"]
                        } else {
                            &x["_id"]
                        },
                        js::string(&x["name"]),
                    )
                })
                .collect())
        }
        _ => say("Unknown list"),
    }
}

/// A row to send to the customer's own tool.
#[derive(Debug, Clone, Default)]
pub struct Lead {
    pub first_line: String,
    pub full_name: String,
    pub linkedin_url: String,
    pub email: String,
    pub company: String,
    pub title: String,
    pub domain: String,
}

fn split(l: &Lead) -> (String, String) {
    let n = js::trim(&l.full_name);
    let parts: Vec<&str> = n.split(js::is_ws).filter(|x| !x.is_empty()).collect();
    let first = parts.first().copied().unwrap_or("").to_owned();
    let last = parts.get(1..).map(|p| p.join(" ")).unwrap_or_default();
    (first, last)
}

/// Send one row to a campaign in the customer's own tool (HeyReach or lemlist), once per person and campaign (note
/// 067). Answers in a few words for the cell.
pub async fn send_to_campaign(
    db: &PgPool,
    ws: &str,
    app: &str,
    campaign: &str,
    l: &Lead,
) -> Result<String> {
    use super::goes::{LEAD, fail_of, not_out};
    use gtm_db::effects::{Key, Who, act};
    let person = if l.linkedin_url.is_empty() {
        &l.email
    } else {
        &l.linkedin_url
    };
    if person.is_empty() || (app == "heyreach" && l.linkedin_url.is_empty()) {
        // Nobody to add: the call below says why, and nothing leaves.
        return add_to_campaign(db, ws, app, campaign, l).await;
    }
    let key = Key::new(
        ws,
        LEAD,
        format!(
            "{app}:{campaign}:{}",
            person.trim_end_matches('/').to_lowercase()
        ),
        "add",
    );
    let what = format!(
        "{} to a {} campaign",
        if l.full_name.is_empty() {
            person
        } else {
            &l.full_name
        },
        own_name(app).unwrap_or(app)
    );
    let input = json!({ "campaign": campaign, "name": l.full_name, "email": l.email, "linkedin": l.linkedin_url, "first_line": l.first_line });
    let a = act(
        db,
        &key,
        &Who::approval(None, "review"),
        &what,
        &input,
        |_| async move {
            let said = add_to_campaign(db, ws, app, campaign, l)
                .await
                .map_err(|e| fail_of(&e))?;
            if said.starts_with("Skipped") {
                return Err(gtm_db::effects::Fail::Refused(said));
            }
            Ok((None, json!({ "said": said })))
        },
    )
    .await?;
    match &a {
        gtm_db::effects::Act::Refused(w) if w.starts_with("Skipped") => Ok(w.clone()),
        gtm_db::effects::Act::Already(s) if s.result["said"].is_null() => Ok(format!(
            "Added to the {} campaign",
            own_name(app).unwrap_or(app)
        )),
        _ => match a.out() {
            Some((_, v)) => Ok(v["said"].as_str().unwrap_or("").to_owned()),
            None => not_out(&a),
        },
    }
}

async fn add_to_campaign(
    db: &PgPool,
    ws: &str,
    app: &str,
    campaign: &str,
    l: &Lead,
) -> Result<String> {
    let o = Out::for_ws(ws);
    let (first, last) = split(l);
    let r = async {
        match app {
            "heyreach" => {
                if !regex::Regex::new(r"(?i)linkedin\.com/in/").expect("re").is_match(&l.linkedin_url) {
                    return Ok("Skipped: no LinkedIn link".to_owned());
                }
                let key = key_for(db, ws, "heyreach", None).await?;
                let mut lead = Map::new();
                lead.insert("firstName".into(), json!(first));
                lead.insert("lastName".into(), json!(last));
                lead.insert("profileUrl".into(), json!(l.linkedin_url));
                if !l.email.is_empty() {
                    lead.insert("emailAddress".into(), json!(l.email));
                }
                if !l.company.is_empty() {
                    lead.insert("companyName".into(), json!(l.company));
                }
                if !l.title.is_empty() {
                    lead.insert("position".into(), json!(l.title));
                }
                if !l.first_line.is_empty() {
                    lead.insert("customUserFields".into(), json!([{ "name": "first_line", "value": l.first_line }]));
                }
                let id = js::to_number(&json!(campaign));
                call(
                    reqwest::Method::POST,
                    &format!("{}/campaign/AddLeadsToCampaignV2", base(&o, "heyreach")),
                    "heyreach",
                    &key,
                    Some(&json!({ "campaignId": js::jnum(id), "accountLeadPairs": [{ "lead": lead }] })),
                )
                .await?;
                Ok("Added to the HeyReach campaign".to_owned())
            }
            "lemlist" => {
                if !l.email.contains('@') && l.linkedin_url.is_empty() {
                    return Ok("Skipped: no email or LinkedIn link".to_owned());
                }
                let key = key_for(db, ws, "lemlist", None).await?;
                let mut b = Map::new();
                if !l.email.is_empty() {
                    b.insert("email".into(), json!(l.email));
                }
                b.insert("firstName".into(), json!(first));
                b.insert("lastName".into(), json!(last));
                for (k, v) in [
                    ("companyName", &l.company),
                    ("jobTitle", &l.title),
                    ("linkedinUrl", &l.linkedin_url),
                    ("companyDomain", &l.domain),
                    ("icebreaker", &l.first_line),
                ] {
                    if !v.is_empty() {
                        b.insert(k.into(), json!(v));
                    }
                }
                call(
                    reqwest::Method::POST,
                    &format!("{}/campaigns/{}/leads/?deduplicate=true", base(&o, "lemlist"), super::sender::enc(campaign)),
                    "lemlist",
                    &key,
                    Some(&Value::Object(b)),
                )
                .await?;
                Ok("Added to the lemlist campaign".to_owned())
            }
            _ => say("That tool can't take rows"),
        }
    }
    .await;
    if let Err(e) = &r
        && e.to_string().contains("refused the key")
    {
        mark(db, ws, app, "refused").await;
    }
    r
}

/// The source form's simple `key: value` actor inputs (Node table-io runSource).
pub fn actor_input(text: &str) -> Value {
    let mut input = Map::new();
    for line in text.split('\n') {
        let Some((key, value)) = line.split_once(':').filter(|(key, _)| !key.is_empty()) else {
            continue;
        };
        let key = js::trim(key);
        let value = js::trim(value);
        let v = if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
            js::jnum(js::to_number(&json!(value)))
        } else if value == "true" {
            json!(true)
        } else if value == "false" {
            json!(false)
        } else if value.contains(',') && !value.chars().any(js::is_ws) {
            json!(value.split(',').collect::<Vec<_>>())
        } else {
            json!(value)
        };
        input.insert(key.into(), v);
    }
    Value::Object(input)
}

/// Fetch rows on the company's sealed own key; all tests use Out::fake on 127.0.0.1.
pub async fn rows_from(
    db: &PgPool,
    ws: &str,
    app: &str,
    id: &str,
    limit: usize,
    account: Option<&str>,
    input: &Value,
) -> Result<Vec<Value>> {
    let o = Out::for_ws(ws);
    let b = base(&o, app);
    match app {
        "apify" => {
            let key = key_for(db, ws, app, account).await?;
            let actor = regex::Regex::new(r"^https?://(console\.)?apify\.com/(store/)?")
                .expect("re")
                .replace(js::trim(id), "")
                .replacen('/', "~", 1);
            let url = format!(
                "{b}/acts/{}/run-sync-get-dataset-items?limit={}",
                crate::abm_linkedin::util::encode_uri_component(&actor),
                limit.min(1000)
            );
            let items = call(reqwest::Method::POST, &url, app, &key, Some(input)).await?;
            Ok(items
                .as_array()
                .into_iter()
                .flatten()
                .take(limit)
                .map(|it| {
                    let flat: Map<String, Value> = it
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter(|(_, v)| !v.is_object() && !v.is_array())
                        .take(40)
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    json!(flat)
                })
                .collect())
        }
        "heyreach" => {
            let key = key_for(db, ws, app, account).await?;
            let j = call(reqwest::Method::POST, &format!("{b}/list/GetLeadsFromList"), app, &key, Some(&json!({"listId":js::jnum(js::to_number(&json!(id))),"offset":0,"limit":limit.min(1000)}))).await?;
            Ok(j["items"].as_array().into_iter().flatten().map(|x| {
                let name = ["firstName","lastName"].iter().filter_map(|k| x.get(*k).filter(|v| js::truthy(v))).map(js::string).collect::<Vec<_>>().join(" ");
                let pick = |a: &str,b: &str| x.get(a).filter(|v| !v.is_null()).or_else(|| x.get(b).filter(|v| !v.is_null())).cloned().unwrap_or(json!(""));
                json!({"full_name":if name.is_empty() { pick("fullName","fullName") } else { json!(name) },"title":pick("position","headline"),"company":pick("companyName","companyName"),"linkedin_url":pick("profileUrl","linkedInUrl"),"email":pick("emailAddress","email"),"location":pick("location","location")})
            }).collect())
        }
        "luma" => {
            let key = key_for(db, ws, app, account).await?;
            let event = regex::Regex::new(r"^https?://(lu\.ma|luma\.com)/")
                .expect("re")
                .replace(js::trim(id), "")
                .into_owned();
            let mut out = vec![];
            let mut cursor: Option<String> = None;
            // A page with no guests, or 200 pages, ends it (never loop on a misbehaving reply).
            for _ in 0..200 {
                let before = out.len();
                let mut url = url::Url::parse(&format!("{b}/events/guests/list"))
                    .map_err(|e| Error::Say(e.to_string()))?;
                url.query_pairs_mut()
                    .append_pair("event_id", &event)
                    .append_pair("pagination_limit", "100");
                if let Some(c) = &cursor {
                    url.query_pairs_mut().append_pair("pagination_cursor", c);
                }
                let j = call(reqwest::Method::GET, url.as_str(), app, &key, None).await?;
                for e in j["entries"].as_array().into_iter().flatten() {
                    let g = e.get("guest").filter(|v| !v.is_null()).unwrap_or(e);
                    let pick = |a: &str, b: &str| {
                        g.get(a)
                            .filter(|v| !v.is_null())
                            .or_else(|| g.get(b).filter(|v| !v.is_null()))
                            .cloned()
                            .unwrap_or(json!(""))
                    };
                    let name = g
                        .get("name")
                        .filter(|v| !v.is_null())
                        .or_else(|| g.get("user_name").filter(|v| !v.is_null()))
                        .cloned()
                        .unwrap_or_else(|| {
                            json!(
                                ["user_first_name", "user_last_name"]
                                    .iter()
                                    .filter_map(|k| g.get(*k).filter(|v| js::truthy(v)))
                                    .map(js::string)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            )
                        });
                    out.push(json!({"full_name":name,"email":pick("email","user_email"),"status":pick("approval_status","approval_status"),"registered":pick("registered_at","created_at")}));
                }
                cursor = if js::truthy(&j["has_more"]) {
                    j["next_cursor"]
                        .as_str()
                        .filter(|c| !c.is_empty())
                        .map(str::to_owned)
                } else {
                    None
                };
                if cursor.is_none() || out.len() >= limit || out.len() == before {
                    break;
                }
            }
            out.truncate(limit);
            Ok(out)
        }
        _ => say("That tool has no rows to bring in"),
    }
}
