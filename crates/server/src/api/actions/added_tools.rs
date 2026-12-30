//! Tools a company adds itself (Settings › Connections › Add a tool): any MCP server by URL (with a
//! key or headers, kept sealed) or, in the Mac app, a local command. Test it to list its tools with a read/change
//! label (a read only when the server marks it read-only; no label asks), switch it on per agent, flip a label, remove it. In chat, an agent may use a read tool freely; a change asks
//! first and runs only after a yes (`tools.runCall`). Every call is logged (`added_tool_calls`).
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::chief::AGENT_KEYS;
use gtm_areas::toolkit::js;
use gtm_connections::mcp::{self, Kind, Transport};
use gtm_connections::mcp_store as store;
use gtm_db::effects::{self, Act, Fail, Key, Who};
use serde_json::{Value, json};
use std::future::Future;

pub const NAMES: &[&str] = &[
    "tools.added",
    "tools.test",
    "tools.add",
    "tools.remove",
    "tools.setAgents",
    "tools.setKind",
    "tools.runCall",
    "tools.declineCall",
    "tools.run",
    "tools.directory",
    "tools.connectApp",
    "tools.clarity",
];

/// One-click tools: (id, name, address). Instantly's own hosted MCP takes the API key as a bearer header
/// (developer.instantly.ai/mcp/authentication).
pub const PRESETS: &[(&str, &str, &str)] =
    &[("instantly", "Instantly", "https://mcp.instantly.ai/mcp")];

/// The company's saved Instantly key (Outbound › connect Instantly keeps it as INSTANTLY_API_KEY; Settings › Keys as
/// key:instantly). Read without rewriting the row: the sender reads it as stored.
async fn instantly_key(db: &gtm_db::PgPool, co: &str) -> Result<Option<String>, sqlx::Error> {
    for name in ["INSTANTLY_API_KEY", "key:instantly"] {
        let raw: Option<String> = sqlx::query_scalar(
            "select value from client_secrets where workspace_id::text = $1 and name = $2",
        )
        .bind(co)
        .bind(name)
        .fetch_optional(db)
        .await?;
        if let Some(k) = raw
            .as_deref()
            .and_then(|r| gtm_connections::keys::secrets::read(co, name, r))
        {
            return Ok(Some(k));
        }
    }
    Ok(None)
}

/// A command line split into words ("quoted words" kept whole).
pub fn split_command(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quote, mut any) = (String::new(), None::<char>, false);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn pairs_of(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let k = js::trim(&sv(g(p, "name"))).to_owned();
            let v = js::trim(&sv(g(p, "value"))).to_owned();
            (!k.is_empty() && !v.is_empty()).then_some((k, v))
        })
        .collect()
}

/// What the form describes: its place, the sealed part, and how to reach it.
struct Form {
    name: String,
    transport: &'static str,
    url: Option<String>,
    command: Option<String>,
    args: Vec<String>,
    preset: Option<String>,
    secret: store::Secret,
}

async fn form_of(cx: &Cx<'_>, b: &Value) -> Result<Form, AErr> {
    let preset = g(b, "preset")
        .as_str()
        .filter(|p| PRESETS.iter().any(|x| x.0 == *p))
        .map(str::to_owned);
    let pre = preset
        .as_deref()
        .and_then(|p| PRESETS.iter().find(|x| x.0 == p));
    let mut name = js::slice(js::trim(&sv(g(b, "name"))), 60);
    if name.is_empty()
        && let Some(p) = pre
    {
        name = p.1.to_owned();
    }
    if name.is_empty() {
        return Err(bad(cx.tr("Name the tool", &[])));
    }
    let mut secret = store::Secret {
        headers: pairs_of(g(b, "headers")),
        env: pairs_of(g(b, "env")),
    };
    let mut key = js::trim(&sv(g(b, "key"))).to_owned();
    if key.is_empty() && preset.as_deref() == Some("instantly") {
        key = instantly_key(cx.db(), cx.co()).await?.unwrap_or_default();
        if key.is_empty() {
            return Err(bad(cx.tr(
                "Paste your Instantly API key (Instantly › Settings › Integrations › API Keys)",
                &[],
            )));
        }
    }
    if !key.is_empty()
        && !secret
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    {
        let v = if key.to_lowercase().starts_with("bearer ") {
            key
        } else {
            format!("Bearer {key}")
        };
        secret.headers.push(("Authorization".into(), v));
    }
    let url = pre
        .map(|p| p.2.to_owned())
        .or_else(|| Some(js::trim(&sv(g(b, "url"))).to_owned()).filter(|u| !u.is_empty()));
    let command_line = js::trim(&sv(g(b, "command"))).to_owned();
    if let Some(u) = url {
        mcp::check_url(&u).await.map_err(bad)?;
        return Ok(Form {
            name,
            transport: "http",
            url: Some(u),
            command: None,
            args: vec![],
            preset,
            secret,
        });
    }
    if command_line.is_empty() {
        return Err(bad(cx.tr(
            "Paste the tool's address (https://…) or, in the Mac app, its command",
            &[],
        )));
    }
    if !mcp::stdio_allowed() {
        return Err(bad(cx.tr(
            "A tool that runs on this computer works only in the Mac app.",
            &[],
        )));
    }
    let mut words = split_command(&command_line);
    let command = words.remove(0);
    Ok(Form {
        name,
        transport: "stdio",
        url: None,
        command: Some(command),
        args: words,
        preset,
        secret,
    })
}

fn transport_of(f: &Form) -> Transport {
    match f.transport {
        "stdio" => Transport::Stdio {
            command: f.command.clone().unwrap_or_default(),
            args: f.args.clone(),
            env: f.secret.env.clone(),
        },
        _ => Transport::Http {
            url: f.url.clone().unwrap_or_default(),
            headers: f.secret.headers.clone(),
        },
    }
}

fn tools_shown(found: &[mcp::ToolInfo]) -> Vec<Value> {
    found
        .iter()
        .map(|t| json!({ "name": t.name, "title": t.title, "description": t.description, "kind": t.kind.as_str() }))
        .collect()
}

fn agents_of(b: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in g(b, "agents")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if AGENT_KEYS.contains(&a) && !out.iter().any(|x| x == a) {
            out.push(a.to_owned());
        }
    }
    out
}

async fn view_all(cx: &Cx<'_>) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let mut tools = Vec::new();
    for a in store::list(db, co).await? {
        let s = store::secret(db, co, &a.id).await?;
        tools.push(store::view(&a, &s));
    }
    let has_instantly = instantly_key(db, co).await?.is_some();
    let presets: Vec<Value> = PRESETS
        .iter()
        .map(|(id, name, url)| json!({ "id": id, "name": name, "url": url, "hasKey": *id == "instantly" && has_instantly }))
        .collect();
    Ok(
        json!({ "tools": tools, "calls": store::recent_calls(db, co, 20).await?, "presets": presets, "desktop": mcp::desktop() }),
    )
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let id = sv(g(b, "id"));
    match name {
        "tools.added" => view_all(cx).await,
        "tools.test" => {
            // A saved tool by id (its list refreshed and kept), or the form before saving (nothing kept).
            if !id.is_empty() {
                let a = store::get(db, co, &id)
                    .await?
                    .ok_or_else(|| bad(cx.tr("That tool is gone", &[])))?;
                let t = store::transport(db, co, &a).await?;
                return match mcp::list_tools(&t).await {
                    Ok(found) => {
                        store::set_tools(db, co, &id, &found).await?;
                        Ok(json!({ "ok": true, "tools": tools_shown(&found) }))
                    }
                    Err(e) => {
                        store::set_failed(db, co, &id, &e).await?;
                        Ok(json!({ "ok": false, "error": e }))
                    }
                };
            }
            let f = form_of(cx, b).await?;
            match mcp::list_tools(&transport_of(&f)).await {
                Ok(found) => Ok(json!({ "ok": true, "tools": tools_shown(&found) })),
                Err(e) => Ok(json!({ "ok": false, "error": e })),
            }
        }
        "tools.add" => {
            let f = form_of(cx, b).await?;
            let found = mcp::list_tools(&transport_of(&f)).await.map_err(bad)?;
            let agents = agents_of(b);
            let place = store::Place {
                id: None,
                name: &f.name,
                transport: f.transport,
                url: f.url.as_deref(),
                command: f.command.as_deref(),
                args: &f.args,
                preset: f.preset.as_deref(),
                agents: &agents,
                by: cx.user_id(),
            };
            let new_id = match store::save(db, co, &place).await {
                Ok(i) => i,
                Err(sqlx::Error::Database(d)) if d.is_unique_violation() => {
                    return Err(bad(cx.tr(
                        "You already have a tool called {name}",
                        &[("name", &f.name)],
                    )));
                }
                Err(e) => return Err(e.into()),
            };
            store::put_secret(db, co, &new_id, &f.secret).await?;
            store::set_tools(db, co, &new_id, &found).await?;
            let a = store::get(db, co, &new_id)
                .await?
                .ok_or_else(|| bad("That tool is gone"))?;
            Ok(json!({ "ok": true, "tool": store::view(&a, &f.secret) }))
        }
        "tools.remove" => {
            let a = store::get(db, co, &id).await?;
            if let Some(a) = &a
                && let Transport::App(app) = store::transport(db, co, a).await?
                && let Some(account) = &app.account
            {
                // Signed out there too, or it says why not (it used to look removed and stay signed in).
                let c = gtm_connections::composio::Client::new(&app.base, &app.key);
                gtm_connections::apps::remove_account(&c, account)
                    .await
                    .map_err(|e| bad(gtm_connections::apps::said(&e)))?;
            }
            if !store::remove(db, co, &id).await? {
                return Err(bad(cx.tr("That tool is gone", &[])));
            }
            if a.is_some_and(|a| a.preset.as_deref() == Some(gtm_connections::clarity::PRESET)) {
                gtm_connections::clarity::sign_out(db, co).await?;
                into_warehouse(db, co).await;
            }
            Ok(json!({ "ok": true }))
        }
        "tools.setAgents" => {
            if !store::set_agents(db, co, &id, &agents_of(b)).await? {
                return Err(bad(cx.tr("That tool is gone", &[])));
            }
            Ok(json!({ "ok": true }))
        }
        "tools.setKind" => {
            let kind = Kind::parse(&sv(g(b, "kind"))).ok_or_else(|| bad("Pick read or change"))?;
            if !store::set_kind(db, co, &id, &sv(g(b, "tool")), kind).await? {
                return Err(bad(cx.tr("That tool is gone", &[])));
            }
            Ok(json!({ "ok": true }))
        }
        "tools.runCall" => run_call(cx, &sv(g(b, "callId"))).await,
        "tools.declineCall" => decline_call(cx, &sv(g(b, "callId"))).await,
        "tools.run" => run_approved(cx, b).await,
        "tools.directory" => directory(cx, b).await,
        "tools.connectApp" => connect_app(cx, b).await,
        "tools.clarity" => clarity(cx, b).await,
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

/// Its data comes into the warehouse from now on (or stops coming).
async fn into_warehouse(db: &gtm_db::PgPool, co: &str) {
    if let Err(e) = gtm_areas::wh::link::sync_warehouse(db, co).await {
        eprintln!("[tools] warehouse {co}: {e}");
    }
}

/// Microsoft Clarity: sign in in this computer's browser (`start`), pick the company's project (`project`), and it's one of the
/// company's tools, on for every agent. With neither: how it's going.
async fn clarity(cx: &Cx<'_>, b: &Value) -> AR {
    use gtm_connections::clarity as c;
    let (db, co) = (cx.db(), cx.co());
    let was = store::list(db, co)
        .await?
        .into_iter()
        .find(|a| a.preset.as_deref() == Some(c::PRESET));
    if g(b, "start") == &json!(true) {
        // The sign-in comes back to this computer.
        if !mcp::stdio_allowed() {
            return Err(bad(
                cx.tr("Microsoft Clarity connects only in the Mac app.", &[])
            ));
        }
        c::start(db, co, g(b, "other") == &json!(true));
        // Usually there at once: the page can open from the click itself.
        for _ in 0..50 {
            if c::state(co) != Some(c::State::Starting) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }
    if g(b, "stop") == &json!(true) {
        c::forget(co);
    }
    let now = c::state(co);
    let picked = sv(g(b, "project"));
    if let Some(c::State::Pick(ps, signed)) = &now
        && let Some(p) = ps
            .iter()
            .find(|p| p.id == picked)
            // Just signed in with one project: that's the one. Change project always shows what there is.
            .or_else(|| ps.first().filter(|_| ps.len() == 1 && !signed.kept()))
    {
        let agents: Vec<String> = match &was {
            Some(a) => a.agents.clone(),
            None => AGENT_KEYS.iter().map(|a| (*a).to_owned()).collect(),
        };
        if !c::pick(db, co, signed, p).await? {
            c::forget(co);
            return Ok(json!({ "can": true, "state": "failed", "error": c::ENDED }));
        }
        let address = c::address();
        let place = store::Place {
            id: was.as_ref().map(|a| a.id.as_str()),
            name: was.as_ref().map_or(c::NAME, |a| a.name.as_str()),
            transport: "http",
            url: Some(&address),
            command: None,
            args: &[],
            preset: Some(c::PRESET),
            agents: &agents,
            by: cx.user_id(),
        };
        let id = store::save(db, co, &place).await?;
        store::set_tools(db, co, &id, &c::tools()).await?;
        c::forget(co);
        into_warehouse(db, co).await;
        return Ok(json!({ "can": true, "state": "on", "project": p.name }));
    }
    let can = mcp::stdio_allowed();
    Ok(match now {
        Some(c::State::Starting) => json!({ "can": can, "state": "starting" }),
        Some(c::State::Waiting(url)) => json!({ "can": can, "state": "waiting", "url": url }),
        Some(c::State::Pick(ps, _)) => {
            let current = c::chosen(db, co).await.map(|p| p.id);
            json!({ "can": can, "state": "pick", "current": current, "projects": ps.iter().map(|p| json!({ "id": p.id, "name": p.name })).collect::<Vec<_>>() })
        }
        Some(c::State::Failed(e)) => json!({ "can": can, "state": "failed", "error": e }),
        None if was.is_some() && !c::signed_in(db, co).await => {
            json!({ "can": can, "state": "failed", "error": c::ENDED })
        }
        None if was.is_some() => {
            let name = c::chosen(db, co).await.map(|p| p.name);
            json!({ "can": can, "state": "on", "project": name.filter(|n| !n.is_empty()) })
        }
        None => json!({ "can": can, "state": "off" }),
    })
}

// ---- any tool, by signing in ------------------------------------------------------------------------------------------

/// The Connections row that already reads this tool by itself (its data feeds the agents), when there is one.
fn own_row(key: Option<&str>, slug: &str) -> Option<&'static str> {
    let id = match (key.unwrap_or(""), slug) {
        ("search-console", _) => "gsc",
        ("google-ads", _) => "gads",
        (_, "linkedin_ads") => "lads",
        (k, _) => k,
    };
    gtm_areas::b::frame_company::TOOL_CATALOG
        .iter()
        .find_map(|t| {
            t["id"]
                .as_str()
                .filter(|x| *x == id && !gtm_areas::b::frame_company::hidden(x))
        })
}
async fn client(cx: &Cx<'_>) -> Result<Option<gtm_connections::composio::Client>, AErr> {
    let k = gtm_connections::keys::for_company(cx.db(), cx.co())
        .await
        .map_err(|e| AErr::Other(e.to_string()))?;
    Ok(k.map(|k| {
        gtm_connections::composio::Client::new(
            &gtm_connections::composio::Client::base_from_env(),
            &k.value,
        )
    }))
}
async fn directory(cx: &Cx<'_>, b: &Value) -> AR {
    let (q, cursor) = (
        js::slice(js::trim(&sv(g(b, "q"))), 80),
        js::slice(&sv(g(b, "cursor")), 400),
    );
    let c = client(cx).await?;
    let (mut rows, next, total) = match &c {
        Some(c) => gtm_connections::apps::directory(c, &q, &cursor)
            .await
            .map_err(|e| bad(gtm_connections::apps::said(&e)))?,
        // Found and picked before sign-ins are on.
        None => gtm_connections::apps::known(&q, &cursor),
    };
    let on: Vec<String> = store::list(cx.db(), cx.co())
        .await?
        .into_iter()
        .filter(|a| a.transport == "app")
        .filter_map(|a| a.args.first().cloned())
        .collect();
    for r in &mut rows {
        r["row"] = json!(own_row(r["key"].as_str(), r["slug"].as_str().unwrap_or("")));
        r["on"] = json!(on.iter().any(|s| Some(s.as_str()) == r["slug"].as_str()));
    }
    Ok(json!({ "ready": c.is_some(), "rows": rows, "next": next, "total": total }))
}
/// `app:<toolkit>`: a sign-in to a tool from the directory (its return is `connections_return`).
pub const APP: &str = "app:";
async fn connect_app(cx: &Cx<'_>, b: &Value) -> AR {
    let slug = sv(g(b, "slug")).to_lowercase();
    if slug.is_empty()
        || slug.len() > 80
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    {
        return Err(bad(cx.tr("That tool is gone", &[])));
    }
    let Some(c) = client(cx).await? else {
        return Ok(json!({ "state": "need-key" }));
    };
    let id = format!("{APP}{slug}");
    let origin = crate::api::own_signin::link_origin(cx.h)?;
    let pass = crate::api::routes_small::new_connect_pass(cx.db(), cx.co(), &id, &cx.s.user.email)
        .await
        .map_err(|e| AErr::Other(e.to_string()))?;
    let enc = gtm_areas::abm_linkedin::util::encode_uri_component;
    let callback = format!(
        "{origin}/api/b/connections/return?tool={}&co={}&pass={pass}",
        enc(&id),
        enc(cx.co())
    );
    match gtm_connections::apps::connect(&c, cx.co(), &slug, &callback)
        .await
        .map_err(|e| bad(gtm_connections::apps::said(&e)))?
    {
        Some(gtm_connections::apps::Start::Link(url)) => Ok(json!({ "state": "link", "url": url })),
        Some(gtm_connections::apps::Start::NoSignIn) => {
            app_on(cx.db(), cx.co(), &c, &slug, true)
                .await
                .map_err(bad)?;
            Ok(json!({ "state": "on" }))
        }
        None => Err(bad(cx.tr(
            "This one needs a developer app of your own, so it can't be connected here.",
            &[],
        ))),
    }
}
/// Back from its sign-in: kept as one of the company's tools, on for every agent. Its name, or why it isn't on.
pub async fn app_on(
    db: &gtm_db::PgPool,
    co: &str,
    c: &gtm_connections::composio::Client,
    slug: &str,
    no_sign_in: bool,
) -> Result<String, String> {
    use gtm_connections::apps;
    let e = |x: sqlx::Error| x.to_string();
    let account = apps::account(c, co, slug)
        .await
        .map_err(|e| apps::said(&e))?;
    if account.is_none() && !no_sign_in {
        return Err("The sign-in didn't finish".into());
    }
    let name = c
        .api("GET", "v3", &format!("/toolkits/{slug}"), None)
        .await
        .ok()
        .and_then(|t| t["name"].as_str().map(str::to_owned))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| slug.to_owned());
    let was = store::list(db, co)
        .await
        .map_err(e)?
        .into_iter()
        .find(|a| a.transport == "app" && a.args.first().is_some_and(|s| s == slug));
    let args = vec![slug.to_owned(), account.unwrap_or_default()];
    let all: Vec<String> = AGENT_KEYS.iter().map(|a| (*a).to_owned()).collect();
    let mut place = store::Place {
        id: was.as_ref().map(|a| a.id.as_str()),
        name: was.as_ref().map_or(name.as_str(), |a| a.name.as_str()),
        transport: "app",
        url: None,
        command: None,
        args: &args,
        preset: None,
        agents: was.as_ref().map_or(&all, |a| &a.agents),
        by: None,
    };
    let id = match store::save(db, co, &place).await {
        // The same name was added by address already.
        Err(sqlx::Error::Database(d)) if d.is_unique_violation() => {
            let other = format!("{name} (signed in)");
            place.name = &other;
            store::save(db, co, &place).await.map_err(e)?
        }
        r => r.map_err(e)?,
    };
    store::set_tools(db, co, &id, &apps::abilities(&name))
        .await
        .map_err(e)?;
    into_warehouse(db, co).await;
    Ok(name)
}
/// "Do this action" on a signed-in tool, as the action itself: its own name, its inputs, and whether it only reads.
async fn real_action(
    db: &gtm_db::PgPool,
    co: &str,
    a: &store::Added,
    entry: Kind,
    args: &Value,
) -> Result<(String, Value, Kind, bool), String> {
    let slug = args["action"].as_str().unwrap_or("").trim().to_owned();
    let Transport::App(app) = store::transport(db, co, a)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Err("That tool is gone".into());
    };
    let kind = app.action(&slug).await?;
    let only_reads = kind == Kind::Read;
    // Switched to "use freely" by a person: nothing asks.
    let kind = if entry == Kind::Read {
        Kind::Read
    } else {
        kind
    };
    let inputs = if args["inputs"].is_object() {
        args["inputs"].clone()
    } else {
        json!({})
    };
    Ok((slug, inputs, kind, only_reads))
}
/// Call it. What a signed-in tool's own reads give back is kept in the warehouse, and updated from now on like the rest.
async fn call_added(
    db: &gtm_db::PgPool,
    co: &str,
    a: &store::Added,
    tool: &str,
    args: &Value,
    only_reads: bool,
) -> Result<mcp::CallOut, mcp::CallErr> {
    let no = |why: String| mcp::CallErr { why, unsure: false };
    let tr = store::transport(db, co, a)
        .await
        .map_err(|e| no(e.to_string()))?;
    let Transport::App(app) = &tr else {
        return mcp::call_tool(&tr, tool, args).await;
    };
    if !only_reads {
        return mcp::call_tool(&tr, tool, args).await;
    }
    let got = app.read(tool, args).await.map_err(|e| no(e.why))?;
    if let Err(e) =
        gtm_areas::wh::connectors::apps::keep_read(db, co, &app.toolkit, tool, args, &got).await
    {
        eprintln!("[tools] keep {tool}: {e}");
    }
    Ok(mcp::CallOut {
        text: mcp::cut(&got.to_string(), mcp::MAX_TEXT),
        is_error: false,
    })
}
/// "GMAIL_SEND_EMAIL" → "send email": what an Approve card says.
fn action_words(a: &store::Added, tool: &str) -> String {
    if a.transport != "app" {
        return tool.to_owned();
    }
    let t = tool.to_lowercase();
    let slug = a.args.first().map(|s| s.to_lowercase()).unwrap_or_default();
    t.strip_prefix(&format!("{slug}_"))
        .unwrap_or(&t)
        .replace('_', " ")
}
fn is_action(a: &store::Added, tool: &str) -> bool {
    a.transport == "app" && tool == gtm_connections::apps::USE
}

// ---- in the person's own Claude Code or Codex ----------------------------------------------------------------------

/// A tool the team added, as the running AI sees it beside the app's own.
pub struct Offered {
    pub name: String,
    pub server: store::Added,
    pub tool: Value,
}

impl Offered {
    fn kind(&self) -> Kind {
        Kind::parse(self.tool["kind"].as_str().unwrap_or("")).unwrap_or(Kind::Change)
    }

    /// Its line in the run's tool list: the tool's own words and whole input schema.
    pub fn listed(&self) -> Value {
        let how = match self.kind() {
            Kind::Read => "Looks only.",
            Kind::Change if self.server.transport == "app" => "",
            Kind::Change => {
                "Asks first: shows the person an Approve card and waits; nothing runs until their yes."
            }
        };
        let schema = &self.tool["schema"];
        json!({ "name": self.name,
                "description": format!("{} › {} (a tool the team added). {} {how}", self.server.name,
                    self.tool["name"].as_str().unwrap_or(""), self.tool["description"].as_str().unwrap_or("")),
                "inputSchema": if schema.is_object() { schema.clone() } else { json!({ "type": "object", "additionalProperties": true }) } })
    }
}

/// "t_1a2b3c_4_create_campaign": which added tool (its id and place) and a readable end, within the 64 characters a
/// tool name may have once the CLI adds its own prefix.
fn offered_name(id: &str, at: usize, tool: &str) -> String {
    let id: String = id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(6)
        .collect();
    let end: String = tool
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(36)
        .collect();
    format!("t_{id}_{at}_{end}")
}

/// The tools switched on for this agent. The conversation itself picks and combines them (a side script used to
/// pick one from the last message alone and answer in a few lines, without the chat or the company).
pub async fn offered(db: &gtm_db::PgPool, co: &str, agent: &str) -> Vec<Offered> {
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    match store::for_agent(db, co, agent).await {
        Ok(l) => l
            .into_iter()
            // Agents read Clarity's visits from the warehouse (company_data, ask_data), never from Clarity.
            .filter(|(server, _)| {
                server.preset.as_deref() != Some(gtm_connections::clarity::PRESET)
            })
            .map(|(server, tool)| {
                let n = seen.entry(server.id.clone()).or_default();
                *n += 1;
                let name = offered_name(&server.id, *n, tool["name"].as_str().unwrap_or(""));
                Offered { name, server, tool }
            })
            .collect(),
        Err(e) => {
            eprintln!("[added tools] {agent}: {e}");
            vec![]
        }
    }
}

/// Use one from a chat run: a read runs and gives back what the tool said; a change is an Approve card (`tools.run`).
pub async fn use_offered(
    db: &gtm_db::PgPool,
    co: &str,
    user: &str,
    agent: &str,
    job: &str,
    o: &Offered,
    args: &Value,
) -> super::chat_tools::Used {
    use super::chat_tools::{Out, Used};
    let mut tool = o.tool["name"].as_str().unwrap_or("").to_owned();
    let (mut kind, mut given, mut only_reads) = (o.kind(), args.clone(), false);
    if is_action(&o.server, &tool) {
        match real_action(db, co, &o.server, kind, args).await {
            Ok(r) => (tool, given, kind, only_reads) = r,
            Err(why) => return Used::Failed(format!("{}: {why}", o.server.name)),
        }
    }
    let args = &given;
    if kind == Kind::Change {
        return Used::Ask(Out::Asked {
            title: format!(
                "Run {} in {}",
                action_words(&o.server, &tool),
                o.server.name
            ),
            line: args_line(args),
            text: format!(
                "{} › {tool} changes something there, so it needs your yes.",
                o.server.name
            ),
            action: json!({ "name": "tools.run", "body": { "toolId": o.server.id, "tool": tool, "agent": agent, "args": args } }),
        });
    }
    let ran = async {
        let e = |x: sqlx::Error| x.to_string();
        let call = store::log_call(
            db,
            co,
            &store::NewCall {
                tool_id: &o.server.id,
                server_name: &o.server.name,
                tool: &tool,
                agent,
                kind: Kind::Read,
                args,
                state: "running",
                ask_id: (job.len() == 36).then_some(job),
                chat_id: None,
                asked_by: (user.len() == 36).then_some(user),
            },
        )
        .await
        .map_err(e)?;
        let (state, said) = match call_added(db, co, &o.server, &tool, args, only_reads).await {
            Ok(r) if !r.is_error => ("done", r.text),
            Ok(r) => ("failed", r.text),
            Err(mcp::CallErr { why, .. }) => ("failed", why),
        };
        let (ok, err) = if state == "done" {
            (Some(said.as_str()), None)
        } else {
            (None, Some(mcp::cut(&said, 300)))
        };
        store::finish_call(db, co, &call, state, ok, err.as_deref(), None)
            .await
            .map_err(e)?;
        if state == "done" { Ok(said) } else { Err(said) }
    }
    .await;
    match ran {
        Ok(said) => {
            Used::Got(json!({ "from": format!("{} › {tool}", o.server.name), "result": said }))
        }
        Err(why) => Used::Failed(format!("{} › {tool} didn't work: {why}", o.server.name)),
    }
}

/// The yes to a change proposed in a chat run: logged as the person's own call, then run as any added tool's is
/// (`run_call`: still there, still on for this agent, once only). What didn't run is an error, never "done".
async fn run_approved(cx: &Cx<'_>, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let (id, tool, agent) = (sv(g(b, "toolId")), sv(g(b, "tool")), sv(g(b, "agent")));
    let a = store::get(db, co, &id)
        .await?
        .ok_or_else(|| bad(cx.tr("That tool is gone", &[])))?;
    let call = store::log_call(
        db,
        co,
        &store::NewCall {
            tool_id: &id,
            server_name: &a.name,
            tool: &tool,
            agent: &agent,
            kind: Kind::Change,
            args: g(b, "args"),
            state: "asked",
            ask_id: None,
            chat_id: None,
            asked_by: cx.user_id(),
        },
    )
    .await?;
    let out = run_call(cx, &call).await?;
    match out["failed"].as_str() {
        Some(why) => Err(bad(why)),
        None => Ok(json!({ "ok": true, "said": out["result"] })),
    }
}

// ---- in chat, on an API key ----------------------------------------------------------------------------------------

/// What a chat turn with added tools came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    /// A read tool ran (or failed): the answer to show.
    Answer(String),
    /// A change: logged as asked, waiting for a yes.
    Asked {
        call_id: String,
        title: String,
        line: String,
        text: String,
    },
}

/// Where the chat turn is.
pub struct TurnAt<'a> {
    pub db: &'a gtm_db::PgPool,
    pub company: &'a str,
    pub agent: &'a str,
    pub agent_name: &'a str,
    pub ask: &'a str,
    pub user: Option<&'a str>,
    /// The chief.ask job, or the team chat message, the answer goes in.
    pub ask_id: Option<&'a str>,
    /// Set for a team chat.
    pub chat_id: Option<&'a str>,
}

/// The first {...} in an AI reply.
fn json_in(s: &str) -> Option<Value> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    (end > start)
        .then(|| serde_json::from_str(&s[start..=end]).ok())
        .flatten()
}

fn args_line(args: &Value) -> String {
    let parts: Vec<String> = args
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            format!(
                "{k}: {}",
                v.as_str().map_or_else(|| v.to_string(), str::to_owned)
            )
        })
        .collect();
    mcp::cut(&parts.join(" · "), 240)
}

/// Offer the agent the tools switched on for it: None when it has none or none fits (the chat answers as before).
/// `decide(system, prompt)` is the company AI.
pub async fn chat_turn<F, Fut>(t: &TurnAt<'_>, decide: F) -> Result<Option<Turn>, String>
where
    F: Fn(String, String) -> Fut,
    Fut: Future<Output = Result<String, String>>,
{
    let tools = store::for_agent(t.db, t.company, t.agent)
        .await
        .map_err(|e| e.to_string())?;
    if tools.is_empty() {
        return Ok(None);
    }
    let tools: Vec<_> = tools.into_iter().take(60).collect();
    let mut list = String::new();
    for (i, (a, tool)) in tools.iter().enumerate() {
        let schema = mcp::cut(&tool["schema"].to_string(), 600);
        list.push_str(&format!(
            "T{}: {} › {} ({}) {}\n   inputs: {schema}\n",
            i + 1,
            a.name,
            tool["name"].as_str().unwrap_or(""),
            tool["kind"].as_str().unwrap_or("change"),
            mcp::cut(tool["description"].as_str().unwrap_or(""), 300),
        ));
    }
    let system = format!(
        "You are the {} agent of a B2B marketing team. The team added these tools for you:\n{list}\nIf one of them helps \
         answer or do what the person asks, reply with only JSON {{\"use\": \"T<number>\", \"args\": {{the tool's inputs}}}}. \
         If none helps, reply with only {{\"use\": null}}. A change tool asks the person before it runs.",
        t.agent_name
    );
    let picked = decide(system, t.ask.to_owned()).await?;
    let Some(p) = json_in(&picked) else {
        return Ok(None);
    };
    let Some(n) = p["use"]
        .as_str()
        .and_then(|u| u.trim_start_matches(['T', 't']).parse::<usize>().ok())
    else {
        return Ok(None);
    };
    let Some((a, tool)) = n.checked_sub(1).and_then(|i| tools.get(i)) else {
        return Ok(None);
    };
    let mut tool_name = tool["name"].as_str().unwrap_or("").to_owned();
    let mut kind = Kind::parse(tool["kind"].as_str().unwrap_or("")).unwrap_or(Kind::Change);
    let args = if p["args"].is_object() {
        p["args"].clone()
    } else {
        json!({})
    };
    let (mut args, mut only_reads) = (args, false);
    if is_action(a, &tool_name) {
        (tool_name, args, kind, only_reads) = real_action(t.db, t.company, a, kind, &args).await?;
    }
    let log = |state: &'static str| store::NewCall {
        tool_id: &a.id,
        server_name: &a.name,
        tool: &tool_name,
        agent: t.agent,
        kind,
        args: &args,
        state,
        ask_id: t.ask_id,
        chat_id: t.chat_id,
        asked_by: t.user,
    };
    let e = |x: sqlx::Error| x.to_string();
    if kind == Kind::Change {
        let call_id = store::log_call(t.db, t.company, &log("asked"))
            .await
            .map_err(e)?;
        super::runs::replace_older_call(t.db, t.company, &call_id).await;
        return Ok(Some(Turn::Asked {
            call_id,
            title: format!("Run {tool_name} in {}", a.name),
            line: args_line(&args),
            text: format!(
                "I can do that with {} › {tool_name}. It changes something there, so it needs your yes.",
                a.name
            ),
        }));
    }
    let call_id = store::log_call(t.db, t.company, &log("running"))
        .await
        .map_err(e)?;
    let out = call_added(t.db, t.company, a, &tool_name, &args, only_reads).await;
    let used = format!("Used {} › {tool_name}", a.name);
    match out {
        Ok(o) if !o.is_error => {
            store::finish_call(t.db, t.company, &call_id, "done", Some(&o.text), None, None)
                .await
                .map_err(e)?;
            let system = format!(
                "You are the {} agent of a B2B marketing team. Answer the person's ask from what the tool gave back, \
                 as fully as they need, in plain words. Never make up what it doesn't show.",
                t.agent_name
            );
            let prompt = format!(
                "Ask: {}\n\nWhat {} › {tool_name} gave back:\n{}",
                t.ask,
                a.name,
                mcp::cut(&o.text, 12_000)
            );
            let answer = decide(system, prompt).await?;
            Ok(Some(Turn::Answer(format!("{}\n\n{used}", answer.trim()))))
        }
        Ok(o) => {
            let why = mcp::cut(&o.text, 300);
            store::finish_call(t.db, t.company, &call_id, "failed", None, Some(&why), None)
                .await
                .map_err(e)?;
            Ok(Some(Turn::Answer(format!(
                "I tried {} › {tool_name}, but it said: {why}",
                a.name
            ))))
        }
        Err(mcp::CallErr { why, .. }) => {
            store::finish_call(t.db, t.company, &call_id, "failed", None, Some(&why), None)
                .await
                .map_err(e)?;
            Ok(Some(Turn::Answer(format!(
                "I tried {} › {tool_name}, but it didn't work: {why}",
                a.name
            ))))
        }
    }
}

/// After a decision: the chat's answer gets the outcome, and the per-agent chat's card its state.
async fn tell_chat(
    db: &gtm_db::PgPool,
    co: &str,
    call: &Value,
    state: &str,
    line: &str,
) -> Result<(), sqlx::Error> {
    let (ask_id, chat_id) = (call["askId"].as_str(), call["chatId"].as_str());
    match (ask_id, chat_id) {
        (Some(msg), Some(chat)) => {
            sqlx::query("update chat_messages set text = text || $4 where company_id = $1::uuid and chat_id = $2 and id = $3")
                .bind(co)
                .bind(chat)
                .bind(msg)
                .bind(format!("\n\n{line}"))
                .execute(db)
                .await?;
        }
        (Some(job), None) => {
            sqlx::query(
                "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(progress->>'text', '') || $3),
                   '{approve,state}', to_jsonb($4::text)) where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask'",
            )
            .bind(co)
            .bind(job)
            .bind(format!("\n\n{line}"))
            .bind(state)
            .execute(db)
            .await?;
            // A plan step waiting on this card moves on, or stops, with it.
            super::goal::finished(db, job).await;
        }
        _ => {}
    }
    Ok(())
}

/// A change made through a tool the team added.
pub const TOOL_KIND: &str = gtm_areas::sent::TOOL_KIND;

async fn run_call(cx: &Cx<'_>, call_id: &str) -> AR {
    let (db, co) = (cx.db(), cx.co());
    // A late yes: the tool is still there and on, and the plan still allows it, else the card says so.
    if let Some(why) = super::recheck::tool_before_yes(cx, call_id).await? {
        return Ok(json!({ "ok": true, "changed": why }));
    }
    // A plan step's card: only its current attempt, only while the plan runs and has limit left,
    // checked and claimed in ONE transaction that holds the plan's row: a Stop or a retry commits
    // before it (then this is refused) or after the claim (then the call is already running, as for built-in cards).
    // Nothing reaches the tool until the claim has committed.
    let asked: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "select ask_id, chat_id from added_tool_calls where company_id = $1::uuid and id::text = $2 and state = 'asked'",
    )
    .bind(co)
    .bind(call_id)
    .fetch_optional(db)
    .await?;
    let mut tx = db.begin().await?;
    if let Some((Some(job), None)) = &asked {
        match super::goal::approval_allowed_in(&mut tx, co, job, 0.0).await? {
            Ok(()) => {}
            Err(super::goal::Refused::Superseded) => {
                drop(tx);
                sqlx::query("update added_tool_calls set state = 'declined', error = 'No longer current', done_at = now() where company_id = $1::uuid and id::text = $2 and state = 'asked'")
                    .bind(co)
                    .bind(call_id)
                    .execute(db)
                    .await?;
                super::goal::supersede_answer(db, co, job).await;
                return Err(bad(cx.tr(
                    "No longer current: this step was started again, so this card won't run. Approve the newer one.",
                    &[],
                )));
            }
            Err(super::goal::Refused::Other(m)) => return Err(bad(m)),
        }
    }
    let claimed = store::claim_call_in(&mut tx, co, call_id, cx.user_id()).await?;
    let Some(call) = claimed else {
        drop(tx);
        return match store::call_state(db, co, call_id).await? {
            Some(s) if s == "expired" => Err(bad(
                cx.tr("Nobody answered in 30 days, so it didn't run", &[])
            )),
            Some(s) => Err(bad(cx.tr("Already decided: {state}", &[("state", &s)]))),
            None => Err(bad(cx.tr("Nothing to approve there", &[]))),
        };
    };
    tx.commit().await?;
    let tool = sv(&call["tool"]);
    let server = sv(&call["server"]);
    let added = match call["toolId"].as_str() {
        Some(t) => store::get(db, co, t).await?,
        None => None,
    };
    let Some(a) = added.filter(|a| {
        a.agents
            .iter()
            .any(|x| Some(x.as_str()) == call["agent"].as_str())
    }) else {
        let why = cx.tr("That tool was removed or switched off for this agent", &[]);
        store::finish_call(db, co, call_id, "failed", None, Some(&why), cx.user_id()).await?;
        tell_chat(db, co, &call, "failed", &why).await?;
        return Err(bad(why));
    };
    let t = store::transport(db, co, &a).await?;
    // Claimed by what it does there: the same tool with the same inputs can't go again while an earlier one may have run.
    let key = Key::new(
        co,
        TOOL_KIND,
        format!("{}:{tool}:{}", a.id, Key::content_revision(&call["args"])),
        call_id,
    );
    let mut went = false;
    let ran = effects::act(
        db,
        &key,
        &Who::approval(cx.user_id(), call_id),
        &format!("{server} › {tool}"),
        &call["args"],
        |_| {
            went = true;
            async {
                match mcp::call_tool(&t, &tool, &call["args"]).await {
                    Ok(o) if !o.is_error => Ok((None, json!({ "text": o.text }))),
                    Ok(o) => Err(Fail::Refused(format!("said: {}", mcp::cut(&o.text, 300)))),
                    Err(e) if e.unsure => Err(Fail::Uncertain(e.why)),
                    Err(e) => Err(Fail::Refused(format!("didn't work: {}", e.why))),
                }
            }
        },
    )
    .await?;
    let (state, line, out) = match &ran {
        Act::Did(_, v) | Act::Already(effects::Saved { result: v, .. }) => {
            let text = v["text"].as_str().unwrap_or("");
            store::finish_call(db, co, call_id, "done", Some(text), None, cx.user_id()).await?;
            let shown = mcp::cut(text, 600);
            (
                "done",
                format!("Done in {server} › {tool}: {shown}"),
                json!({ "ok": true, "result": shown }),
            )
        }
        Act::Uncertain(why) if went => {
            store::finish_call(db, co, call_id, "unknown", None, Some(why), cx.user_id()).await?;
            let said = cx.tr("It may have run there: {why} Check it first, then say what happened on the card in Work.", &[("why", why)]);
            (
                "unknown",
                format!("{server} › {tool}: {said}"),
                json!({ "ok": true, "unknown": true, "failed": said }),
            )
        }
        other => {
            let why = match other {
                Act::Refused(w) => w.clone(),
                // Not sent: the same call from before is still open.
                _ => cx.tr("Not run: the same call may already have run there. Check it first: Work has the card.", &[]),
            };
            store::finish_call(db, co, call_id, "failed", None, Some(&why), cx.user_id()).await?;
            (
                "failed",
                format!("{server} › {tool} {why}"),
                json!({ "ok": true, "failed": why }),
            )
        }
    };
    tell_chat(db, co, &call, state, &line).await?;
    Ok(out)
}

async fn decline_call(cx: &Cx<'_>, call_id: &str) -> AR {
    let (db, co) = (cx.db(), cx.co());
    // The call and its answer's card change in one commit; the minute sweep mends any older
    // mismatch from the call's own record (`runs::reconcile_outcomes`).
    let mut tx = db.begin().await?;
    let r: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "update added_tool_calls set state = 'declined', decided_by = $3::uuid, done_at = now()
          where company_id = $1::uuid and id::text = $2 and state = 'asked' returning ask_id, chat_id",
    )
    .bind(co)
    .bind(call_id)
    .bind(cx.user_id())
    .fetch_optional(&mut *tx)
    .await?;
    let Some((ask_id, chat_id)) = r else {
        return Err(bad(cx.tr("Nothing to approve there", &[])));
    };
    match (&ask_id, &chat_id) {
        (Some(msg), Some(chat)) => {
            sqlx::query("update chat_messages set text = text || $4 where company_id = $1::uuid and chat_id = $2 and id = $3")
                .bind(co)
                .bind(chat)
                .bind(msg)
                .bind("\n\nNot run.")
                .execute(&mut *tx)
                .await?;
        }
        (Some(job), None) => {
            sqlx::query(
                "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', coalesce(progress->>'text', '') || $3),
                   '{approve,state}', '\"declined\"') where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask'",
            )
            .bind(co)
            .bind(job)
            .bind("\n\nNot run.")
            .execute(&mut *tx)
            .await?;
        }
        _ => {}
    }
    tx.commit().await?;
    if let (Some(job), None) = (&ask_id, &chat_id) {
        // A plan step waiting on this card moves on with it.
        super::goal::finished(db, job).await;
    }
    Ok(json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_words() {
        assert_eq!(
            split_command("npx -y @acme/mcp --dir \"My Files\""),
            vec!["npx", "-y", "@acme/mcp", "--dir", "My Files"]
        );
        assert_eq!(
            split_command("  node  server.js "),
            vec!["node", "server.js"]
        );
        assert_eq!(
            json_in("Sure: {\"use\": \"T2\", \"args\": {}} ok").expect("json")["use"],
            "T2"
        );
    }
}

#[cfg(test)]
mod own_row_tests {
    /// Google Ads showed twice in the search: its own row, and again from the full list.
    #[test]
    fn a_tool_with_its_own_row_is_never_listed_twice() {
        let mut twice = vec![];
        for t in gtm_areas::b::frame_company::TOOL_CATALOG.iter() {
            let (id, name) = (
                t["id"].as_str().unwrap_or(""),
                t["tool"].as_str().unwrap_or(""),
            );
            if gtm_areas::b::frame_company::hidden(id) || name.is_empty() {
                continue;
            }
            let (rows, _, _) = gtm_connections::apps::known(name, "");
            for r in rows.iter().filter(|r| {
                r["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            }) {
                if super::own_row(r["key"].as_str(), r["slug"].as_str().unwrap_or("")).is_none() {
                    twice.push(name.to_owned());
                }
            }
        }
        assert!(twice.is_empty(), "listed twice: {twice:?}");
        assert_eq!(
            super::own_row(Some("google-ads"), "googleads"),
            Some("gads")
        );
    }
}
