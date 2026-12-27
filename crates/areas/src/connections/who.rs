//! "Connected as …" for every Composio tool except LinkedIn (Node `pipeline/connections/whoami.ts`). Once a tool is
//! active we read who it is with one cheap call, keep it on the connection row (`account_info`) and read again a day
//! later (an hour after a failed read), or at once when the account changes. Names, emails and counts only.

use super::{Conns, text};
use crate::search::gsc::dig;
use crate::toolkit::js;
use gtm_connections::{
    actions::Conn,
    proxy::{Req, proxy},
};
use serde_json::{Value, json};
use std::time::Duration;

/// The tools that have a reader.
pub const READERS: [&str; 7] = [
    "github",
    "search-console",
    "analytics",
    "slack",
    "hubspot",
    "salesforce",
    "webflow",
];

/// A reader's answer: the line and its hover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub hover: Option<String>,
}

/// One tool's door: run an action, or read a URL through the proxy. Tests feed fixed answers.
pub trait Door: Send + Sync {
    fn run<'a>(
        &'a self,
        slug: &'a str,
        args: Value,
    ) -> crate::write::BoxFut<'a, Result<Value, String>>;
    fn ask<'a>(&'a self, endpoint: &'a str) -> crate::write::BoxFut<'a, Result<Value, String>>;
}

fn parse(v: Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(&s).unwrap_or(Value::String(s)),
        other => other,
    }
}

struct Real<'a> {
    c: &'a Conns,
    company: &'a str,
    tool: &'a str,
}
impl Door for Real<'_> {
    fn run<'a>(
        &'a self,
        slug: &'a str,
        args: Value,
    ) -> crate::write::BoxFut<'a, Result<Value, String>> {
        Box::pin(async move {
            let conn = Conn {
                db: &self.c.db,
                base: &self.c.base,
                company: self.company,
                tool: self.tool,
            };
            conn.run(slug, &args).await.map(parse)
        })
    }
    fn ask<'a>(&'a self, endpoint: &'a str) -> crate::write::BoxFut<'a, Result<Value, String>> {
        Box::pin(async move {
            let r = Req {
                endpoint: endpoint.to_owned(),
                ..Default::default()
            };
            proxy(&self.c.db, &self.c.base, self.company, self.tool, &r)
                .await
                .map(parse)
                .map_err(|e| e.to_string())
        })
    }
}

fn d(v: &Value, key: &str) -> Option<Value> {
    dig(v, key, 4).filter(|x| !x.is_null())
}
fn ds(v: &Value, key: &str) -> Option<String> {
    text(d(v, key).as_ref())
}
fn plural(n: usize, w: &str, many: Option<&str>) -> String {
    if n == 1 {
        format!("{n} {w}")
    } else {
        format!(
            "{n} {}",
            many.map_or_else(|| format!("{w}s"), str::to_owned)
        )
    }
}
fn list_of(v: &Value, keys: &[&str]) -> Vec<Value> {
    if let Some(a) = v.as_array() {
        return a.clone();
    }
    for k in keys {
        if let Some(Value::Array(a)) = dig(v, k, 4) {
            return a;
        }
    }
    vec![]
}
fn join(parts: &[Option<String>]) -> String {
    parts
        .iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}
fn hover_list(head: &str, items: &[String]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    let more = if items.len() > 15 {
        format!(" and {} more", items.len() - 15)
    } else {
        String::new()
    };
    Some(format!(
        "{head}: {}{more}",
        items
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    ))
}
async fn google_email(door: &dyn Door) -> Option<String> {
    let v = door
        .ask("https://www.googleapis.com/oauth2/v3/userinfo")
        .await
        .ok()?;
    ds(&v, "email")
}

/// Read who one tool is. `Ok(None)` = the read worked but found nothing; `Err` = it failed.
pub async fn read(tool: &str, door: &dyn Door) -> Result<Option<Line>, String> {
    let line = |label: String, hover: Option<String>| Ok(Some(Line { label, hover }));
    match tool {
        "github" => {
            let me = door
                .run("GITHUB_GET_THE_AUTHENTICATED_USER", json!({}))
                .await?;
            let Some(login) = ds(&me, "login") else {
                return Ok(None);
            };
            let orgs: Vec<String> = match door
                .run(
                    "GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER",
                    json!({ "per_page": 100 }),
                )
                .await
            {
                Ok(v) => list_of(&v, &["organizations", "orgs", "items", "data", "details"])
                    .iter()
                    .filter_map(|o| text(o.get("login")))
                    .collect(),
                Err(_) => vec![],
            };
            let tail = if orgs.is_empty() {
                String::new()
            } else {
                format!(" ({})", plural(orgs.len(), "organisation", None))
            };
            line(
                format!("Connected as {login}{tail}"),
                hover_list("Organizations", &orgs),
            )
        }
        "search-console" => {
            let email = google_email(door).await;
            let n = door
                .run("GOOGLE_SEARCH_CONSOLE_LIST_SITES", json!({}))
                .await
                .ok()
                .map(|v| {
                    list_of(&v, &["siteEntry"])
                        .iter()
                        .filter(|x| {
                            !x.get("permissionLevel")
                                .filter(|v| !v.is_null())
                                .map(js::string)
                                .unwrap_or_default()
                                .to_lowercase()
                                .contains("unverified")
                        })
                        .count()
                });
            if email.is_none() && n.is_none() {
                return Ok(None);
            }
            line(
                join(&[
                    email.map(|e| format!("Connected as {e}")),
                    n.map(|n| plural(n, "property", Some("properties"))),
                ]),
                None,
            )
        }
        "analytics" => {
            let email = google_email(door).await;
            let accounts: Option<Vec<(String, usize)>> = door
                .run(
                    "GOOGLE_ANALYTICS_LIST_ACCOUNT_SUMMARIES",
                    json!({ "pageSize": 200 }),
                )
                .await
                .ok()
                .map(|v| {
                    list_of(&v, &["accountSummaries"])
                        .iter()
                        .map(|a| {
                            (
                                text(a.get("displayName")).unwrap_or_else(|| "Account".into()),
                                a.get("propertySummaries")
                                    .and_then(Value::as_array)
                                    .map_or(0, Vec::len),
                            )
                        })
                        .collect()
                });
            if email.is_none() && accounts.is_none() {
                return Ok(None);
            }
            let props = accounts
                .as_ref()
                .map(|a| a.iter().map(|x| x.1).sum::<usize>());
            let names: Vec<String> = accounts
                .unwrap_or_default()
                .iter()
                .map(|(n, p)| format!("{n} ({p})"))
                .collect();
            line(
                join(&[
                    email.map(|e| format!("Connected as {e}")),
                    props.map(|n| plural(n, "property", Some("properties"))),
                ]),
                hover_list("Accounts", &names),
            )
        }
        "slack" => {
            let v = door.run("SLACK_TEST_AUTH", json!({})).await?;
            let (team, user, url) = (ds(&v, "team"), ds(&v, "user"), ds(&v, "url"));
            let label = match (&user, &team) {
                (Some(u), Some(t)) => format!("Connected as {u} in {t}"),
                (Some(u), None) => format!("Connected as {u}"),
                (None, Some(t)) => format!("{t} workspace"),
                (None, None) => return Ok(None),
            };
            line(label, url)
        }
        "hubspot" => {
            let v = door.run("HUBSPOT_WHO_AM_I", json!({})).await?;
            let id = ["portalId", "portal_id", "hub_id", "hubId"]
                .iter()
                .find_map(|k| d(&v, k));
            let domain = ["hub_domain", "domain", "uiDomain"]
                .iter()
                .find_map(|k| ds(&v, k));
            let user = ds(&v, "user").or_else(|| ds(&v, "email"));
            if !id.as_ref().is_some_and(js::truthy) && domain.is_none() {
                return Ok(None);
            }
            line(
                join(&[
                    user.filter(|u| u.contains('@'))
                        .map(|u| format!("Connected as {u}")),
                    id.map(|i| format!("Account {}", js::string(&i))),
                    domain,
                ]),
                None,
            )
        }
        "salesforce" => {
            let v = door.run("SALESFORCE_WHO_AM_I", json!({})).await?;
            let email = ["email", "preferred_username", "username"]
                .iter()
                .find_map(|k| ds(&v, k));
            let org = [
                "organization_name",
                "org_name",
                "orgName",
                "organization",
                "company_name",
            ]
            .iter()
            .find_map(|k| ds(&v, k));
            let instance = ds(&v, "instance_url").or_else(|| ds(&v, "instanceUrl"));
            if email.is_none() && org.is_none() {
                return Ok(None);
            }
            line(
                join(&[email.map(|e| format!("Connected as {e}")), org]),
                instance.map(|i| i.strip_prefix("https://").unwrap_or(&i).to_owned()),
            )
        }
        "webflow" => {
            let (mut email, mut name) = (None, None);
            if let Ok(v) = door.run("WEBFLOW_GET_TOKEN_AUTHORIZED_BY", json!({})).await {
                email = ds(&v, "email");
                let n: Vec<String> = [ds(&v, "firstName"), ds(&v, "lastName")]
                    .into_iter()
                    .flatten()
                    .collect();
                name = (!n.is_empty()).then(|| n.join(" "));
            }
            let sites: Option<Vec<String>> = door
                .run("WEBFLOW_LIST_WEBFLOW_SITES", json!({}))
                .await
                .ok()
                .map(|v| {
                    list_of(&v, &["sites"])
                        .iter()
                        .map(|x| {
                            text(x.get("displayName"))
                                .or_else(|| text(x.get("shortName")))
                                .unwrap_or_else(|| "Site".into())
                        })
                        .collect()
                });
            if email.is_none() && name.is_none() && sites.is_none() {
                return Ok(None);
            }
            line(
                join(&[
                    email.or(name).map(|w| format!("Connected as {w}")),
                    sites.as_ref().map(|s| plural(s.len(), "site", None)),
                ]),
                hover_list("Sites", sites.as_deref().unwrap_or(&[])),
            )
        }
        _ => Ok(None),
    }
}

/// What the stored line becomes after a read (Node: a read that found nothing or failed keeps an older line for the
/// same account, marked not ok).
pub fn next_who(got: Result<Option<Line>, String>, prev: Option<&Value>, account: &Value) -> Value {
    if let Ok(Some(l)) = got {
        let mut o = serde_json::Map::new();
        o.insert("label".into(), json!(l.label));
        if let Some(h) = l.hover {
            o.insert("hover".into(), json!(h));
        }
        o.insert("for".into(), account.clone());
        o.insert("ok".into(), json!(true));
        return Value::Object(o);
    }
    match prev {
        Some(p) if p.get("for").unwrap_or(&Value::Null) == account && js::truthy(&p["label"]) => {
            let mut p = p.clone();
            p["ok"] = json!(false);
            p
        }
        _ => json!({ "label": "", "for": account, "ok": false }),
    }
}

/// Read who each active Composio tool is, where stale. `force` re-reads `keys` (all readers when None). Never fails.
pub async fn refresh_who(c: &Conns, company: &str, force: bool, keys: Option<&[&str]>) -> usize {
    if !c.ready(company).await {
        return 0;
    }
    let keys: Vec<String> = keys
        .unwrap_or(&READERS)
        .iter()
        .filter(|k| READERS.contains(k))
        .map(|k| (*k).to_owned())
        .collect();
    type Row = (String, Option<String>, Option<Value>, bool);
    let rows: Vec<Row> = sqlx::query_as(
        "select tool_key, account_id, account_info,
                coalesce(account_info_at > now() - case when coalesce((account_info->>'ok')::boolean, false) then interval '1 day' else interval '1 hour' end, false)
           from connections where company_id::text = $1 and provider = 'composio' and status = 'active' and tool_key = any($2)",
    )
    .bind(company)
    .bind(&keys)
    .fetch_all(&c.db)
    .await
    .unwrap_or_default();
    let due: Vec<Row> = rows
        .into_iter()
        .filter(|(_, account, info, recent)| {
            let fresh = *recent
                && info
                    .as_ref()
                    .is_some_and(|i| i.get("for").unwrap_or(&Value::Null) == &json!(account));
            force || !fresh
        })
        .collect();
    let n = due.len();
    let work = due.into_iter().map(|(tool, account, info, _)| async move {
        let door = Real {
            c,
            company,
            tool: &tool,
        };
        let got = match tokio::time::timeout(Duration::from_secs(25), read(&tool, &door)).await {
            Ok(r) => r,
            Err(_) => Err("timed out".into()),
        };
        if let Err(e) = &got {
            eprintln!("connections who {tool}: {}", js::slice(e, 200));
        }
        let who = next_who(got, info.as_ref(), &json!(account));
        let _ = sqlx::query("update connections set account_info = $3, account_info_at = now() where company_id::text = $1 and tool_key = $2")
            .bind(company)
            .bind(&tool)
            .bind(&who)
            .execute(&c.db)
            .await;
    });
    futures::future::join_all(work).await;
    n
}

/// What the screens get for one row: the line and its hover, never the account id. None when nothing's known.
pub fn public_who(info: &Value) -> Option<Value> {
    let label = info.get("label")?.as_str().filter(|l| !l.is_empty())?;
    Some(
        json!({ "label": label, "hover": info.get("hover").filter(|h| !h.is_null()).cloned().unwrap_or(Value::Null) }),
    )
}
