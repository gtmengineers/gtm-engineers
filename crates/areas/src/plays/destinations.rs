//! Where play results go (Node `engine/destinations.ts` postSlack / addToCrm / callWebhook), on the one connections
//! doorway. Demo mode (PROVIDER_MODE=mock) says what it would do for tools ticked as connected in Outbound setup.

use super::engine::{BoxFut, Destinations};
use gtm_connections::actions::Conn;
use serde_json::{Value, json};
use sqlx::PgPool;

pub struct Live {
    pub db: PgPool,
    /// Composio's address.
    pub base: String,
    pub mock: bool,
}

impl Live {
    pub fn from_env(db: PgPool) -> Self {
        Live {
            db,
            base: gtm_connections::composio::Client::base_from_env(),
            mock: std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
                && !gtm_providers::app_live(),
        }
    }

    /// Connected: an active connection (demo: ticked in Outbound setup).
    async fn connected(&self, ws: &str, app: &str) -> bool {
        let sql = if self.mock {
            "select coalesce((connections->>$2)::boolean, false) from outbound_settings where workspace_id::text = $1"
        } else {
            "select status = 'active' and account_id is not null from connections where company_id::text = $1 and tool_key = $2"
        };
        sqlx::query_scalar::<_, bool>(sql)
            .bind(ws)
            .bind(app)
            .fetch_optional(&self.db)
            .await
            .ok()
            .flatten()
            .unwrap_or(false)
    }

    fn conn<'a>(&'a self, ws: &'a str, tool: &'a str) -> Conn<'a> {
        Conn {
            db: &self.db,
            base: &self.base,
            company: ws,
            tool,
        }
    }
}

fn split(n: &Value) -> (String, String) {
    let s = n.as_str().unwrap_or("").trim().to_owned();
    let mut parts = s.split_whitespace();
    let first = parts.next().unwrap_or("").to_owned();
    (first, parts.collect::<Vec<_>>().join(" "))
}

impl Destinations for Live {
    fn slack<'a>(
        &'a self,
        ws: &'a str,
        channel: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            if !self.connected(ws, "slack").await {
                return Err("Slack isn't connected".into());
            }
            if !self.mock {
                self.conn(ws, "slack")
                    .run(
                        "SLACK_SEND_MESSAGE",
                        &json!({ "channel": channel, "markdown_text": text }),
                    )
                    .await?;
            }
            Ok(format!("Posted to {channel}"))
        })
    }

    /// Plays add people in "update" mode: HubSpot upserts by email; Salesforce adds Leads, leaving ones already there.
    fn crm<'a>(
        &'a self,
        ws: &'a str,
        app: &'a str,
        people: Vec<Value>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let name = if app == "salesforce" {
                "Salesforce"
            } else {
                "HubSpot"
            };
            if !self.connected(ws, app).await {
                return Err(format!("{name} isn't connected"));
            }
            if self.mock {
                return Ok(format!(
                    "Saved {} in {}",
                    people.len(),
                    if app == "hubspot" {
                        "HubSpot"
                    } else {
                        "Salesforce"
                    }
                ));
            }
            let with_email: Vec<&Value> = people
                .iter()
                .filter(|p| p["email"].as_str().is_some_and(|e| e.contains('@')))
                .collect();
            let c = self.conn(ws, app);
            match app {
                "hubspot" => {
                    for batch in with_email.chunks(100) {
                        let inputs: Vec<Value> = batch
                            .iter()
                            .map(|p| {
                                let (first, last) = split(&p["full_name"]);
                                let mut props = json!({ "email": p["email"], "firstname": first, "lastname": last });
                                if p["company"].as_str().is_some_and(|x| !x.is_empty()) {
                                    props["company"] = p["company"].clone();
                                }
                                if p["title"].as_str().is_some_and(|x| !x.is_empty()) {
                                    props["jobtitle"] = p["title"].clone();
                                }
                                json!({ "idProperty": "email", "id": p["email"], "properties": props })
                            })
                            .collect();
                        c.run("HUBSPOT_UPSERT_CONTACTS", &json!({ "inputs": inputs }))
                            .await?;
                    }
                    Ok(format!("Saved {} in HubSpot", with_email.len()))
                }
                "salesforce" => {
                    let (mut added, mut kept) = (0, 0);
                    for p in with_email {
                        let email = p["email"]
                            .as_str()
                            .unwrap_or("")
                            .replace('\\', "\\\\")
                            .replace('\'', "\\'");
                        let found = c.run("SALESFORCE_EXECUTE_SOQL_QUERY", &json!({ "soql_query": format!("SELECT Id FROM Lead WHERE Email = '{email}' LIMIT 1") })).await?;
                        let recs = if found["records"].is_array() {
                            &found["records"]
                        } else {
                            &found["response_data"]["records"]
                        };
                        // No clear answer is not "nobody there": adding then would make a second lead.
                        let Some(recs) = recs.as_array() else {
                            return Err(
                                "Salesforce didn't say if this lead is there: nobody was added"
                                    .into(),
                            );
                        };
                        if !recs.is_empty() {
                            kept += 1;
                            continue;
                        }
                        let (first, last) = split(&p["full_name"]);
                        let last = if !last.is_empty() {
                            last
                        } else if !first.is_empty() {
                            first.clone()
                        } else {
                            "-".into()
                        };
                        let mut lead = json!({ "Email": p["email"], "FirstName": first, "LastName": last, "Company": p["company"].as_str().filter(|x| !x.is_empty()).or_else(|| p["domain"].as_str()).unwrap_or("Unknown") });
                        if p["title"].as_str().is_some_and(|x| !x.is_empty()) {
                            lead["Title"] = p["title"].clone();
                        }
                        c.run("SALESFORCE_CREATE_LEAD", &lead).await?;
                        added += 1;
                    }
                    let parts: Vec<String> = [
                        (added > 0).then(|| format!("Added {added}")),
                        (kept > 0).then(|| format!("{kept} already there")),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    let mut s = parts.join(", ");
                    if let Some(f) = s.get(..1) {
                        s = f.to_uppercase() + &s[1..];
                    }
                    Ok(format!("{s} in Salesforce"))
                }
                _ => Err("Pick HubSpot or Salesforce".into()),
            }
        })
    }

    fn webhook<'a>(&'a self, url: &'a str, payload: Value) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            if self.mock {
                let host = reqwest_host(url).ok_or("That isn't a link")?;
                return Ok(format!("Sent to {host}"));
            }
            gtm_engine::api_step::post_json(url, &payload).await
        })
    }
}

fn reqwest_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    Some(rest.split(['/', '?', '#']).next()?.to_owned()).filter(|h| !h.is_empty())
}

// ---- Sequencers (Node `engine/destinations.ts` listDestinations / listCampaigns / pushLeads, for Outbound Review) ----
// The customer's own Smartlead or Instantly. Demo mode: the ones ticked in Outbound setup, with made-up campaigns
// (Instantly as Node's mock sender: two campaigns, each email added once per workspace). Live Smartlead runs on the
// customer's key (`SMARTLEAD_API_KEY` in client_secrets); Instantly through its full adapter (`outbound/sender`).

/// The name a customer sees.
pub fn app_name(app: &str) -> &'static str {
    if app == "instantly" {
        "Instantly"
    } else {
        "Smartlead"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequencer {
    pub app: String,
    pub workspace: String,
    /// Instantly's full adapter (Node `native`).
    pub native: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PushOut {
    pub added: usize,
    /// blocklist, already, invalid, duplicate
    pub skipped: Option<[usize; 4]>,
    /// email → the tool's lead id
    pub ids: Option<std::collections::HashMap<String, String>>,
}

/// Mock mode for one workspace (a test's own world, else the environment).
fn mock_for(ws: &str) -> bool {
    crate::outbound::sender::Out::for_ws(ws).mock
}

async fn secret(db: &PgPool, ws: &str, name: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(db, ws, name)
        .await
        .ok()
        .flatten()
}

/// The sequencers the customer connected.
pub async fn list_destinations(db: &PgPool, ws: &str) -> Vec<Sequencer> {
    let mut out = vec![];
    if mock_for(ws) {
        let c: Option<Value> = sqlx::query_scalar(
            "select connections from outbound_settings where workspace_id::text = $1",
        )
        .bind(ws)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        let c = c.unwrap_or_default();
        for app in ["smartlead", "instantly"] {
            if crate::toolkit::js::truthy(&c[app]) {
                out.push(Sequencer {
                    app: app.into(),
                    workspace: ws.into(),
                    native: app == "instantly",
                });
            }
        }
        return out;
    }
    if secret(db, ws, "INSTANTLY_API_KEY").await.is_some() {
        out.push(Sequencer {
            app: "instantly".into(),
            workspace: ws.into(),
            native: true,
        });
    }
    if secret(db, ws, "SMARTLEAD_API_KEY").await.is_some() {
        out.push(Sequencer {
            app: "smartlead".into(),
            workspace: ws.into(),
            native: false,
        });
    }
    out
}

fn smartlead_base() -> String {
    std::env::var("SMARTLEAD_BASE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "https://server.smartlead.ai/api/v1".into())
        .trim_end_matches('/')
        .to_owned()
}

async fn smartlead(
    db: &PgPool,
    d: &Sequencer,
    method: reqwest::Method,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, String> {
    let key = secret(db, &d.workspace, "SMARTLEAD_API_KEY")
        .await
        .ok_or("Smartlead isn't connected")?;
    let sep = if path.contains('?') { '&' } else { '?' };
    let url = format!(
        "{}{path}{sep}api_key={}",
        smartlead_base(),
        url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>()
    );
    use crate::outbound::goes::no_answer;
    let reads = method == reqwest::Method::GET;
    let mut rq = gtm_providers::http()
        .request(method, url)
        .timeout(std::time::Duration::from_secs(60));
    if let Some(b) = body {
        rq = rq.json(b);
    }
    // The key is in the address: never in the words.
    let r = rq.send().await.map_err(|e| {
        if reads || e.is_connect() {
            "Couldn't reach Smartlead".to_owned()
        } else {
            no_answer("Smartlead", "")
        }
    })?;
    let status = r.status();
    let j: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = if j["message"].is_null() {
            &j["error"]
        } else {
            &j["message"]
        };
        let msg = if msg.is_null() {
            String::new()
        } else {
            crate::toolkit::js::string(msg)
        };
        if !reads && (status.is_server_error() || status.as_u16() == 408) {
            return Err(no_answer(
                "Smartlead",
                &format!(
                    "{} {}",
                    status.as_u16(),
                    crate::toolkit::js::slice(&msg, 200)
                ),
            ));
        }
        return Err(format!(
            "Smartlead refused: {} {}",
            status.as_u16(),
            crate::toolkit::js::slice(&msg, 200)
        ));
    }
    Ok(j)
}

static MOCK_SEEN: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, std::collections::HashSet<String>>>,
> = std::sync::LazyLock::new(Default::default);

/// The mock Instantly's emails already in a campaign, per workspace (Node `skip_if_in_workspace`).
pub(crate) fn mock_seen(ws: &str, f: impl FnOnce(&mut std::collections::HashSet<String>)) {
    let mut seen = MOCK_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    f(seen.entry(ws.to_owned()).or_default());
}

/// The campaigns in the tool: `{id, name, status?, active?}`.
pub async fn list_campaigns(db: &PgPool, d: &Sequencer) -> Result<Vec<Value>, String> {
    if d.native && d.app == "instantly" {
        // Instantly's full adapter on the customer's key (or the made-up one in mock mode).
        return match crate::outbound::sender::sender_for(db, &d.workspace, "instantly").await {
            Ok(Some(s)) => s.campaigns().await.map_err(|e| e.to_string()),
            Ok(None) => Err("Connect Instantly with your API key".into()),
            Err(e) => Err(e.to_string()),
        };
    }
    if mock_for(&d.workspace) {
        return Ok(if d.app == "smartlead" {
            vec![
                json!({ "id": "101", "name": "Q4 outbound" }),
                json!({ "id": "102", "name": "Founders, cold" }),
            ]
        } else {
            vec![
                json!({ "id": "c1a7e2d0-0000-4000-8000-000000000001", "name": "Q4 outbound" }),
                json!({ "id": "c1a7e2d0-0000-4000-8000-000000000002", "name": "Hiring signals" }),
            ]
        });
    }
    if d.app != "smartlead" {
        return Err("Connect Instantly with your API key".into());
    }
    let data = smartlead(db, d, reqwest::Method::GET, "/campaigns", None).await?;
    let list = if data.is_array() {
        data
    } else {
        ["items", "campaigns", "data"]
            .iter()
            .map(|k| data[*k].clone())
            .find(|v| !v.is_null())
            .unwrap_or(json!([]))
    };
    Ok(list
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let id = crate::toolkit::js::string(&c["id"]);
            let name = if c["name"].is_null() {
                id.clone()
            } else {
                crate::toolkit::js::string(&c["name"])
            };
            json!({ "id": id, "name": name })
        })
        .collect())
}

/// One lead for the tool: email, first/last name, company, website, title, first line, custom fields.
pub type Lead = Value;

/// Adds leads to a campaign. The tool starts sending to them straight away if the campaign is active.
pub async fn push_leads(
    db: &PgPool,
    d: &Sequencer,
    campaign: &str,
    leads: &[Lead],
) -> Result<PushOut, String> {
    if d.native && d.app == "instantly" {
        let s = match crate::outbound::sender::sender_for(db, &d.workspace, "instantly").await {
            Ok(Some(s)) => s,
            Ok(None) => return Err("Connect Instantly with your API key".into()),
            Err(e) => return Err(e.to_string()),
        };
        let st = |v: &Value| (crate::toolkit::js::truthy(v)).then(|| crate::toolkit::js::string(v));
        let sl: Vec<crate::outbound::sender::SenderLead> = leads
            .iter()
            .map(|l| {
                let mut custom: Vec<(String, String)> = vec![];
                if let Some(f) = st(&l["first_line"]) {
                    custom.push(("first_line".into(), f));
                }
                for (k, v) in l["custom"].as_object().into_iter().flatten() {
                    if !v.is_null() {
                        custom.retain(|(x, _)| x != k);
                        custom.push((k.clone(), crate::toolkit::js::string(v)));
                    }
                }
                crate::outbound::sender::SenderLead {
                    email: crate::toolkit::js::string(&l["email"]),
                    first_name: st(&l["first_name"]),
                    last_name: st(&l["last_name"]),
                    company_name: st(&l["company_name"]),
                    website: st(&l["website"]),
                    job_title: st(&l["job_title"]),
                    personalization: st(&l["first_line"]),
                    custom,
                }
            })
            .collect();
        let r = s
            .add_leads(campaign, &sl)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(PushOut {
            added: r.added,
            skipped: Some(r.skipped),
            ids: Some(r.ids),
        });
    }
    if mock_for(&d.workspace) {
        return Ok(PushOut {
            added: leads.len(),
            ..Default::default()
        });
    }
    if d.app != "smartlead" {
        return Err("Connect Instantly with your API key".into());
    }
    let mut added = 0;
    for batch in leads.chunks(400) {
        let list: Vec<Value> = batch
            .iter()
            .map(|l| {
                let mut o = serde_json::Map::new();
                for k in [
                    "email",
                    "first_name",
                    "last_name",
                    "company_name",
                    "website",
                ] {
                    if !l[k].is_null() {
                        o.insert(k.into(), l[k].clone());
                    }
                }
                if crate::toolkit::js::truthy(&l["first_line"]) {
                    o.insert(
                        "custom_fields".into(),
                        json!({ "first_line": l["first_line"] }),
                    );
                }
                Value::Object(o)
            })
            .collect();
        let path = format!(
            "/campaigns/{}/leads",
            url::form_urlencoded::byte_serialize(campaign.as_bytes()).collect::<String>()
        );
        smartlead(db, d, reqwest::Method::POST, &path, Some(&json!({ "lead_list": list, "settings": { "ignore_duplicate_leads_in_other_campaign": false, "ignore_global_block_list": false } })))
            .await
            .map_err(|e| {
                if added == 0 {
                    e
                } else {
                    crate::outbound::goes::no_answer("Smartlead", &format!("some people were added, then: {e}"))
                }
            })?;
        added += batch.len();
    }
    Ok(PushOut {
        added,
        ..Default::default()
    })
}
