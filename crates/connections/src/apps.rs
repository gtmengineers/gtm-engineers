//! Any tool on the company's own sign-in account (1,500+), beside the ones the app reads by itself: the directory, the
//! sign-in, and two abilities for the agents: find what a tool can do, and do one of those things. A tool may have
//! hundreds of actions, so they are looked up when needed, never all listed to the AI.

use crate::composio::{Client, enc};
use crate::mcp::{CallErr, CallOut, Kind, MAX_TEXT, ToolInfo, cut};
use crate::{ConnectError, tools};
use serde_json::{Value, json};
use std::time::Duration;

/// Why a read didn't work: the status that came back (0: none did) and the tool's own words.
#[derive(Debug, Clone)]
pub struct Refused {
    pub status: u16,
    pub why: String,
}

/// The two abilities (`added_tools.tools`).
pub const FIND: &str = "find_actions";
pub const USE: &str = "do_action";

/// One connected tool: whose account, on whose key.
#[derive(Clone, Debug)]
pub struct App {
    pub base: String,
    pub key: String,
    pub company: String,
    pub toolkit: String,
    pub account: Option<String>,
}

/// How a person signs in to one: `sign-in` (the tool's own page), `key` (they paste its key there), `none`, or
/// `own-app` (only with a developer app of their own: not offered).
fn how(t: &Value) -> &'static str {
    let has = |k: &str| t[k].as_array().is_some_and(|a| !a.is_empty());
    if t["no_auth"] == json!(true) {
        "none"
    } else if has("composio_managed_auth_schemes") {
        "sign-in"
    } else if key_scheme(t).is_some() {
        "key"
    } else {
        "own-app"
    }
}
fn key_scheme(t: &Value) -> Option<&'static str> {
    let all: Vec<String> = t["auth_schemes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_uppercase))
        .collect();
    ["API_KEY", "BEARER_TOKEN", "BASIC"]
        .into_iter()
        .find(|k| all.iter().any(|x| x == k))
}

/// The directory: most used first, or what matches `q`. `(rows, next, total)`.
pub async fn directory(
    c: &Client,
    q: &str,
    cursor: &str,
) -> Result<(Vec<Value>, Option<String>, i64), ConnectError> {
    let mut path = "/toolkits?limit=30&sort_by=usage".to_owned();
    if !q.is_empty() {
        path.push_str(&format!("&search={}", enc(q)));
    }
    if !cursor.is_empty() {
        path.push_str(&format!("&cursor={}", enc(cursor)));
    }
    let j = c.api("GET", "v3.1", &path, None).await?;
    let rows = j["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let slug = t["slug"].as_str().filter(|s| !s.is_empty())?;
            Some(json!({
                "slug": slug, "name": t["name"].as_str().unwrap_or(slug),
                "about": known_about(slug).map_or_else(|| cut(t["meta"]["description"].as_str().unwrap_or(""), 140), str::to_owned),
                "logo": t["meta"]["logo"].as_str().filter(|u| u.starts_with("https://")),
                "actions": t["meta"]["tools_count"].as_i64(),
                "how": how(t), "key": tools::key_for_toolkit(slug),
            }))
        })
        .collect();
    Ok((
        rows,
        j["next_cursor"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        j["total_items"].as_i64().unwrap_or(0),
    ))
}

/// Every tool's name before the company has a sign-in account, so it can be found and picked first: slug, name, how it
/// signs in, what it's for. Most used first. The live list takes over once there is one.
const KNOWN: &str = include_str!("tools_list.tsv");
const PAGE: usize = 30;
/// What a well-known tool brings, in our words ("Read, draft and send your email", marked `ours` in the list); the rest
/// keep the directory's own line.
fn known_about(slug: &str) -> Option<&'static str> {
    KNOWN
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|f| f[0] == slug && f.last() == Some(&"ours"))
        .map(|f| f[3])
}
/// The same page as [`directory`], from the list the app comes with.
pub fn known(q: &str, cursor: &str) -> (Vec<Value>, Option<String>, i64) {
    let q = q.trim().to_lowercase();
    let mut all: Vec<(usize, [&str; 4])> = KNOWN
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let t = [f.next()?, f.next()?, f.next()?, f.next().unwrap_or("")];
            let name = t[1].to_lowercase();
            // The name itself, then names that start with it, then the rest that have it.
            let rank = if q.is_empty() || name == q {
                0
            } else if name.starts_with(&q) {
                1
            } else if name.contains(&q) || t[0].contains(&q) {
                2
            } else {
                return None;
            };
            Some((rank, t))
        })
        .collect();
    all.sort_by_key(|(rank, _)| *rank);
    let from: usize = cursor.parse().unwrap_or(0);
    let rows = all
        .iter()
        .skip(from)
        .take(PAGE)
        .map(|(_, [slug, name, how, about])| {
            json!({
                "slug": slug, "name": name, "about": about, "how": how, "actions": null,
                "logo": format!("https://logos.composio.dev/api/{slug}"), "key": tools::key_for_toolkit(slug),
            })
        })
        .collect();
    let next = (from + PAGE < all.len()).then(|| (from + PAGE).to_string());
    (rows, next, all.len() as i64)
}

/// Where a sign-in goes: a page to open, or nothing to sign in to.
pub enum Start {
    Link(String),
    NoSignIn,
}

/// Start signing in to one.
pub async fn connect(
    c: &Client,
    company: &str,
    toolkit: &str,
    callback: &str,
) -> Result<Option<Start>, ConnectError> {
    let t = c
        .api("GET", "v3", &format!("/toolkits/{}", enc(toolkit)), None)
        .await?;
    let auth = match how(&t) {
        "none" => return Ok(Some(Start::NoSignIn)),
        "sign-in" => crate::service::managed_auth_config(c, toolkit).await?,
        "key" => key_auth(c, toolkit, key_scheme(&t).unwrap_or("API_KEY")).await?,
        _ => None,
    };
    let Some(auth) = auth else { return Ok(None) };
    let j = c
        .api(
            "POST",
            "v3.1",
            "/connected_accounts/link",
            Some(&json!({ "auth_config_id": auth, "user_id": company, "callback_url": callback })),
        )
        .await?;
    match j["redirect_url"]
        .as_str()
        .filter(|u| u.starts_with("https://"))
    {
        Some(u) => Ok(Some(Start::Link(u.to_owned()))),
        None => Err(ConnectError::Refused("No sign-in link came back".into())),
    }
}

/// The setting for a tool that takes a key (found, else made): the person types the key on the sign-in page, never here.
async fn key_auth(c: &Client, slug: &str, scheme: &str) -> Result<Option<String>, ConnectError> {
    let list = c
        .api(
            "GET",
            "v3.1",
            &format!("/auth_configs?toolkit_slug={}&limit=50", enc(slug)),
            None,
        )
        .await?;
    let found = list["items"].as_array().into_iter().flatten().find(|x| {
        x["is_composio_managed"] != json!(true)
            && x["auth_scheme"].as_str() == Some(scheme)
            && x["status"]
                .as_str()
                .unwrap_or("ENABLED")
                .eq_ignore_ascii_case("ENABLED")
            && x["toolkit"]["slug"]
                .as_str()
                .is_none_or(|s| s.eq_ignore_ascii_case(slug))
    });
    if let Some(id) = found.and_then(|f| f["id"].as_str()) {
        return Ok(Some(id.to_owned()));
    }
    let body = json!({ "toolkit": { "slug": slug },
        "auth_config": { "type": "use_custom_auth", "authScheme": scheme, "credentials": {} } });
    let made = c.api("POST", "v3.1", "/auth_configs", Some(&body)).await?;
    Ok(made["auth_config"]["id"].as_str().map(str::to_owned))
}

/// The company's working account for a tool, newest first.
pub async fn account(
    c: &Client,
    company: &str,
    toolkit: &str,
) -> Result<Option<String>, ConnectError> {
    let j = c
        .api(
            "GET",
            "v3",
            &format!(
                "/connected_accounts?user_ids={}&toolkit_slugs={}&limit=50",
                enc(company),
                enc(toolkit)
            ),
            None,
        )
        .await?;
    let mut on: Vec<&Value> = j["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| {
            x["status"].as_str() == Some("ACTIVE")
                && x["toolkit"]["slug"]
                    .as_str()
                    .is_none_or(|s| s.eq_ignore_ascii_case(toolkit))
        })
        .collect();
    on.sort_by_key(|x| {
        x["updated_at"]
            .as_str()
            .or(x["created_at"].as_str())
            .unwrap_or("")
            .to_owned()
    });
    Ok(on.last().and_then(|x| x["id"].as_str()).map(str::to_owned))
}

pub async fn remove_account(c: &Client, id: &str) -> Result<(), ConnectError> {
    match c
        .api(
            "DELETE",
            "v3",
            &format!("/connected_accounts/{}", enc(id)),
            None,
        )
        .await
    {
        Err(ConnectError::Refused(m)) if m.contains(" 404:") => Ok(()),
        r => r.map(|_| ()),
    }
}

/// What the agents see of it.
pub fn abilities(name: &str) -> Vec<ToolInfo> {
    vec![
        ToolInfo {
            name: FIND.into(),
            title: format!("Find what {name} can do"),
            description: format!(
                "Search what can be read or done in the team's own {name}. Gives each action's name, its inputs, and whether it only reads. Do this before {USE}."
            ),
            schema: json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string", "description": "A few words, like: list deals" } } }),
            kind: Kind::Read,
        },
        ToolInfo {
            name: USE.into(),
            title: format!("Read or change something in {name}"),
            description: format!(
                "Do one {name} action found with {FIND}, on the team's own account. An action that only reads runs right away; any other shows the person an Approve card first."
            ),
            schema: json!({ "type": "object", "required": ["action", "inputs"], "properties": { "action": { "type": "string", "description": format!("The action's exact name from {FIND}") }, "inputs": { "type": "object", "description": "That action's inputs", "additionalProperties": true } } }),
            kind: Kind::Change,
        },
    ]
}

/// A read only when the tool itself says so; anything else asks first (as for tools added by address).
fn kind_of(t: &Value) -> Kind {
    let tag = |k: &str| {
        t["tags"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == k))
    };
    if tag("readOnlyHint") && !tag("destructiveHint") {
        Kind::Read
    } else {
        Kind::Change
    }
}

impl App {
    fn client(&self) -> Client {
        Client::new(&self.base, &self.key)
    }

    /// Is this one of this tool's actions, and does it only read?
    pub async fn action(&self, slug: &str) -> Result<Kind, String> {
        let t = self
            .client()
            .api("GET", "v3.1", &format!("/tools/{}", enc(slug)), None)
            .await
            .map_err(|e| said(&e))?;
        if !t["toolkit"]["slug"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(&self.toolkit))
        {
            return Err(format!(
                "{slug} isn't one of its actions. Look them up with {FIND}."
            ));
        }
        Ok(kind_of(&t))
    }

    /// One action as the tool describes it.
    pub async fn definition(&self, slug: &str) -> Result<Value, Refused> {
        self.client()
            .api(
                "GET",
                "v3.1",
                &format!("/tools/{}?include_pricing=true", enc(slug)),
                None,
            )
            .await
            .map_err(|e| Refused {
                status: 0,
                why: said(&e),
            })
    }

    /// Everything the tool can do, whole: what each action takes, and whether it only reads.
    pub async fn actions(&self) -> Result<Vec<Value>, Refused> {
        let (mut all, mut cursor) = (vec![], String::new());
        for _ in 0..10 {
            let mut path = format!(
                "/tools?toolkit_slug={}&limit=500&include_pricing=true",
                enc(&self.toolkit)
            );
            if !cursor.is_empty() {
                path.push_str(&format!("&cursor={}", enc(&cursor)));
            }
            let (ok, status, j) = self
                .client()
                .request("GET", "v3.1", &path, None, Duration::from_secs(30))
                .await
                .map_err(|e| Refused {
                    status: 0,
                    why: said(&e),
                })?;
            if !ok {
                let e = ConnectError::Refused(format!("Connection service {status}:"));
                return Err(Refused {
                    status,
                    why: said(&e),
                });
            }
            all.extend(j["items"].as_array().into_iter().flatten().cloned());
            match j["next_cursor"]
                .as_str()
                .filter(|s| !s.is_empty() && *s != cursor)
            {
                Some(n) => cursor = n.to_owned(),
                None => break,
            }
        }
        Ok(all)
    }

    /// The whole answer of an action that only reads (the caller made sure of that).
    pub async fn read(&self, action: &str, args: &Value) -> Result<Value, Refused> {
        let mut body = json!({ "user_id": self.company, "arguments": args });
        if let Some(a) = &self.account {
            body["connected_account_id"] = json!(a);
        }
        crate::usage::add(&self.company);
        let (ok, status, mut j) = self
            .client()
            .request(
                "POST",
                "v3.1",
                &format!("/tools/execute/{}", enc(action)),
                Some(&body),
                Duration::from_secs(60),
            )
            .await
            .map_err(|e| Refused {
                status: 0,
                why: said(&e),
            })?;
        let why = j["error"]
            .as_str()
            .or_else(|| j["error"]["message"].as_str())
            .or_else(|| j["message"].as_str())
            .unwrap_or("")
            .to_owned();
        if ok && j["successful"] == json!(true) {
            return Ok(j["data"].take());
        }
        // The tool's own "slow down" comes back inside an answer that worked.
        let low = why.to_lowercase();
        let slow = status == 429
            || low.contains("rate limit")
            || low.contains("too many requests")
            || low.contains(" 429");
        Err(Refused {
            status: if slow { 429 } else { status },
            why: if why.is_empty() {
                format!("It didn't work (error {status}).")
            } else {
                cut(&why, 300)
            },
        })
    }

    async fn find(&self, query: &str) -> Result<CallOut, CallErr> {
        let no = |why: String| CallErr { why, unsure: false };
        let j = self
            .client()
            .api(
                "GET",
                "v3.1",
                &format!(
                    "/tools?toolkit_slug={}&query={}&limit=12",
                    enc(&self.toolkit),
                    enc(query)
                ),
                None,
            )
            .await
            .map_err(|e| no(said(&e)))?;
        let rows: Vec<Value> = j["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                let p = &t["input_parameters"];
                let inputs: serde_json::Map<String, Value> = p["properties"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| {
                        let mut o = json!({ "type": v["type"], "about": cut(v["description"].as_str().unwrap_or(""), 160) });
                        if v["enum"].is_array() {
                            o["oneOf"] = v["enum"].clone();
                        }
                        (k.clone(), o)
                    })
                    .collect();
                json!({ "action": t["slug"], "about": cut(t["description"].as_str().unwrap_or(""), 300),
                        "onlyReads": kind_of(t) == Kind::Read, "inputs": inputs, "required": p["required"] })
            })
            .collect();
        Ok(CallOut {
            text: if rows.is_empty() {
                "Nothing matches. Try other words.".into()
            } else {
                cut(&json!(rows).to_string(), MAX_TEXT)
            },
            is_error: false,
        })
    }

    /// Run one action (or the search for them).
    pub async fn call(&self, tool: &str, args: &Value) -> Result<CallOut, CallErr> {
        if tool == FIND {
            return self.find(args["query"].as_str().unwrap_or("")).await;
        }
        let no = |why: String| CallErr { why, unsure: false };
        self.action(tool).await.map_err(no)?;
        let mut body = json!({ "user_id": self.company, "arguments": if args.is_object() { args.clone() } else { json!({}) } });
        if let Some(a) = &self.account {
            body["connected_account_id"] = json!(a);
        }
        crate::usage::add(&self.company);
        let (ok, status, j) = self
            .client()
            .request(
                "POST",
                "v3.1",
                &format!("/tools/execute/{}", enc(tool)),
                Some(&body),
                Duration::from_secs(60),
            )
            .await
            .map_err(|e| {
                let m = e.to_string();
                CallErr {
                    unsure: !m.contains("couldn't connect"),
                    why: said(&e),
                }
            })?;
        let why = j["error"]
            .as_str()
            .or_else(|| j["error"]["message"].as_str())
            .or_else(|| j["message"].as_str())
            .unwrap_or("");
        if !ok {
            eprintln!(
                "[tools] {} {tool}: {status} {}",
                self.toolkit,
                cut(why, 300)
            );
            return Err(CallErr {
                unsure: status >= 500,
                why: if why.is_empty() {
                    format!("It didn't work (error {status}).")
                } else {
                    cut(why, 300)
                },
            });
        }
        // No clear "it worked": never told as done.
        if !j["successful"].is_boolean() && why.is_empty() {
            return Err(CallErr {
                why: "The answer couldn't be read, so it isn't clear whether it worked.".into(),
                unsure: true,
            });
        }
        if j["successful"] == json!(false) || !why.is_empty() {
            return Ok(CallOut {
                text: if why.is_empty() {
                    "It said no, without a reason.".into()
                } else {
                    cut(why, 600)
                },
                is_error: true,
            });
        }
        Ok(CallOut {
            text: cut(&j["data"].to_string(), MAX_TEXT),
            is_error: false,
        })
    }
}

/// Why, in plain words (the service's own text went to the log).
pub fn said(e: &ConnectError) -> String {
    let m = e.to_string();
    eprintln!("[tools] {m}");
    let status = m
        .split_once("Connection service ")
        .and_then(|(_, r)| r.split(':').next())
        .and_then(|n| n.trim().parse::<u16>().ok());
    match status {
        Some(401 | 403) => "Your Composio key was refused. Put in a new one: Settings › Connections.".into(),
        Some(404) => "There is no such tool or action.".into(),
        Some(429) => "Too many requests just now. Try again in a minute.".into(),
        Some(s) => format!("The sign-in service said no (error {s})."),
        None => "The sign-in service couldn't be reached. Check your internet connection, then try again.".into(),
    }
}

#[cfg(test)]
mod answers {
    use super::*;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    #[tokio::test]
    async fn an_unreadable_answer_is_never_done() {
        let s = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "slug": "NOTION_ADD_PAGE", "tags": [], "toolkit": { "slug": "notion" } }),
            ))
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{\"succ"))
            .expect(1)
            .mount(&s)
            .await;
        let app = App {
            base: s.uri(),
            key: "ak_stand_in".into(),
            company: "co".into(),
            toolkit: "notion".into(),
            account: None,
        };
        let e = app
            .call("NOTION_ADD_PAGE", &json!({}))
            .await
            .expect_err("not done");
        assert!(e.unsure);
    }
}

#[cfg(test)]
mod known_tests {
    use super::known;
    #[test]
    fn every_tool_is_found_before_sign_ins_are_on() {
        let (rows, next, total) = known("", "");
        assert!(total > 2000 && rows.len() == 30 && next.is_some());
        let (rows, _, _) = known(" SalesForce ", "");
        assert_eq!(rows[0]["name"], "Salesforce");
        assert_eq!(rows[0]["how"], "sign-in");
        // Pages follow on, and end.
        let a = known("google", "");
        let b = known("google", a.1.as_deref().expect("more"));
        assert_ne!(a.0[0]["slug"], b.0[0]["slug"]);
        assert!(known("no such tool at all", "").0.is_empty());
        // Ours to show: the sign-in service itself is never on the list.
        assert!(known("composio", "").0.is_empty());
    }
}
