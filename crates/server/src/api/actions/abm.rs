//! ABM's older entry points, Creatives' approvals, the shared table's saved edits and a tool's sign-in start (the
//! app's `pipeline/actions/outbound.ts` abm.findBuyingGroup, `next-steps.ts`, `media.ts` creatives.approve, `table.ts`).
//! A company with its own ABM (every company but the demo) does ABM's work in ABM's own panels, which show the price
//! first: the older entry points say where to go and add nothing.
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::frame_company::{TOOL_CATALOG, own_abm};
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::records::{self, Rec};
use gtm_areas::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// What the older ABM entry points say: target accounts are added in ABM itself.
const ABM_ACCOUNTS_SAY: &str =
    "Add your target accounts in ABM, from a spreadsheet, HubSpot or your ideal customers.";
/// The areas whose tables can be saved (the app's `AREAS` in `pipeline/views/areas.ts`).
const TABLE_AREAS: &[&str] = &[
    "abm",
    "outbound",
    "linkedin",
    "newsletter",
    "creatives",
    "pr",
    "ads",
];

/// The app's `IN_ABM`: the job is done in ABM's own panel.
pub fn in_abm(where_: &str) -> String {
    format!("Do this in ABM › {where_}: it shows the price and asks first")
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "abm.buildAccounts" | "abm.importHubspot" => {
            Ok(json!({ "jobId": null, "say": ABM_ACCOUNTS_SAY }))
        }
        "abm.uploadAccounts" => Err(bad(ABM_ACCOUNTS_SAY)),
        "abm.findBuyingGroup" => find_buying_group(cx, b).await,
        "creatives.approve" => creatives_approve(cx, b).await,
        "table.save" => table_save(cx, b).await,
        "frame.connectTool" => connect_tool(cx, b).await,
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

/// `Array.isArray(v) ? v.map(String) : null`.
fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array().map(|a| a.iter().map(js::string).collect())
}

/// Queue the buying-group search and say how many people it will look for (each target account's missing roles).
async fn find_buying_group(cx: &Cx<'_>, b: &Value) -> AR {
    if own_abm(cx.db(), cx.co()).await? {
        return Err(bad(in_abm("Buying groups › Find the missing roles")));
    }
    let accounts = strings(g(b, "accounts"));
    let input = accounts
        .as_ref()
        .map_or_else(|| json!({}), |a| json!({ "accounts": a }));
    enqueue(
        cx.db(),
        cx.co(),
        "abm.findBuyingGroup",
        &input,
        Opts {
            user_id: cx.user_id(),
            ..Default::default()
        },
    )
    .await?;
    let accts = records::of_kind(cx.db(), cx.co(), "abm.ACCOUNTS").await?;
    let ppl = records::of_kind(cx.db(), cx.co(), "abm.PEOPLE").await?;
    let mut found: i64 = 0;
    for r in &accts {
        let id = &r.doc["value"]["id"];
        if let Some(want) = &accounts
            && !id.as_str().is_some_and(|i| want.iter().any(|w| w == i))
        {
            continue;
        }
        let mut roles: Vec<&Value> = vec![];
        for p in &ppl {
            let p = &p.doc["value"];
            if js::strict_eq(&p["account"], id) && !roles.contains(&&p["role"]) {
                roles.push(&p["role"]);
            }
        }
        found += 5 - roles.len() as i64;
    }
    Ok(json!({ "found": found }))
}

/// "Dec 21" in New York, now.
pub fn ny_month_day() -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, m, d, _) =
        gtm_areas::b::schedules::local("America/New_York", chrono::Utc::now().timestamp_millis());
    format!("{} {d}", MONTHS[m as usize % 12])
}

/// Creatives › approve a creative (into Approved creatives), or the maker's ideas or pictures.
async fn creatives_approve(cx: &Cx<'_>, b: &Value) -> AR {
    let what = sv(g(b, "what"));
    if what == "creative" {
        let ad = g(b, "ad");
        if !js::truthy(ad) {
            return Err(bad("Which creative?"));
        }
        let ms = chrono::Utc::now().timestamp_millis();
        let id = format!("ap-{}", super::setup::base36(ms as u64));
        let ratio = match g(b, "ratio") {
            Value::Null => json!("4:5"),
            v => v.clone(),
        };
        let where_ = match g(b, "where") {
            Value::Null => "LinkedIn".to_owned(),
            v => js::string(v),
        };
        let kind = if g(b, "kind") == "Video" {
            "Video"
        } else {
            "Picture"
        };
        let value = json!({ "id": id, "ad": ad, "ratio": ratio, "where": where_, "kind": kind, "when": ny_month_day() });
        let rec = Rec {
            key: id.clone(),
            doc: json!({ "value": value }),
            sort: -((ms % 1_000_000) as i32),
        };
        records::put(
            cx.db(),
            cx.co(),
            "creatives",
            "creatives.APPROVED",
            &[rec],
            false,
        )
        .await?;
        let headline = match &ad["headline"] {
            Value::Null => "a creative".to_owned(),
            v => js::string(v),
        };
        super::work::put_need(
            cx,
            &json!({ "id": format!("creative:{id}"), "agent": "creatives", "grp": "done", "title": format!("Approved: {headline}"),
                "sub": "In Approved creatives", "source": "maker" }),
        )
        .await?;
        return Ok(json!({ "ok": true, "approvedId": id }));
    }
    if what != "ideas" && what != "pictures" {
        return Err(bad("Approve what?"));
    }
    let ideas = what == "ideas";
    super::work::put_need(
        cx,
        &json!({ "id": format!("maker:{what}"), "agent": "creatives", "grp": "done",
            "title": if ideas { "Ideas approved: SOC 2 in a day" } else { "Pictures approved: SOC 2 in a day" },
            "sub": if ideas { "Next: the pictures (asks first, with the price)" } else { "Next: sizes and approval" },
            "source": "maker" }),
    )
    .await?;
    Ok(json!({ "ok": true }))
}

static TABLE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z]+\.[A-Za-z.]+$").expect("table id"));

/// The shared table's edits for a company: changed and added rows, removed rows, the columns and Keep/Skip, merged
/// into one record per table (`table:<list id>`, in that list's area), which the list laid over the builder's rows.
async fn table_save(cx: &Cx<'_>, b: &Value) -> AR {
    let table = sv(g(b, "table"));
    let area = table.split('.').next().unwrap_or("").to_owned();
    if !TABLE_ID.is_match(&table) || !TABLE_AREAS.contains(&area.as_str()) {
        return Err(bad("That table can't be saved"));
    }
    // A company's own ABM is changed only in ABM (its versioned document): Library's ABM tables are read-only there.
    if table.starts_with("abm.list.") && own_abm(cx.db(), cx.co()).await? {
        return Err(bad(in_abm(if table == "abm.list.accounts" {
            "Accounts"
        } else {
            "Buying groups"
        })));
    }
    let kind = format!("table:{table}");
    let was = records::get(cx.db(), cx.co(), &kind, "=").await?;
    let mut o = match was.as_ref().map(|d| &d["value"]) {
        Some(Value::Object(m)) => m.clone(),
        _ => {
            let mut m = Map::new();
            m.insert("rows".into(), json!({}));
            m.insert("removed".into(), json!([]));
            m.insert("kept".into(), json!({}));
            m
        }
    };
    let mut rows = o
        .get("rows")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for r in g(b, "rows").as_array().into_iter().flatten().take(2000) {
        if let Some(id) = r["id"].as_str() {
            rows.insert(id.to_owned(), r.clone());
        }
    }
    let mut removed: Vec<Value> = o
        .get("removed")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for id in strings(g(b, "removed")).unwrap_or_default() {
        if !removed.iter().any(|x| x.as_str() == Some(id.as_str())) {
            removed.push(json!(id));
        }
        rows.remove(&id);
    }
    o.insert("rows".into(), Value::Object(rows));
    o.insert("removed".into(), Value::Array(removed));
    if let Some(cols) = g(b, "cols").as_array() {
        o.insert("cols".into(), Value::Array(cols.clone()));
    }
    let mut kept = o
        .get("kept")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    // Object.entries: an object's own entries, an array's by place.
    let entries: Vec<(String, Value)> = match g(b, "kept") {
        Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        _ => vec![],
    };
    for (id, v) in entries {
        if v == "Keep" || v == "Skip" {
            kept.insert(id, v);
        }
    }
    o.insert("kept".into(), Value::Object(kept));
    let rec = Rec {
        key: "=".into(),
        doc: json!({ "value": Value::Object(o) }),
        sort: 0,
    };
    records::put(cx.db(), cx.co(), &area, &kind, &[rec], false).await?;
    Ok(json!({ "ok": true }))
}

/// A secret the company saved (the app's `getClientSecret`): sealed values opened, plain ones as they are, one that
/// won't open reads as missing.
pub async fn client_secret(db: &gtm_db::PgPool, co: &str, name: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(db, co, name)
        .await
        .ok()
        .flatten()
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

/// The company's own ad app (Settings › Get set up › Ad accounts), else the server's: every field but the developer
/// token filled (the app's `appFor`).
async fn has_app(db: &gtm_db::PgPool, co: &str, google: bool) -> bool {
    let (p, fields, envs): (&str, &[&str], &[&str]) = if google {
        (
            "google-ads",
            &["client_id", "client_secret", "developer_token"],
            &[
                "GOOGLE_ADS_CLIENT_ID",
                "GOOGLE_ADS_CLIENT_SECRET",
                "GOOGLE_ADS_DEVELOPER_TOKEN",
            ],
        )
    } else {
        (
            "linkedin",
            &["client_id", "client_secret"],
            &["LINKEDIN_CLIENT_ID", "LINKEDIN_CLIENT_SECRET"],
        )
    };
    let mut own = true;
    for f in fields.iter().filter(|f| **f != "developer_token") {
        if client_secret(db, co, &format!("app.{p}.{f}"))
            .await
            .is_none()
        {
            own = false;
        }
    }
    own || fields
        .iter()
        .zip(envs)
        .filter(|(f, _)| **f != "developer_token")
        .all(|(_, e)| env(e).is_some())
}

/// Composio's managed tools by Connections id, and the tool keys a company's own Composio signs in.
const COMPOSIO_TOOLS: &[(&str, &str)] = &[
    ("gsc", "SEARCH_CONSOLE"),
    ("linkedin", "LINKEDIN"),
    ("github", "GITHUB"),
    ("slack", "SLACK"),
    ("mailchimp", "MAILCHIMP"),
    ("instagram-business", "INSTAGRAM"),
    ("analytics", "ANALYTICS"),
    ("calendly", "CALENDLY"),
    ("cal-com", "CAL_COM"),
    ("webflow", "WEBFLOW"),
    ("kit", "KIT"),
];
const OWN_COMPOSIO: &[(&str, &str)] = &[
    ("gsc", "search-console"),
    ("linkedin", "linkedin"),
    ("github", "github"),
    ("slack", "slack"),
    ("mailchimp", "mailchimp"),
    ("instagram-business", "instagram-business"),
    ("analytics", "analytics"),
    ("calendly", "calendly"),
    ("cal-com", "cal-com"),
    ("webflow", "webflow"),
    ("kit", "kit"),
    ("gads", "google-ads"),
    ("meta-ads", "meta-ads"),
    ("hubspot", "hubspot"),
];
const NANGO_TOOLS: &[(&str, &str)] =
    &[("hubspot", "NANGO_HUBSPOT_KEY"), ("zoho", "NANGO_ZOHO_KEY")];
/// Customers never see server settings: `missing` keeps their names for our own checks.
/// Said plainly: nothing is sent anywhere, so it never claims "our team has been told".
const NOT_READY: &str = "This one can't be connected in this version yet.";
const NEED_COMPOSIO_KEY: &str = "Add your Composio key first: the box at the top of Connections.";

fn lookup<'a>(t: &[(&str, &'a str)], k: &str) -> Option<&'a str> {
    t.iter().find(|(x, _)| *x == k).map(|(_, v)| *v)
}
/// `liveFor(kind)`.
fn live_for(kind: &str) -> bool {
    gtm_areas::b::ai::live_for(kind)
}

pub(super) const NO_REACH: &str =
    "The sign-in service couldn't be reached. Check your internet connection, then try again.";
/// Why a tool's sign-in didn't start, and what to do about it.
fn sign_in_failed(status: u16) -> String {
    match status {
        401 | 403 => "Your tool sign-ins key was refused. Put in a new one: Settings › Connections, the box at the top.".into(),
        429 => "Too many sign-ins were started just now. Wait a minute, then try again.".into(),
        500.. => "The sign-in service is having trouble right now. Try again in a few minutes.".into(),
        _ => format!("The sign-in service wouldn't start this one (error {status})."),
    }
}

/// Start a tool's sign-in for a company (the app's `startConnect`). `tool` is the Connections panel's id.
async fn start_connect(cx: &Cx<'_>, tool: &str, callback: &str) -> Result<Value, AErr> {
    let db = cx.db();
    let co = cx.co();
    if tool == "claude" {
        return Ok(
            json!({ "state": "not-here", "say": "Claude connects in the Mac app, with your own Claude sign-in." }),
        );
    }
    // Google Ads: one click on the company's sign-ins account, unless it has its own Google app. LinkedIn Ads has no
    // ready sign-in: the company's own developer app.
    let google = tool == "gads";
    let one_click = google
        && client_secret(db, co, "key:composio").await.is_some()
        && !gtm_connections::own_apps::has_own_app(db, co, "google-ads").await;
    if (google && !one_click) || tool == "lads" {
        let name = if google { "Google Ads" } else { "LinkedIn" };
        if !has_app(db, co, google).await {
            return Ok(
                json!({ "state": "missing", "missing": [format!("app:{tool}")], "say": format!("Add your {name} app first: Settings › Get set up › Ad accounts.") }),
            );
        }
        return Ok(
            json!({ "state": "link", "url": if google { "/api/connections/google-ads/start" } else { "/api/abm/linkedin/start" } }),
        );
    }
    let own_composio = client_secret(db, co, "key:composio").await;
    let shared = env("COMPOSIO_SHARED").as_deref() == Some("yes");
    if lookup(COMPOSIO_TOOLS, tool).is_some()
        || (lookup(OWN_COMPOSIO, tool).is_some() && (own_composio.is_some() || !shared))
    {
        let api_key = own_composio
            .clone()
            .or_else(|| env("COMPOSIO_API_KEY").filter(|_| shared));
        let Some(api_key) = api_key else {
            return Ok(
                json!({ "state": "missing", "missing": ["key:composio"], "say": NEED_COMPOSIO_KEY }),
            );
        };
        let cfg = format!(
            "COMPOSIO_AUTH_CONFIG_{}",
            lookup(COMPOSIO_TOOLS, tool).map_or_else(|| tool.to_uppercase(), str::to_owned)
        );
        let from_env = env(&cfg).filter(|_| own_composio.is_none());
        let auth = match from_env {
            Some(a) => Some(a),
            None => match lookup(OWN_COMPOSIO, tool) {
                Some(key) => resolve_auth_config(&api_key, key, own_composio.is_some()).await?,
                None => None,
            },
        };
        let Some(auth) = auth else {
            return Ok(json!({ "state": "missing", "missing": [cfg], "say": NOT_READY }));
        };
        let base = format!(
            "{}/api/v3",
            gtm_connections::composio::Client::base_from_env().trim_end_matches('/')
        );
        let body = json!({ "auth_config_id": auth, "user_id": co, "callback_url": callback });
        // The company's own key is its yes (this switch is for a server's shared one: with it, no tool could sign in on
        // the Mac app at all).
        if own_composio.is_none() && !live_for("connections") {
            let request = json!({ "method": "POST", "url": format!("{base}/connected_accounts/link"),
                "headers": { "x-api-key": "•••", "content-type": "application/json" }, "body": body });
            return Ok(json!({ "state": "dry-run", "request": request, "say": NOT_READY }));
        }
        let res = gtm_providers::http()
            .post(format!("{base}/connected_accounts/link"))
            .header("x-api-key", api_key)
            .json(&body)
            .timeout(std::time::Duration::from_secs(60))
            .send()
            .await
            .map_err(|e| {
                eprintln!("[connect] {tool}: {}", e.without_url());
                bad(NO_REACH)
            })?;
        let status = res.status().as_u16();
        let j: Value = res.json().await.unwrap_or(Value::Null);
        return match j["redirect_url"].as_str().filter(|u| !u.is_empty()) {
            Some(u) => Ok(json!({ "state": "link", "url": u })),
            None => {
                let why = j
                    .pointer("/error/message")
                    .or_else(|| j.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                eprintln!(
                    "[connect] {tool}: {status} {}",
                    why.chars().take(300).collect::<String>()
                );
                Err(bad(sign_in_failed(status)))
            }
        };
    }
    if let Some(key_env) = lookup(NANGO_TOOLS, tool) {
        let mut missing = vec![];
        if env("NANGO_SECRET_KEY").is_none() {
            missing.push("NANGO_SECRET_KEY");
        }
        if env(key_env).is_none() {
            missing.push(key_env);
        }
        if !missing.is_empty() {
            return Ok(json!({ "state": "missing", "missing": missing, "say": NOT_READY }));
        }
        let base = env("NANGO_HOST")
            .unwrap_or_else(|| "https://api.nango.dev".into())
            .trim_end_matches('/')
            .to_owned();
        let body = json!({ "end_user": { "id": co }, "allowed_integrations": [env(key_env).unwrap_or_default()] });
        if !live_for("connections") {
            let request = json!({ "method": "POST", "url": format!("{base}/connect/sessions"),
                "headers": { "authorization": "•••", "content-type": "application/json" }, "body": body });
            return Ok(json!({ "state": "dry-run", "request": request, "say": NOT_READY }));
        }
        let res = gtm_providers::http()
            .post(format!("{base}/connect/sessions"))
            .bearer_auth(env("NANGO_SECRET_KEY").unwrap_or_default())
            .json(&body)
            .timeout(std::time::Duration::from_secs(60))
            .send()
            .await
            .map_err(|e| AErr::Other(e.to_string()))?;
        let status = res.status().as_u16();
        let j: Value = res.json().await.unwrap_or(Value::Null);
        let url = match (
            j["data"]["connect_link"].as_str(),
            j["data"]["token"].as_str().filter(|t| !t.is_empty()),
        ) {
            (Some(l), _) => l.to_owned(),
            (None, Some(t)) => format!(
                "https://connect.nango.dev?session_token={}",
                gtm_areas::abm_linkedin::util::encode_uri_component(t)
            ),
            _ => String::new(),
        };
        if url.is_empty() {
            return Err(AErr::Other(format!(
                "The sign-in link didn't come back ({status})"
            )));
        }
        let sep = if url.contains('?') { '&' } else { '?' };
        return Ok(
            json!({ "state": "link", "url": format!("{url}{sep}redirect_url={}", gtm_areas::abm_linkedin::util::encode_uri_component(callback)) }),
        );
    }
    Ok(
        json!({ "state": "not-here", "say": "This one connects with a key from your account. Add it under Keys below." }),
    )
}

/// The Composio auth config for a tool (the app's `resolveAuthConfig`): our white-label one only with our shared key,
/// else Composio's managed sign-in on the company's key (found or made). None when it can't be had.
async fn resolve_auth_config(
    api_key: &str,
    tool_key: &str,
    own_key: bool,
) -> Result<Option<String>, AErr> {
    let shared =
        env("COMPOSIO_SHARED").as_deref() == Some("yes") && env("COMPOSIO_API_KEY").is_some();
    if let Some(own) = gtm_connections::tools::auth_config_for(tool_key)
        && shared
        && !own_key
    {
        return Ok(Some(own));
    }
    let Some(slug) = gtm_connections::tools::toolkit_for(tool_key) else {
        return Ok(None);
    };
    let c = gtm_connections::composio::Client::new(
        &gtm_connections::composio::Client::base_from_env(),
        api_key,
    );
    match gtm_connections::service::managed_auth_config(&c, &slug).await {
        Ok(id) => Ok(id),
        Err(e) => {
            eprintln!("[connect] {tool_key}: {e:?}");
            let said = format!("{e:?}");
            let status = said
                .split_once("Connection service ")
                .and_then(|(_, r)| r.split(':').next())
                .and_then(|n| n.trim().parse::<u16>().ok());
            Err(bad(
                status.map_or_else(|| NO_REACH.to_owned(), sign_in_failed)
            ))
        }
    }
}

/// Connections › Connect: the sign-in link (or what's missing); the record says a sign-in started.
async fn connect_tool(cx: &Cx<'_>, b: &Value) -> AR {
    let id = sv(g(b, "id"));
    let Some(tool) = TOOL_CATALOG.iter().find(|t| t["id"] == id.as_str()) else {
        return Err(bad("No tool with that id"));
    };
    let origin = crate::api::own_signin::link_origin(cx.h)?;
    // The sign-in finishes in the person's browser, which on the Mac app has no session of ours: a one-time pass
    // tied to this company, person and tool lets the return land without one.
    let pass = crate::api::routes_small::new_connect_pass(cx.db(), cx.co(), &id, &cx.s.user.email)
        .await
        .map_err(|e| AErr::Other(e.to_string()))?;
    let callback = format!(
        "{origin}/api/b/connections/return?tool={}&co={}&pass={pass}",
        gtm_areas::abm_linkedin::util::encode_uri_component(&id),
        gtm_areas::abm_linkedin::util::encode_uri_component(cx.co()),
    );
    let r = start_connect(cx, &id, &callback).await?;
    if r["state"] == "link" {
        let mut v = tool.as_object().cloned().unwrap_or_default();
        v.insert("state".into(), json!("off"));
        v.insert("sync".into(), json!("Sign-in started"));
        v.insert("who".into(), json!(cx.s.user.email));
        let rec = Rec {
            key: id.clone(),
            doc: json!({ "value": Value::Object(v) }),
            sort: 0,
        };
        records::put(
            cx.db(),
            cx.co(),
            "frame",
            "frame.CONNECTIONS",
            &[rec],
            false,
        )
        .await?;
    }
    Ok(r)
}
