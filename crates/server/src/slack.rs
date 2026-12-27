//! Chat with the agents in Slack (the app's `pipeline/slack/app.ts`). Each copy runs its own Slack
//! app: made from our manifest, its three codes pasted in Connections and kept with the company (the server's
//! SLACK_CLIENT_ID / SLACK_CLIENT_SECRET / SLACK_SIGNING_SECRET only when the company has none). A workspace installs
//! it once for one company; people are linked to company members (their Slack email matches, or they DM the app a code
//! from Connections); DMs and @mentions reach an agent (named first, else the channel's agent, else Chief of staff);
//! the answer comes back in the thread under the agent's name. An action the agent proposes waits for Allow or Deny.
//! Slack messages aren't stored (Slack's zero-copy rule): only ids.
//!
//! Slack's own web API goes through `call`, whose address tests point at a stand-in (`set_test_base`).
use gtm_areas::abm_linkedin::util::{abm_key_from_env, seal, unseal};
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_db::PgPool;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::Row;
use std::time::Duration;

pub const AGENTS: [(&str, &str); 9] = [
    ("chief", "Chief of staff"),
    ("search", "Search & AI answers"),
    ("abm", "ABM"),
    ("outbound", "Outbound"),
    ("linkedin", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("creatives", "Creatives"),
    ("pr", "PR & Media"),
    ("ads", "Ads"),
];
const ALIASES: [(&str, &str); 6] = [
    ("seo", "search"),
    ("ai answers", "search"),
    ("media", "pr"),
    ("chief of staff", "chief"),
    ("social", "linkedin"),
    ("ad", "ads"),
];
/// Bot scopes: hear mentions and DMs, reply (under the agent's name), find a person's email to link them.
pub const SCOPES: [&str; 10] = [
    "app_mentions:read",
    "chat:write",
    "chat:write.customize",
    "im:history",
    "im:read",
    "im:write",
    "users:read",
    "users:read.email",
    "channels:read",
    "groups:read",
];
const TOKEN: &str = "slack.bot_token";
const APP_ID: &str = "slack.app.client_id";
const APP_SECRET: &str = "slack.app.client_secret";
const APP_SIGNING: &str = "slack.app.signing_secret";

pub fn agent_name(k: &str) -> Option<&'static str> {
    AGENTS.iter().find(|(a, _)| *a == k).map(|(_, n)| *n)
}
pub fn agents_json() -> Value {
    Value::Object(
        AGENTS
            .iter()
            .map(|(k, n)| ((*k).to_owned(), json!(n)))
            .collect(),
    )
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

// ---- secrets kept with the company (the app's get/putClientSecret: sealed) ------------------------------------------

async fn secret(db: &PgPool, co: &str, name: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(db, co, name)
        .await
        .ok()
        .flatten()
}
async fn put_secret(db: &PgPool, co: &str, name: &str, v: Option<&str>) -> Result<(), String> {
    gtm_connections::keys::secrets::put(db, co, name, v)
        .await
        .map_err(|e| e.to_string())
}

pub struct App {
    pub id: String,
    pub secret: String,
    pub signing: String,
}
/// The server's own Slack app is complete (env).
pub fn slack_ready() -> bool {
    env("SLACK_CLIENT_ID").is_some()
        && env("SLACK_CLIENT_SECRET").is_some()
        && env("SLACK_SIGNING_SECRET").is_some()
}
/// The company's own app (its three codes), else the server's; None when neither is complete.
pub async fn app_for(db: &PgPool, co: &str) -> Option<App> {
    if let (Some(id), Some(secret), Some(signing)) = (
        self::secret(db, co, APP_ID).await,
        self::secret(db, co, APP_SECRET).await,
        self::secret(db, co, APP_SIGNING).await,
    ) {
        return Some(App {
            id,
            secret,
            signing,
        });
    }
    slack_ready().then(|| App {
        id: env("SLACK_CLIENT_ID").unwrap_or_default(),
        secret: env("SLACK_CLIENT_SECRET").unwrap_or_default(),
        signing: env("SLACK_SIGNING_SECRET").unwrap_or_default(),
    })
}
pub async fn ready_for(db: &PgPool, co: &str) -> bool {
    app_for(db, co).await.is_some()
}
pub async fn save_app(db: &PgPool, co: &str, b: &Value) -> Result<(), String> {
    let v = |k: &str| {
        b[k].as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if b[k].is_null() {
                    String::new()
                } else {
                    b[k].to_string()
                }
            })
            .trim()
            .to_owned()
    };
    let (id, secret, signing) = (v("clientId"), v("clientSecret"), v("signingSecret"));
    let id_ok = regex::Regex::new(r"^\d+\.\d+$").expect("re").is_match(&id);
    if !id_ok {
        return Err(
            "The Client ID looks like 1234567890.1234567890 (Basic Information in your Slack app)"
                .into(),
        );
    }
    if secret.chars().count() < 20 || signing.chars().count() < 20 {
        return Err("Paste the Client Secret and the Signing Secret from Basic Information".into());
    }
    put_secret(db, co, APP_ID, Some(&id)).await?;
    put_secret(db, co, APP_SECRET, Some(&secret)).await?;
    put_secret(db, co, APP_SIGNING, Some(&signing)).await
}

// ---- Slack's signature --------------------------------------------------------------------------------------------

/// Slack signs every request: v0=HMAC-SHA256(secret, "v0:<ts>:<body>"); a request older than 5 minutes is refused.
pub fn verified(body: &str, ts: Option<&str>, sig: Option<&str>, secret: &str, now_s: f64) -> bool {
    let (Some(ts), Some(sig)) = (ts, sig) else {
        return false;
    };
    let Ok(t) = ts.trim().parse::<f64>() else {
        return false;
    };
    if secret.is_empty() || (now_s - t).abs() > 300.0 {
        return false;
    }
    let Ok(mut m) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    m.update(format!("v0:{ts}:{body}").as_bytes());
    let want = format!(
        "v0={}",
        m.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    use subtle::ConstantTimeEq;
    want.len() == sig.len() && bool::from(want.as_bytes().ct_eq(sig.as_bytes()))
}
fn now_s() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64 / 1000.0
}
/// Every signing secret this server knows (env + each company's own app).
async fn signing_secrets(db: &PgPool) -> Vec<String> {
    let ids: Vec<String> =
        sqlx::query_scalar("select workspace_id::text from client_secrets where name = $1")
            .bind(APP_SIGNING)
            .fetch_all(db)
            .await
            .unwrap_or_default();
    let mut out: Vec<String> = env("SLACK_SIGNING_SECRET").into_iter().collect();
    for id in ids {
        if let Some(s) = secret(db, &id, APP_SIGNING).await {
            out.push(s);
        }
    }
    out
}
/// A request about one Slack workspace counts only when signed with the secret of the company that installed there,
/// or the server's own app. Only Slack's url_verification (no team yet) may match any company's secret.
pub async fn verified_for_team(
    db: &PgPool,
    body: &str,
    ts: Option<&str>,
    sig: Option<&str>,
    team: &str,
    url_verification: bool,
) -> bool {
    let now = now_s();
    if url_verification {
        return signing_secrets(db)
            .await
            .iter()
            .any(|s| verified(body, ts, sig, s, now));
    }
    if let Some(e) = env("SLACK_SIGNING_SECRET")
        && verified(body, ts, sig, &e, now)
    {
        return true;
    }
    if team.is_empty() {
        return false;
    }
    let co: Option<String> = sqlx::query_scalar("select company_id::text from slack_installs where team_id = $1 order by removed_at is null desc, installed_at desc limit 1")
        .bind(team).fetch_optional(db).await.ok().flatten();
    match co {
        Some(c) => match secret(db, &c, APP_SIGNING).await {
            Some(own) => verified(body, ts, sig, &own, now),
            None => false,
        },
        None => false,
    }
}

// ---- talking to Slack ---------------------------------------------------------------------------------------------

static TEST_BASE: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);
/// Tests point Slack's web API at a stand-in.
pub fn set_test_base(b: Option<&str>) {
    if let Ok(mut w) = TEST_BASE.write() {
        *w = b.map(str::to_owned);
    }
}
fn base() -> String {
    TEST_BASE
        .read()
        .ok()
        .and_then(|r| r.clone())
        .unwrap_or_else(|| "https://slack.com/api".into())
}
/// One Slack web API method with the bot token; Err("Slack <method>: <error>").
pub async fn call(token: &str, method: &str, body: &Value) -> Result<Value, String> {
    let r = gtm_providers::http()
        .post(format!("{}/{method}", base()))
        .bearer_auth(token)
        .header("content-type", "application/json; charset=utf-8")
        .body(body.to_string())
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| format!("Slack {method}: unreachable"))?;
    let st = r.status().as_u16();
    let j: Value = r
        .json()
        .await
        .unwrap_or_else(|_| json!({ "ok": false, "error": format!("http_{st}") }));
    if j["ok"] != true {
        return Err(format!(
            "Slack {method}: {}",
            j["error"].as_str().unwrap_or("failed")
        ));
    }
    Ok(j)
}
/// Did a failed call reach Slack? No answer, a server problem or an answer we couldn't read may have done it.
pub fn fail_of(why: String) -> gtm_db::effects::Fail {
    let unsure = [
        "unreachable",
        "http_2",
        "http_5",
        "http_408",
        "internal_error",
        "fatal_error",
    ];
    if unsure.iter().any(|w| why.contains(w)) {
        gtm_db::effects::Fail::Uncertain(why)
    } else {
        gtm_db::effects::Fail::Refused(why)
    }
}
pub async fn say(token: &str, body: Value) -> Result<Value, String> {
    call(token, "chat.postMessage", &body).await
}
/// Only that person sees it (a refusal, "already decided").
pub async fn whisper(token: &str, body: Value) -> Result<Value, String> {
    call(token, "chat.postEphemeral", &body).await
}
pub async fn update(token: &str, body: Value) -> Result<Value, String> {
    call(token, "chat.update", &body).await
}
pub fn app_link(path: &str) -> String {
    format!("{}{path}", gtm_areas::b::urls::app_url())
}
pub async fn token_for(db: &PgPool, co: &str) -> Option<String> {
    secret(db, co, TOKEN).await
}

// ---- install --------------------------------------------------------------------------------------------------------

/// Add to Slack: Slack's sign-in page, with a sealed state naming the company and who started it (10 minutes).
pub async fn install_url(db: &PgPool, co: &str, email: &str) -> Result<String, String> {
    let a = app_for(db, co).await.ok_or("Add your Slack app first")?;
    let x = chrono::Utc::now().timestamp_millis() + 600_000;
    let state = seal(
        &abm_key_from_env(),
        "slack-state",
        &json!({ "c": co, "e": email, "x": x }),
    )
    .map_err(|e| e.to_string())?;
    let mut u = url::Url::parse("https://slack.com/oauth/v2/authorize").expect("url");
    u.query_pairs_mut()
        .append_pair("client_id", &a.id)
        .append_pair("scope", &SCOPES.join(","))
        .append_pair(
            "redirect_uri",
            &format!("{}/api/slack/oauth", gtm_areas::b::urls::public_url()),
        )
        .append_pair("state", &state);
    Ok(u.to_string())
}
/// Slack sends them back with a code: swap it for the bot token, save the install.
pub async fn finish_install(
    db: &PgPool,
    code: &str,
    state: &str,
) -> Result<(String, String), String> {
    let s = unseal(&abm_key_from_env(), "slack-state", Some(state)).unwrap_or(Value::Null);
    let co = s["c"].as_str().unwrap_or("").to_owned();
    if co.is_empty()
        || s["x"].as_f64().unwrap_or(0.0) < chrono::Utc::now().timestamp_millis() as f64
    {
        return Err("That Slack sign-in took too long · try Add to Slack again".into());
    }
    let a = app_for(db, &co).await.ok_or("Add your Slack app first")?;
    let form = [
        ("code", code.to_owned()),
        ("client_id", a.id),
        ("client_secret", a.secret),
        (
            "redirect_uri",
            format!("{}/api/slack/oauth", gtm_areas::b::urls::public_url()),
        ),
    ];
    let body = form
        .iter()
        .map(|(k, v)| {
            format!(
                "{k}={}",
                url::form_urlencoded::byte_serialize(v.as_bytes()).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("&");
    let r: Value = gtm_providers::http()
        .post(format!("{}/oauth.v2.access", base()))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| "Slack said: unreachable".to_owned())?
        .json()
        .await
        .unwrap_or(Value::Null);
    if r["ok"] != true {
        return Err(format!(
            "Slack said: {}",
            r["error"].as_str().unwrap_or("no")
        ));
    }
    let team = r["team"]["id"].as_str().unwrap_or("").to_owned();
    let token = r["access_token"].as_str().unwrap_or("").to_owned();
    if team.is_empty() || token.is_empty() {
        return Err("Slack didn't send a workspace".into());
    }
    let other: Option<String> = sqlx::query_scalar(
        "select company_id::text from slack_installs where team_id = $1 and removed_at is null",
    )
    .bind(&team)
    .fetch_optional(db)
    .await
    .map_err(|e| e.to_string())?;
    if other.is_some_and(|o| o != co) {
        return Err("That Slack workspace is already connected to another company".into());
    }
    let team_name = r["team"]["name"].as_str().unwrap_or("").to_owned();
    sqlx::query("insert into slack_installs (team_id, company_id, team_name, bot_user_id, installed_by) values ($1, $2::uuid, $3, $4, $5)
        on conflict (team_id) do update set company_id = $2::uuid, team_name = $3, bot_user_id = $4, installed_by = $5, installed_at = now(), removed_at = null")
        .bind(&team).bind(&co).bind(&team_name).bind(r["bot_user_id"].as_str().unwrap_or("")).bind(s["e"].as_str().unwrap_or(""))
        .execute(db).await.map_err(|e| e.to_string())?;
    put_secret(db, &co, TOKEN, Some(&token)).await?;
    Ok((co, team_name))
}
pub async fn disconnect(db: &PgPool, co: &str) -> Result<(), String> {
    sqlx::query("update slack_installs set removed_at = now() where company_id = $1::uuid and removed_at is null")
        .bind(co)
        .execute(db)
        .await
        .map_err(|e| e.to_string())?;
    put_secret(db, co, TOKEN, None).await
}

// ---- what the app shows ---------------------------------------------------------------------------------------------

pub async fn view(db: &PgPool, co: &str, email: &str) -> Result<Value, sqlx::Error> {
    let i = sqlx::query("select team_id, team_name, installed_by, post_channel, post_channel_name from slack_installs where company_id = $1::uuid and removed_at is null")
        .bind(co).fetch_optional(db).await?;
    let Some(i) = i else {
        return Ok(json!({ "ready": ready_for(db, co).await, "connected": false }));
    };
    let team: String = i.get("team_id");
    let channels: Vec<Value> = sqlx::query_scalar("select json_build_object('channel_id', channel_id, 'name', name, 'agent', agent) from slack_channels where team_id = $1 order by name")
        .bind(&team).fetch_all(db).await?;
    let linked: Vec<String> =
        sqlx::query_scalar("select email from slack_people where team_id = $1")
            .bind(&team)
            .fetch_all(db)
            .await?;
    let post = i
        .get::<Option<String>, _>("post_channel")
        .map(|id| json!({ "id": id, "name": i.get::<Option<String>, _>("post_channel_name").unwrap_or_default() }));
    let postable: Vec<Value> = member_channels(db, co)
        .await
        .into_iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    Ok(json!({
        "ready": true, "connected": true, "team": i.get::<String, _>("team_name"), "by": i.get::<Option<String>, _>("installed_by"),
        "channels": channels, "linked": linked.len(), "me": linked.iter().any(|e| *e == email.to_lowercase()), "agents": agents_json(),
        "post": post, "postable": postable,
    }))
}
pub async fn set_channel_agent(
    db: &PgPool,
    co: &str,
    channel: &str,
    agent: &str,
) -> Result<(), String> {
    if agent_name(agent).is_none() {
        return Err("No such agent".into());
    }
    sqlx::query("update slack_channels set agent = $3, updated_at = now() where company_id = $1::uuid and channel_id = $2")
        .bind(co).bind(channel).bind(agent).execute(db).await.map_err(|e| e.to_string())?;
    Ok(())
}
/// Link my Slack: a 6-letter code, good for 10 minutes, sent to the app in a DM ("link K7Q2ZP").
pub async fn link_code(db: &PgPool, co: &str, email: &str) -> Result<String, String> {
    const ABC: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).map_err(|e| e.to_string())?;
    let code: String = b.iter().map(|x| ABC[(*x as usize) % 32] as char).collect();
    let email = email.to_lowercase();
    sqlx::query("delete from slack_link_codes where expires_at < now() or (company_id = $1::uuid and email = $2)")
        .bind(co).bind(&email).execute(db).await.map_err(|e| e.to_string())?;
    sqlx::query("insert into slack_link_codes (code, company_id, email, expires_at) values ($1, $2::uuid, $3, now() + interval '10 minutes')")
        .bind(&code).bind(co).bind(&email).execute(db).await.map_err(|e| e.to_string())?;
    Ok(code)
}

// ---- events in ------------------------------------------------------------------------------------------------------

/// Slack's Events API: the URL check (Some(challenge)), then mentions and DMs (never the bot's own messages), each
/// event id once, queued as slack.reply for the company that installed there.
pub async fn on_event(db: &PgPool, p: &Value) -> Result<Option<String>, String> {
    if p["type"] == "url_verification" {
        return Ok(Some(match &p["challenge"] {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            v => v.to_string(),
        }));
    }
    if p["type"] != "event_callback" {
        return Ok(None);
    }
    let id = p["event_id"].as_str().unwrap_or("");
    if !id.is_empty() {
        let fresh: Option<String> = sqlx::query_scalar("insert into slack_events (event_id) values ($1) on conflict do nothing returning event_id")
            .bind(id).fetch_optional(db).await.map_err(|e| e.to_string())?;
        if fresh.is_none() {
            return Ok(None);
        }
    }
    let e = &p["event"];
    let team = p["team_id"]
        .as_str()
        .or(e["team"].as_str())
        .unwrap_or("")
        .to_owned();
    let t = e["type"].as_str().unwrap_or("");
    if t == "app_uninstalled" || t == "tokens_revoked" {
        sqlx::query("update slack_installs set removed_at = now() where team_id = $1")
            .bind(&team)
            .execute(db)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(None);
    }
    let im = t == "message" && e["channel_type"] == "im";
    if !(t == "app_mention" || im) || !e["bot_id"].is_null() || !e["subtype"].is_null() {
        return Ok(None);
    }
    let co: Option<String> = sqlx::query_scalar(
        "select company_id::text from slack_installs where team_id = $1 and removed_at is null",
    )
    .bind(&team)
    .fetch_optional(db)
    .await
    .map_err(|e| e.to_string())?;
    let Some(co) = co else { return Ok(None) };
    let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let mut m = json!({ "team": team, "channel": s(&e["channel"]), "ts": s(&e["ts"]), "user": s(&e["user"]), "text": s(&e["text"]), "im": im });
    if let Some(th) = e["thread_ts"].as_str() {
        m["thread"] = json!(th);
    }
    enqueue(
        db,
        &co,
        "slack.reply",
        &m,
        Opts {
            why: Some("asked"),
            many: true,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(None)
}

/// A company member: email, user id, name, the app's role word.
pub struct Who {
    pub email: String,
    pub user_id: Option<String>,
    pub name: String,
    pub role: String,
}
/// Which member a Slack person is: linked before, or their Slack email is a member's (then linked now).
pub async fn member_for(
    db: &PgPool,
    co: &str,
    team: &str,
    slack_user: &str,
    token: &str,
) -> Option<Who> {
    let people = gtm_areas::b::budgets::people_of(db, co).await;
    let mut email: Option<String> =
        sqlx::query_scalar("select email from slack_people where team_id = $1 and slack_user = $2")
            .bind(team)
            .bind(slack_user)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    if email.is_none() {
        let u = call(token, "users.info", &json!({ "user": slack_user }))
            .await
            .ok();
        let e = u
            .as_ref()
            .and_then(|u| u["user"]["profile"]["email"].as_str())
            .unwrap_or("")
            .to_lowercase();
        if !e.is_empty() && people.iter().any(|p| p.0 == e) {
            let _ = sqlx::query("insert into slack_people (team_id, slack_user, company_id, email, linked_by) values ($1, $2, $3::uuid, $4, 'email') on conflict do nothing")
                .bind(team).bind(slack_user).bind(co).bind(&e).execute(db).await;
            email = Some(e);
        }
    }
    let email = email?.to_lowercase();
    let (e, name, role) = people.into_iter().find(|p| p.0 == email)?;
    let user_id: Option<String> = sqlx::query_scalar(
        "select id::text from users where lower(email) = $1 union all select user_id::text from members where lower(email) = $1 and workspace_id = $2::uuid and user_id is not null limit 1",
    )
    .bind(&e)
    .bind(co)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    Some(Who {
        email: e,
        user_id,
        name,
        role,
    })
}

/// The agent a message is for: named first ("search: …", "ABM, …"), else the channel's, else Chief of staff.
pub fn pick_agent(text: &str, channel_agent: Option<&str>) -> (String, String) {
    let clean = regex::Regex::new(r"<@[A-Z0-9]+>")
        .expect("re")
        .replace_all(text, "")
        .trim()
        .to_owned();
    let re = regex::RegexBuilder::new(
        r"^([a-z&]+(?: (?:of staff|ai answers|& ai answers))?)\s*[:,-]?\s+(.*)$",
    )
    .case_insensitive(true)
    .dot_matches_new_line(true)
    .build()
    .expect("re");
    if let Some(m) = re.captures(&clean) {
        let w = m[1].to_lowercase();
        let key = agent_name(&w)
            .map(|_| w.clone())
            .or_else(|| {
                ALIASES
                    .iter()
                    .find(|(a, _)| *a == w)
                    .map(|(_, k)| (*k).to_owned())
            })
            .or_else(|| {
                AGENTS
                    .iter()
                    .find(|(_, n)| n.to_lowercase() == w)
                    .map(|(k, _)| (*k).to_owned())
            });
        let ask = m[2].trim();
        if let Some(k) = key
            && !ask.is_empty()
        {
            return (k, ask.to_owned());
        }
    }
    let agent = channel_agent
        .filter(|a| agent_name(a).is_some())
        .unwrap_or("chief");
    (agent.to_owned(), clean)
}

/// A DM "link K7Q2ZP": links this Slack person to the member who made the code. None when it isn't a link message;
/// Some(None) when the code didn't work; Some(Some(email)) when linked.
pub async fn try_link(
    db: &PgPool,
    co: &str,
    team: &str,
    slack_user: &str,
    text: &str,
) -> Option<Option<String>> {
    let re = regex::RegexBuilder::new(r"^link\s+([A-Z0-9]{6})$")
        .case_insensitive(true)
        .build()
        .expect("re");
    let code = re.captures(text.trim())?[1].to_uppercase();
    let email: Option<String> = sqlx::query_scalar("delete from slack_link_codes where code = $1 and company_id = $2::uuid and expires_at > now() returning email")
        .bind(&code).bind(co).fetch_optional(db).await.ok().flatten();
    let Some(email) = email else {
        return Some(None);
    };
    let _ = sqlx::query("insert into slack_people (team_id, slack_user, company_id, email, linked_by) values ($1, $2, $3::uuid, $4, 'code')
        on conflict (team_id, slack_user) do update set email = $4, linked_by = 'code', linked_at = now()")
        .bind(team).bind(slack_user).bind(co).bind(&email).execute(db).await;
    Some(Some(email))
}

// ---- posting --------------------------------------------------------------------------------------------------------

/// Channels the app is in, for the "Post to" picker (Slack: the bot must be invited first).
pub async fn member_channels(db: &PgPool, co: &str) -> Vec<(String, String)> {
    let Some(token) = token_for(db, co).await else {
        return vec![];
    };
    let r = call(
        &token,
        "conversations.list",
        &json!({ "types": "public_channel,private_channel", "exclude_archived": true, "limit": 200 }),
    )
    .await
    .unwrap_or(Value::Null);
    r["channels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["is_member"] == true)
        .map(|c| {
            (
                c["id"].as_str().unwrap_or("").to_owned(),
                c["name"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect()
}
pub async fn set_post_channel(db: &PgPool, co: &str, channel: Option<&str>) -> Result<(), String> {
    let name = match channel {
        Some(c) => Some(
            member_channels(db, co)
                .await
                .into_iter()
                .find(|x| x.0 == c)
                .map(|x| x.1)
                .ok_or("Invite the app to that channel first (/invite @GTM Engineers)")?,
        ),
        None => None,
    };
    sqlx::query("update slack_installs set post_channel = $2, post_channel_name = $3 where company_id = $1::uuid and removed_at is null")
        .bind(co).bind(channel).bind(name).execute(db).await.map_err(|e| e.to_string())?;
    Ok(())
}
/// The brief, the weekly review: to the company's post channel, under the agent's name. Nothing when it has none.
/// Once per `once` ("brief:2026-12-27"): a job run again never posts it again.
pub async fn share(
    db: &PgPool,
    co: &str,
    once: &str,
    agent: &str,
    text: &str,
    path: Option<&str>,
) -> Result<Option<Value>, String> {
    let ch: Option<Option<String>> = sqlx::query_scalar(
        "select post_channel from slack_installs where company_id = $1::uuid and removed_at is null",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .map_err(|e| e.to_string())?;
    let Some(ch) = ch.flatten() else {
        return Ok(None);
    };
    let Some(token) = token_for(db, co).await else {
        return Ok(None);
    };
    let name = agent_name(agent).unwrap_or("Chief of staff");
    let body = json!({ "channel": ch, "username": name, "text": text, "blocks": [
        { "type": "section", "text": { "type": "mrkdwn", "text": gtm_areas::toolkit::js::slice(text, 2900) } },
        { "type": "actions", "elements": [{ "type": "button", "action_id": "open", "text": { "type": "plain_text", "text": "Open in app" }, "url": app_link(path.unwrap_or("/agent")) }] }] });
    use gtm_db::effects::{self, Act, Key, Who as By};
    let what = format!("Post in Slack: {}", text.lines().next().unwrap_or(""));
    let act = effects::act(
        db,
        &Key::new(co, "slack.share", once, "1"),
        &By::rule("slack.connected"),
        &what,
        &body,
        |_| async {
            let v = say(&token, body.clone()).await.map_err(fail_of)?;
            Ok((v["ts"].as_str().map(str::to_owned), v))
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    match &act {
        Act::Refused(w) => Err(w.clone()),
        a => Ok(a.out().map(|(_, v)| v.clone())),
    }
}
/// Does this company have Slack (so a new Work item is worth a job)?
pub async fn has_slack(db: &PgPool, co: &str) -> bool {
    sqlx::query_scalar::<_, i32>(
        "select 1 from slack_installs where company_id = $1::uuid and removed_at is null",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .is_some()
}
/// A Work item to Slack (slack.need when it's new, slack.needDone when it's handled and was posted). Slack is extra:
/// a failure here never stops Work.
pub async fn to_slack(db: &PgPool, co: &str, kind: &str, need_id: &str) {
    if !has_slack(db, co).await {
        return;
    }
    if kind == "slack.needDone" {
        let posted: Option<i32> = sqlx::query_scalar(
            "select 1 from slack_need_posts where company_id = $1::uuid and need_id = $2",
        )
        .bind(co)
        .bind(need_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        if posted.is_none() {
            return;
        }
    }
    let _ = enqueue(
        db,
        co,
        kind,
        &json!({ "needId": need_id }),
        Opts {
            why: Some("asked"),
            many: true,
            ..Default::default()
        },
    )
    .await;
}

pub fn ask_blocks(id: &str, did: &str, need: &str) -> Value {
    json!([
        { "type": "section", "text": { "type": "mrkdwn", "text": format!("I can do that: *{did}*.{}", if need == "owner" { " An owner has to allow it." } else { "" }) } },
        { "type": "actions", "elements": [
            { "type": "button", "action_id": "allow", "style": "primary", "text": { "type": "plain_text", "text": "Allow" }, "value": id },
            { "type": "button", "action_id": "deny", "text": { "type": "plain_text", "text": "Deny" }, "value": id },
            { "type": "button", "action_id": "open", "text": { "type": "plain_text", "text": "Edit in app" }, "url": app_link("/agent") },
        ] },
    ])
}
