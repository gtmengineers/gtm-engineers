//! Named actions on a company's connected tool (Node `connections/actions.ts`): each name maps to the tool's own REST
//! call, sent through Composio's proxy as that company's connection. Replies are the tool's own
//! bodies. Errors carry the tool's status and a short reason for logs; callers turn them into the customer's words.

use crate::proxy::{self, Req};
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::Duration,
};

const GSC: &str = "https://www.googleapis.com/webmasters/v3";
const GH: &str = "https://api.github.com";
const WF: &str = "https://api.webflow.com/v2";
const SLACK: &str = "https://slack.com/api";
const HS: &str = "https://api.hubapi.com";
const IG: &str = "https://graph.instagram.com/v24.0";
const CALENDLY: &str = "https://api.calendly.com";
const CAL: &str = "https://api.cal.com/v2";
const KIT: &str = "https://api.kit.com/v4";
/// Mailchimp's documented root, for an account whose own server isn't known.
const MC: &str = "https://api.mailchimp.com/3.0";
const SF: &str = "/services/data/v60.0";

pub struct Conn<'a> {
    pub db: &'a PgPool,
    pub base: &'a str,
    pub company: &'a str,
    pub tool: &'a str,
}

fn enc(s: &Value) -> String {
    let s = s.as_str().map_or_else(
        || {
            if s.is_null() {
                "undefined".into()
            } else {
                s.to_string()
            }
        },
        str::to_owned,
    );
    crate::composio::enc(&s)
}
fn enc_path(s: &Value) -> String {
    s.as_str()
        .unwrap_or("")
        .split('/')
        .map(crate::composio::enc)
        .collect::<Vec<_>>()
        .join("/")
}
/// Present arguments only, minus `drop`.
fn props(a: &Value, drop: &[&str]) -> Value {
    Value::Object(
        a.as_object()
            .into_iter()
            .flatten()
            .filter(|(k, v)| !v.is_null() && !drop.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}
fn pick(a: &Value, keys: &[(&str, &str)]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|(to, from)| {
                a.get(*from)
                    .filter(|v| !v.is_null())
                    .map(|v| ((*to).to_owned(), v.clone()))
            })
            .collect::<Map<_, _>>(),
    )
}
fn csv(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Array(a) => Some(
            a.iter()
                .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
                .collect::<Vec<_>>()
                .join(","),
        ),
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}
fn q(pairs: &[(&str, Option<String>)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .filter_map(|(k, v)| v.clone().map(|v| ((*k).to_owned(), v)))
        .collect()
}
fn s(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}
fn slack_ok(j: Value) -> Result<Value, String> {
    if j.get("ok") == Some(&json!(false)) {
        return Err(format!(
            "refused: {}",
            j["error"].as_str().unwrap_or("slack error")
        ));
    }
    Ok(j)
}

fn gh_pull(a: &Value) -> String {
    format!(
        "{GH}/repos/{}/{}/pulls/{}",
        enc(&a["owner"]),
        enc(&a["repo"]),
        enc(&a["pull_number"])
    )
}
/// The callers' flat names (`settings__subject__line`) as Mailchimp's own campaign body.
fn mc_campaign(a: &Value) -> Value {
    let mut to = pick(a, &[("list_id", "recipients__list__id")]);
    let segment = pick(
        a,
        &[(
            "saved_segment_id",
            "recipients__segment__opts__saved__segment__id",
        )],
    );
    if segment.get("saved_segment_id").is_some() {
        to["segment_opts"] = segment;
    }
    let mut b = json!({
        "settings": pick(
            a,
            &[
                ("subject_line", "settings__subject__line"),
                ("preview_text", "settings__preview__text"),
                ("title", "settings__title"),
                ("from_name", "settings__from__name"),
                ("reply_to", "settings__reply__to"),
            ],
        ),
    });
    // An update that doesn't name who it goes to leaves that alone.
    if to.as_object().is_some_and(|m| !m.is_empty()) {
        b["recipients"] = to;
    }
    b
}
/// Kit's broadcast body. No send time is a draft, said as null; each filter names all three of Kit's groups.
fn kit_broadcast(a: &Value) -> Value {
    let mut b = props(a, &["id"]);
    b["send_at"] = a["send_at"].clone();
    for f in b["subscriber_filter"].as_array_mut().into_iter().flatten() {
        for group in ["all", "any", "none"] {
            if f.get(group).is_none() {
                f[group] = Value::Null;
            }
        }
    }
    b
}
/// The server a Mailchimp account lives on ("us21"), from Composio's record of the connection.
fn mc_server(account: &Value) -> Option<String> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z]{2,5}[0-9]{1,4}$").expect("re"));
    static HOST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^https://([a-z]{2,5}[0-9]{1,4})\.api\.mailchimp\.com(/|$)").expect("re")
    });
    let places = ["/state/val", "/data", "/params"];
    places
        .iter()
        .filter_map(|p| account.pointer(p))
        .find_map(|v| {
            ["subdomain", "dc"]
                .iter()
                .filter_map(|k| v[*k].as_str())
                .find(|x| NAME.is_match(x))
                .map(str::to_owned)
                .or_else(|| {
                    ["base_url", "api_endpoint"]
                        .iter()
                        .filter_map(|k| v[*k].as_str())
                        .find_map(|x| Some(HOST.captures(x)?[1].to_owned()))
                })
        })
}

impl Conn<'_> {
    /// One of the account's campaigns, at its own server.
    async fn mc_one(&self, a: &Value, rest: &str) -> Result<String, String> {
        Ok(format!(
            "{}/campaigns/{}{rest}",
            self.mailchimp().await?,
            enc(&a["campaign_id"])
        ))
    }
    /// The API address of this company's Mailchimp account: each account lives on one server, which Composio keeps with
    /// the connection. Read once per connection. Nothing has reached Mailchimp when this fails, so it is a sure no (424).
    async fn mailchimp(&self) -> Result<String, String> {
        static KNOWN: LazyLock<Mutex<HashMap<String, String>>> =
            LazyLock::new(|| Mutex::new(HashMap::new()));
        let no = |why: &str| format!("mailchimp refused: 424: {why}");
        let account: Option<Option<String>> = sqlx::query_scalar(
            "select account_id from connections where company_id::text = $1 and tool_key = $2 and status = 'active'",
        )
        .bind(self.company)
        .bind(self.tool)
        .fetch_optional(self.db)
        .await
        .map_err(|e| no(&e.to_string()))?;
        let Some(account) = account.flatten() else {
            return Err("mailchimp refused: 404: not connected".into());
        };
        let known = format!("{} {} {account}", self.base, self.company);
        if let Some(url) = KNOWN.lock().ok().and_then(|m| m.get(&known).cloned()) {
            return Ok(url);
        }
        let key = crate::keys::for_company(self.db, self.company)
            .await
            .map_err(|e| no(&e.to_string()))?
            .ok_or_else(|| no("Connections aren't set up yet"))?;
        let path = format!("/connected_accounts/{}", crate::composio::enc(&account));
        let (ok, status, j) = crate::composio::Client::new(self.base, &key.value)
            .request("GET", "v3", &path, None, Duration::from_secs(30))
            .await
            .map_err(|_| no("couldn't read which server the account is on"))?;
        if status >= 500 {
            return Err(no("couldn't read which server the account is on"));
        }
        let Some(server) = mc_server(&j).filter(|_| ok) else {
            return Ok(MC.into());
        };
        let url = format!("https://{server}.api.mailchimp.com/3.0");
        if let Ok(mut m) = KNOWN.lock() {
            if m.len() > 1000 {
                m.clear();
            }
            m.insert(known, url.clone());
        }
        Ok(url)
    }

    async fn call(
        &self,
        method: &str,
        endpoint: String,
        body: Option<Value>,
        query: Vec<(String, String)>,
    ) -> Result<Value, String> {
        self.call_with(method, endpoint, body, query, vec![]).await
    }
    async fn call_with(
        &self,
        method: &str,
        endpoint: String,
        body: Option<Value>,
        query: Vec<(String, String)>,
        headers: Vec<(String, String)>,
    ) -> Result<Value, String> {
        let r = Req {
            endpoint,
            method: Some(method.into()),
            body,
            query,
            headers,
        };
        proxy::proxy(self.db, self.base, self.company, self.tool, &r)
            .await
            .map_err(|e| {
                format!(
                    "{} refused: {}",
                    self.tool,
                    e.to_string().chars().take(240).collect::<String>()
                )
            })
    }
    async fn get(&self, url: String, query: Vec<(String, String)>) -> Result<Value, String> {
        self.call("GET", url, None, query).await
    }
    async fn post(&self, url: String, body: Value) -> Result<Value, String> {
        self.call("POST", url, Some(body), vec![]).await
    }

    /// Run one action by name with its arguments.
    pub async fn run(&self, slug: &str, a: &Value) -> Result<Value, String> {
        match slug {
            "GOOGLE_SEARCH_CONSOLE_LIST_SITES" => self.get(format!("{GSC}/sites"), vec![]).await,
            "GOOGLE_SEARCH_CONSOLE_SEARCH_ANALYTICS_QUERY" => {
                let body = pick(
                    a,
                    &[
                        ("startDate", "start_date"),
                        ("endDate", "end_date"),
                        ("dimensions", "dimensions"),
                        ("rowLimit", "row_limit"),
                        ("startRow", "start_row"),
                        ("type", "search_type"),
                        ("dataState", "data_state"),
                        ("aggregationType", "aggregation_type"),
                        ("dimensionFilterGroups", "dimension_filter_groups"),
                    ],
                );
                self.post(
                    format!("{GSC}/sites/{}/searchAnalytics/query", enc(&a["site_url"])),
                    body,
                )
                .await
            }
            "GOOGLE_SEARCH_CONSOLE_LIST_SITEMAPS" => {
                self.get(
                    format!("{GSC}/sites/{}/sitemaps", enc(&a["site_url"])),
                    vec![],
                )
                .await
            }
            "GOOGLE_ANALYTICS_LIST_ACCOUNT_SUMMARIES" => {
                self.get(
                    "https://analyticsadmin.googleapis.com/v1beta/accountSummaries".into(),
                    q(&[("pageSize", s(&a["pageSize"]))]),
                )
                .await
            }
            "GITHUB_GET_THE_AUTHENTICATED_USER" => self.get(format!("{GH}/user"), vec![]).await,
            "GITHUB_GET_A_REPOSITORY" => {
                self.get(
                    format!("{GH}/repos/{}/{}", enc(&a["owner"]), enc(&a["repo"])),
                    vec![],
                )
                .await
            }
            "GITHUB_LIST_REPOSITORIES_FOR_THE_AUTHENTICATED_USER" => {
                self.get(
                    format!("{GH}/user/repos"),
                    q(&[
                        ("per_page", s(&a["per_page"])),
                        ("sort", s(&a["sort"])),
                        ("page", s(&a["page"])),
                    ]),
                )
                .await
            }
            "GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER" => {
                self.get(
                    format!("{GH}/user/orgs"),
                    q(&[("per_page", s(&a["per_page"])), ("page", s(&a["page"]))]),
                )
                .await
            }
            "GITHUB_LIST_ORGANIZATION_REPOSITORIES" => {
                self.get(
                    format!("{GH}/orgs/{}/repos", enc(&a["org"])),
                    q(&[
                        ("per_page", s(&a["per_page"])),
                        ("page", s(&a["page"])),
                        ("sort", s(&a["sort"])),
                    ]),
                )
                .await
            }
            "GITHUB_LIST_BRANCHES" => {
                self.get(
                    format!(
                        "{GH}/repos/{}/{}/branches",
                        enc(&a["owner"]),
                        enc(&a["repo"])
                    ),
                    q(&[("per_page", s(&a["per_page"])), ("page", s(&a["page"]))]),
                )
                .await
            }
            "GITHUB_GET_A_TREE" => {
                let rec = crate_truthy(&a["recursive"]).then(|| "1".to_owned());
                self.get(
                    format!(
                        "{GH}/repos/{}/{}/git/trees/{}",
                        enc(&a["owner"]),
                        enc(&a["repo"]),
                        enc(&a["tree_sha"])
                    ),
                    q(&[("recursive", rec)]),
                )
                .await
            }
            "GITHUB_GET_REPOSITORY_CONTENT" => {
                self.get(
                    format!(
                        "{GH}/repos/{}/{}/contents/{}",
                        enc(&a["owner"]),
                        enc(&a["repo"]),
                        enc_path(&a["path"])
                    ),
                    q(&[("ref", s(&a["ref"]))]),
                )
                .await
            }
            "GITHUB_LIST_PULL_REQUESTS" => {
                self.get(
                    format!("{GH}/repos/{}/{}/pulls", enc(&a["owner"]), enc(&a["repo"])),
                    q(&[
                        ("head", s(&a["head"])),
                        ("state", s(&a["state"])),
                        ("per_page", s(&a["per_page"])),
                    ]),
                )
                .await
            }
            "GITHUB_CREATE_A_PULL_REQUEST" => {
                self.post(
                    format!("{GH}/repos/{}/{}/pulls", enc(&a["owner"]), enc(&a["repo"])),
                    props(
                        &pick(
                            a,
                            &[
                                ("title", "title"),
                                ("head", "head"),
                                ("base", "base"),
                                ("body", "body"),
                                ("draft", "draft"),
                            ],
                        ),
                        &[],
                    ),
                )
                .await
            }
            "GITHUB_GET_A_PULL_REQUEST" => self.get(gh_pull(a), vec![]).await,
            // GitHub answers with a status and no body: 204 merged, 404 not merged.
            "GITHUB_CHECK_IF_A_PULL_REQUEST_HAS_BEEN_MERGED" => {
                match self.get(format!("{}/merge", gh_pull(a)), vec![]).await {
                    Ok(_) => Ok(json!({ "merged": true })),
                    Err(e) if e.contains("refused: 404:") && !e.contains("not connected") => {
                        Ok(json!({ "merged": false }))
                    }
                    Err(e) => Err(e),
                }
            }
            "GITHUB_COMMIT_MULTIPLE_FILES" => self.commit_files(a).await,
            // Mailchimp Marketing API 3.0. Scheduling, taking off the schedule and a test answer 204 with no body.
            "MAILCHIMP_GET_LISTS_INFO" => {
                self.get(
                    format!("{}/lists", self.mailchimp().await?),
                    q(&[("count", s(&a["count"])), ("offset", s(&a["offset"]))]),
                )
                .await
            }
            "MAILCHIMP_LIST_SEGMENTS" => {
                self.get(
                    format!(
                        "{}/lists/{}/segments",
                        self.mailchimp().await?,
                        enc(&a["list_id"])
                    ),
                    q(&[("count", s(&a["count"])), ("offset", s(&a["offset"]))]),
                )
                .await
            }
            "MAILCHIMP_ADD_CAMPAIGN" => {
                let mut body = mc_campaign(a);
                body["type"] = a["type"].clone();
                self.post(format!("{}/campaigns", self.mailchimp().await?), body)
                    .await
            }
            "MAILCHIMP_GET_CAMPAIGN_INFO" => {
                let url = self.mc_one(a, "").await?;
                self.get(url, vec![]).await
            }
            "MAILCHIMP_UPDATE_CAMPAIGN_SETTINGS" => {
                let url = self.mc_one(a, "").await?;
                self.call("PATCH", url, Some(mc_campaign(a)), vec![]).await
            }
            "MAILCHIMP_SET_CAMPAIGN_CONTENT" => {
                let url = self.mc_one(a, "/content").await?;
                let body = pick(a, &[("html", "html"), ("plain_text", "plain_text")]);
                self.call("PUT", url, Some(body), vec![]).await
            }
            "MAILCHIMP_SEND_TEST_EMAIL" => {
                let url = self.mc_one(a, "/actions/test").await?;
                let body = pick(
                    a,
                    &[("test_emails", "test_emails"), ("send_type", "send_type")],
                );
                self.post(url, body).await
            }
            "MAILCHIMP_SCHEDULE_CAMPAIGN" => {
                let url = self.mc_one(a, "/actions/schedule").await?;
                self.post(url, pick(a, &[("schedule_time", "schedule_time")]))
                    .await
            }
            "MAILCHIMP_UNSCHEDULE_CAMPAIGN" => {
                let url = self.mc_one(a, "/actions/unschedule").await?;
                self.call("POST", url, None, vec![]).await
            }
            "MAILCHIMP_GET_CAMPAIGN_REPORT" => {
                let mc = self.mailchimp().await?;
                self.get(format!("{mc}/reports/{}", enc(&a["campaign_id"])), vec![])
                    .await
            }
            "MAILCHIMP_LIST_CAMPAIGN_DETAILS" => {
                let mc = self.mailchimp().await?;
                self.get(
                    format!("{mc}/reports/{}/click-details", enc(&a["campaign_id"])),
                    q(&[("count", s(&a["count"])), ("offset", s(&a["offset"]))]),
                )
                .await
            }
            // Calls booked. Calendly lists by when a call starts, so the ones booked since then are among them.
            "CALENDLY_LIST_SCHEDULED_EVENTS" => {
                let me = self.get(format!("{CALENDLY}/users/me"), vec![]).await?;
                self.get(
                    format!("{CALENDLY}/scheduled_events"),
                    q(&[
                        ("user", s(&me["resource"]["uri"])),
                        ("min_start_time", s(&a["since"])),
                        ("count", Some("100".into())),
                        ("page_token", s(&a["page"])),
                    ]),
                )
                .await
            }
            // Who booked one call. Only a call's own id goes into the address.
            "CALENDLY_LIST_EVENT_INVITEES" => {
                let event = a["event"].as_str().unwrap_or("");
                let id = event.rsplit('/').next().unwrap_or("");
                self.get(
                    format!("{CALENDLY}/scheduled_events/{}/invitees", enc(&json!(id))),
                    q(&[("count", Some("10".into()))]),
                )
                .await
            }
            "CAL_FETCH_ALL_BOOKINGS" => {
                self.call_with(
                    "GET",
                    format!("{CAL}/bookings"),
                    None,
                    q(&[
                        ("afterCreatedAt", s(&a["since"])),
                        ("limit", Some("100".into())),
                        ("cursor", s(&a["page"])),
                    ]),
                    vec![("cal-api-version".into(), "2026-05-01".into())],
                )
                .await
            }
            // Instagram's own API for the signed-in Business or Creator account ("me").
            "INSTAGRAM_GET_IG_USER_MEDIA" => {
                self.get(
                    format!("{IG}/{}/media", enc(&a["ig_user_id"])),
                    q(&[("fields", s(&a["fields"])), ("limit", s(&a["limit"]))]),
                )
                .await
            }
            "INSTAGRAM_GET_IG_MEDIA_INSIGHTS" => {
                self.get(
                    format!("{IG}/{}/insights", enc(&a["ig_media_id"])),
                    q(&[("metric", csv(&a["metric"]))]),
                )
                .await
            }
            // Kit API v4. Deleting answers 204 with no body.
            "KIT_LIST_SEGMENTS" => {
                self.get(
                    format!("{KIT}/segments"),
                    q(&[("per_page", s(&a["per_page"])), ("after", s(&a["after"]))]),
                )
                .await
            }
            "KIT_CREATE_BROADCAST" => {
                self.post(format!("{KIT}/broadcasts"), kit_broadcast(a))
                    .await
            }
            "KIT_GET_BROADCAST" => {
                self.get(format!("{KIT}/broadcasts/{}", enc(&a["id"])), vec![])
                    .await
            }
            "KIT_UPDATE_BROADCAST" => {
                let url = format!("{KIT}/broadcasts/{}", enc(&a["id"]));
                self.call("PUT", url, Some(kit_broadcast(a)), vec![]).await
            }
            "KIT_DELETE_BROADCAST" => {
                let url = format!("{KIT}/broadcasts/{}", enc(&a["id"]));
                self.call("DELETE", url, None, vec![]).await
            }
            "KIT_GET_BROADCAST_STATS" => {
                self.get(format!("{KIT}/broadcasts/{}/stats", enc(&a["id"])), vec![])
                    .await
            }
            "WEBFLOW_GET_TOKEN_AUTHORIZED_BY" => {
                self.get(format!("{WF}/token/authorized_by"), vec![]).await
            }
            "WEBFLOW_LIST_WEBFLOW_SITES" => self.get(format!("{WF}/sites"), vec![]).await,
            "WEBFLOW_LIST_COLLECTIONS" => {
                self.get(
                    format!("{WF}/sites/{}/collections", enc(&a["site_id"])),
                    vec![],
                )
                .await
            }
            "WEBFLOW_GET_COLLECTION" => {
                self.get(
                    format!("{WF}/collections/{}", enc(&a["collection_id"])),
                    vec![],
                )
                .await
            }
            "WEBFLOW_LIST_COLLECTION_ITEMS" => {
                self.get(
                    format!("{WF}/collections/{}/items", enc(&a["collection_id"])),
                    q(&[("limit", s(&a["limit"])), ("offset", s(&a["offset"]))]),
                )
                .await
            }
            "WEBFLOW_CREATE_LIVE_COLLECTION_ITEM" => {
                self.post(
                    format!("{WF}/collections/{}/items/live", enc(&a["collection_id"])),
                    json!({ "isArchived": false, "isDraft": false, "fieldData": a["field_data"] }),
                )
                .await
            }
            "SLACK_SEND_MESSAGE" | "SLACK_CHAT_POST_MESSAGE" => {
                let body = pick(
                    a,
                    &[
                        ("channel", "channel"),
                        ("markdown_text", "markdown_text"),
                        ("text", "text"),
                        ("unfurl_links", "unfurl_links"),
                        ("unfurl_media", "unfurl_media"),
                    ],
                );
                slack_ok(self.post(format!("{SLACK}/chat.postMessage"), body).await?)
            }
            "SLACK_LIST_ALL_CHANNELS" => slack_ok(
                self.get(
                    format!("{SLACK}/conversations.list"),
                    q(&[
                        ("limit", s(&a["limit"])),
                        ("exclude_archived", s(&a["exclude_archived"])),
                        ("types", s(&a["types"])),
                    ]),
                )
                .await?,
            ),
            "SLACK_FIND_USER_BY_EMAIL_ADDRESS" => slack_ok(
                self.get(
                    format!("{SLACK}/users.lookupByEmail"),
                    q(&[("email", s(&a["email"]))]),
                )
                .await?,
            ),
            "SLACK_TEST_AUTH" => slack_ok(
                self.call("POST", format!("{SLACK}/auth.test"), None, vec![])
                    .await?,
            ),
            "HUBSPOT_WHO_AM_I" => {
                self.get(format!("{HS}/account-info/v3/details"), vec![])
                    .await
            }
            "HUBSPOT_RETRIEVE_OWNERS" => {
                self.get(
                    format!("{HS}/crm/v3/owners"),
                    vec![("limit".into(), "100".into())],
                )
                .await
            }
            "HUBSPOT_CREATE_CONTACT" => {
                let p = if a["properties"].is_null() {
                    a
                } else {
                    &a["properties"]
                };
                self.post(
                    format!("{HS}/crm/v3/objects/contacts"),
                    json!({ "properties": props(p, &[]) }),
                )
                .await
            }
            "HUBSPOT_UPSERT_CONTACTS" => {
                self.post(
                    format!("{HS}/crm/v3/objects/contacts/batch/upsert"),
                    json!({ "inputs": a["inputs"] }),
                )
                .await
            }
            "HUBSPOT_SEARCH_CRM_OBJECTS_BY_CRITERIA" => {
                self.post(
                    format!("{HS}/crm/v3/objects/{}/search", enc(&a["objectType"])),
                    props(a, &["objectType"]),
                )
                .await
            }
            "HUBSPOT_HUBSPOT_SEARCH_COMPANIES" => {
                self.post(format!("{HS}/crm/v3/objects/companies/search"), a.clone())
                    .await
            }
            "HUBSPOT_HUBSPOT_LIST_COMPANIES" => {
                self.get(
                    format!("{HS}/crm/v3/objects/companies"),
                    q(&[
                        ("limit", s(&a["limit"])),
                        ("properties", csv(&a["properties"])),
                        ("after", s(&a["after"])),
                    ]),
                )
                .await
            }
            "HUBSPOT_HUBSPOT_LIST_DEALS" => {
                self.get(
                    format!("{HS}/crm/v3/objects/deals"),
                    q(&[
                        ("limit", s(&a["limit"])),
                        ("properties", csv(&a["properties"])),
                        ("associations", csv(&a["associations"])),
                        ("after", s(&a["after"])),
                    ]),
                )
                .await
            }
            "HUBSPOT_CREATE_COMPANY" => {
                self.post(
                    format!("{HS}/crm/v3/objects/companies"),
                    json!({ "properties": props(a, &[]) }),
                )
                .await
            }
            "HUBSPOT_UPDATE_COMPANY" => {
                self.call(
                    "PATCH",
                    format!("{HS}/crm/v3/objects/companies/{}", enc(&a["companyId"])),
                    Some(json!({ "properties": a["properties"] })),
                    vec![],
                )
                .await
            }
            "HUBSPOT_HUBSPOT_UPDATE_COMPANIES" => {
                self.post(
                    format!("{HS}/crm/v3/objects/companies/batch/update"),
                    json!({ "inputs": a["inputs"] }),
                )
                .await
            }
            "HUBSPOT_CREATE_DEAL" => {
                self.post(
                    format!("{HS}/crm/v3/objects/deals"),
                    json!({ "properties": props(a, &[]) }),
                )
                .await
            }
            "HUBSPOT_CREATE_BATCH_OF_PROPERTIES" => {
                self.post(
                    format!(
                        "{HS}/crm/v3/properties/{}/batch/create",
                        enc(&a["objectType"])
                    ),
                    json!({ "inputs": a["inputs"] }),
                )
                .await
            }
            "HUBSPOT_SEARCH_CRM_LISTS" => {
                self.post(format!("{HS}/crm/v3/lists/search"), props(a, &[]))
                    .await
            }
            "HUBSPOT_UPDATE_LIST_MEMBERSHIPS" => {
                let op = if a["operation"] == "remove" {
                    "remove"
                } else {
                    "add"
                };
                self.call(
                    "PUT",
                    format!("{HS}/crm/v3/lists/{}/memberships/{op}", enc(&a["list_id"])),
                    Some(a["record_ids"].clone()),
                    vec![],
                )
                .await
            }
            "HUBSPOT_LIST_CONTACTS" => self.hubspot_contacts(a).await,
            "SALESFORCE_WHO_AM_I" => self.get("/services/oauth2/userinfo".into(), vec![]).await,
            "SALESFORCE_EXECUTE_SOQL_QUERY" => {
                self.get(format!("{SF}/query"), q(&[("q", s(&a["soql_query"]))]))
                    .await
            }
            "SALESFORCE_UPDATE_CONTACT_BY_ID" => {
                self.call(
                    "PATCH",
                    format!("{SF}/sobjects/Contact/{}", enc(&a["id"])),
                    Some(props(a, &["id"])),
                    vec![],
                )
                .await
            }
            "SALESFORCE_CREATE_CONTACT" => {
                self.post(
                    format!("{SF}/sobjects/Contact"),
                    pick(
                        a,
                        &[
                            ("Email", "email"),
                            ("FirstName", "first_name"),
                            ("LastName", "last_name"),
                            ("Title", "title"),
                        ],
                    ),
                )
                .await
            }
            "SALESFORCE_CREATE_LEAD" => {
                self.post(format!("{SF}/sobjects/Lead"), props(a, &[]))
                    .await
            }
            "SALESFORCE_GET_LIST_VIEW_RECORDS_BY_NAME" => {
                self.get(
                    format!(
                        "{SF}/ui-api/list-records/{}/{}",
                        enc(&a["sobject_api_name"]),
                        enc(&a["list_view_api_name"])
                    ),
                    q(&[
                        ("pageSize", s(&a["pageSize"])),
                        ("optionalFields", s(&a["optionalFields"])),
                    ]),
                )
                .await
            }
            other => Err(format!("Unknown action {other}")),
        }
    }

    async fn hubspot_contacts(&self, a: &Value) -> Result<Value, String> {
        let limit = a["limit"].as_i64().unwrap_or(100).min(100).to_string();
        if a["list_id"].is_null() || a["list_id"] == "" {
            return self
                .get(
                    format!("{HS}/crm/v3/objects/contacts"),
                    q(&[
                        ("limit", Some(limit)),
                        ("properties", csv(&a["properties"])),
                    ]),
                )
                .await;
        }
        let m = self
            .get(
                format!("{HS}/crm/v3/lists/{}/memberships", enc(&a["list_id"])),
                vec![("limit".into(), limit)],
            )
            .await?;
        let ids: Vec<Value> = m["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| {
                s(if r["recordId"].is_null() {
                    &r["id"]
                } else {
                    &r["recordId"]
                })
            })
            .filter(|x| !x.is_empty())
            .map(|id| json!({ "id": id }))
            .collect();
        if ids.is_empty() {
            return Ok(json!({ "results": [] }));
        }
        let props = if a["properties"].is_null() {
            json!([])
        } else {
            a["properties"].clone()
        };
        self.post(
            format!("{HS}/crm/v3/objects/contacts/batch/read"),
            json!({ "inputs": ids, "properties": props }),
        )
        .await
    }

    /// One commit with every file on `branch`, made from `base_branch` when it doesn't exist yet (Git data API).
    async fn commit_files(&self, a: &Value) -> Result<Value, String> {
        let repo = format!("{GH}/repos/{}/{}", enc(&a["owner"]), enc(&a["repo"]));
        let parent = match self
            .get(
                format!("{repo}/git/ref/heads/{}", enc_path(&a["branch"])),
                vec![],
            )
            .await
        {
            Ok(r) => r["object"]["sha"].clone(),
            Err(_) => {
                let p = self
                    .get(
                        format!("{repo}/git/ref/heads/{}", enc_path(&a["base_branch"])),
                        vec![],
                    )
                    .await?["object"]["sha"]
                    .clone();
                self.post(format!("{repo}/git/refs"), json!({ "ref": format!("refs/heads/{}", a["branch"].as_str().unwrap_or("")), "sha": p })).await?;
                p
            }
        };
        let base_tree = self
            .get(
                format!("{repo}/git/commits/{}", s(&parent).unwrap_or_default()),
                vec![],
            )
            .await?["tree"]["sha"]
            .clone();
        let mut tree = vec![];
        for f in a["upserts"].as_array().into_iter().flatten() {
            let encoding = if f["encoding"] == "base64" {
                "base64"
            } else {
                "utf-8"
            };
            let blob = self
                .post(
                    format!("{repo}/git/blobs"),
                    json!({ "content": f["content"], "encoding": encoding }),
                )
                .await?;
            tree.push(
                json!({ "path": f["path"], "mode": "100644", "type": "blob", "sha": blob["sha"] }),
            );
        }
        let t = self
            .post(
                format!("{repo}/git/trees"),
                json!({ "base_tree": base_tree, "tree": tree }),
            )
            .await?;
        let commit = self
            .post(
                format!("{repo}/git/commits"),
                json!({ "message": a["message"], "tree": t["sha"], "parents": [parent] }),
            )
            .await?;
        self.call(
            "PATCH",
            format!("{repo}/git/refs/heads/{}", enc_path(&a["branch"])),
            Some(json!({ "sha": commit["sha"] })),
            vec![],
        )
        .await?;
        Ok(json!({ "commit": { "sha": commit["sha"] } }))
    }
}

fn crate_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mailchimp_accounts_server() {
        let at = |v: Value| mc_server(&v);
        assert_eq!(
            at(json!({ "state": { "val": { "subdomain": "us20" } } })).as_deref(),
            Some("us20")
        );
        assert_eq!(
            at(json!({ "data": { "dc": "us6" } })).as_deref(),
            Some("us6")
        );
        assert_eq!(
            at(json!({ "state": { "val": { "base_url": "https://us21.api.mailchimp.com/3.0" } } }))
                .as_deref(),
            Some("us21")
        );
        // Never a host of someone else's choosing.
        for bad in ["evil.com/us1", "us1.evil.com#", "", "us"] {
            assert_eq!(
                at(json!({ "state": { "val": { "subdomain": bad } } })),
                None
            );
        }
        assert_eq!(
            at(json!({ "params": { "base_url": "https://us1.api.mailchimp.com.evil.com" } })),
            None
        );
    }
    #[test]
    fn a_mailchimp_campaign_body() {
        let b = mc_campaign(&json!({ "type": "regular", "recipients__list__id": "l1",
            "recipients__segment__opts__saved__segment__id": 7, "settings__subject__line": "Hi", "settings__reply__to": "a@b.co" }));
        assert_eq!(
            b,
            json!({ "recipients": { "list_id": "l1", "segment_opts": { "saved_segment_id": 7 } }, "settings": { "subject_line": "Hi", "reply_to": "a@b.co" } })
        );
    }
    #[test]
    fn a_kit_draft_says_it_has_no_send_time() {
        let b = kit_broadcast(&json!({ "subject": "Hi", "send_at": null,
            "subscriber_filter": [{ "all": [{ "type": "segment", "ids": [3] }] }] }));
        assert_eq!(
            b,
            json!({ "subject": "Hi", "send_at": null,
                "subscriber_filter": [{ "all": [{ "type": "segment", "ids": [3] }], "any": null, "none": null }] })
        );
    }
}
