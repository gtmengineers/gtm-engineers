//! The customer's own sending tool (Node `outbound/sender/`). We never send: Instantly (or Smartlead) sends and warms
//! up, on the customer's account. Which tool a workspace uses, connecting it with the customer's own API key, the
//! webhook token, and one `Sender` per tool so a change in their API stays in one file. Mock mode (`PROVIDER_MODE=mock`)
//! is a made-up Instantly: any key connects and nothing leaves the machine.
//!
//! Outside addresses and the mock switch come from [`Out`], read from the environment; tests set one per workspace
//! with [`set_out`] (the workspace forbids `unsafe`, so they can't set the environment, and a process-wide switch
//! would leak into other tests).

pub mod events;
pub mod instantly;
pub mod mock;

use super::{Error, Result, say};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// Outside addresses, the mock switches and the company's AI for this part of Outbound.
#[derive(Clone)]
pub struct Out {
    /// The made-up sending tool and plain-rule judgments (Node `isMock()`).
    pub mock: bool,
    /// Judgments (reply intent, soft/hard asks) through the data gateway; off → plain rules.
    pub live_judge: bool,
    /// `WRITER=mock`: the stand-in writer.
    pub writer_mock: bool,
    /// The company's AI (AI_API_KEY / AI_MODEL / AI_BASE_URL).
    pub ai: gtm_ai::Config,
    pub instantly_base: String,
    pub smartlead_base: String,
    /// Our own address (`APP_URL`), for the webhook URL.
    pub app_url: String,
    /// Composio, for Slack alerts and the CRM on the company's connections.
    pub composio_base: String,
    /// The customer's own tools (HeyReach, lemlist, Attio, Luma, Mixmax, Apify).
    pub own: HashMap<&'static str, String>,
    /// Wait before retrying a 429 (Instantly), in ms; tests make it short.
    pub retry_ms: u64,
    /// Public DNS and the redirect check for domain health; tests switch it off.
    pub live_dns: bool,
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

impl Out {
    pub fn from_env() -> Self {
        let mock = super::is_mock();
        let mut ai = gtm_ai::Config::from_lookup(env);
        ai.mock = false;
        let own = [
            (
                "heyreach",
                "OWN_HEYREACH_URL",
                "https://api.heyreach.io/api/public",
            ),
            ("lemlist", "OWN_LEMLIST_URL", "https://api.lemlist.com/api"),
            ("attio", "OWN_ATTIO_URL", "https://api.attio.com/v2"),
            ("luma", "OWN_LUMA_URL", "https://public-api.luma.com/v1"),
            ("mixmax", "OWN_MIXMAX_URL", "https://api.mixmax.com/v1"),
            ("apify", "OWN_APIFY_URL", "https://api.apify.com/v2"),
        ]
        .into_iter()
        .map(|(k, e, d)| (k, env(e).unwrap_or_else(|| d.into())))
        .collect();
        Self {
            mock,
            live_judge: !mock,
            writer_mock: super::writer_mock(),
            ai,
            instantly_base: env("INSTANTLY_BASE_URL")
                .unwrap_or_else(|| "https://api.instantly.ai/api/v2".into()),
            smartlead_base: env("SMARTLEAD_BASE_URL")
                .unwrap_or_else(|| "https://server.smartlead.ai/api/v1".into())
                .trim_end_matches('/')
                .to_owned(),
            app_url: env("APP_URL")
                .or_else(|| env("NEXT_PUBLIC_APP_URL"))
                .unwrap_or_else(|| "http://localhost:3300".into())
                .trim_end_matches('/')
                .to_owned(),
            composio_base: gtm_connections::composio::Client::base_from_env(),
            own,
            retry_ms: 1500,
            live_dns: true,
        }
    }
    /// A fake world for tests: every outside address at `base`, nothing live.
    pub fn fake(base: &str) -> Self {
        let mut o = Self::from_env();
        o.mock = false;
        o.live_judge = false;
        o.writer_mock = false;
        o.ai = gtm_ai::Config::default();
        o.instantly_base = format!("{base}/instantly");
        o.smartlead_base = format!("{base}/smartlead");
        o.app_url = "http://localhost:3300".into();
        o.composio_base = format!("{base}/composio");
        for (k, v) in o.own.iter_mut() {
            *v = format!("{base}/{k}");
        }
        o.retry_ms = 5;
        o.live_dns = false;
        o
    }
    /// What this workspace uses: a test's own world, else the environment.
    pub fn for_ws(ws: &str) -> Self {
        OVERRIDES
            .lock()
            .ok()
            .and_then(|m| m.get(ws).cloned())
            .unwrap_or_else(Self::from_env)
    }
    pub fn ai_client(&self) -> Result<gtm_ai::Client> {
        Ok(gtm_ai::Client::new(self.ai.clone())?)
    }
}

static OVERRIDES: LazyLock<Mutex<HashMap<String, Out>>> = LazyLock::new(Default::default);
/// Tests: this workspace's outside world.
#[doc(hidden)]
pub fn set_out(ws: &str, o: Out) {
    if let Ok(mut m) = OVERRIDES.lock() {
        m.insert(ws.to_owned(), o);
    }
}

pub const SENDER_NAME: [(&str, &str); 2] = [("instantly", "Instantly"), ("smartlead", "Smartlead")];
pub fn sender_name(app: &str) -> &'static str {
    if app == "smartlead" {
        "Smartlead"
    } else {
        "Instantly"
    }
}
fn key_name(app: &str) -> &'static str {
    if app == "smartlead" {
        "SMARTLEAD_API_KEY"
    } else {
        "INSTANTLY_API_KEY"
    }
}
const HOOK: &str = "SENDER_WEBHOOK_TOKEN";

/// A saved key, opened (sealed secrets v2; plain rows from before are sealed the first time they're read).
pub(crate) async fn secret(db: &PgPool, ws: &str, name: &str) -> Result<Option<String>> {
    Ok(gtm_connections::keys::secrets::get(db, ws, name).await?)
}
/// Saved sealed; the webhook token also keeps its hash, which incoming events are matched on.
async fn save_secret(db: &PgPool, ws: &str, name: &str, value: &str) -> Result<()> {
    if name == HOOK {
        gtm_connections::keys::tokens::put(db, ws, name, value).await?;
    } else {
        gtm_connections::keys::secrets::put(db, ws, name, Some(value)).await?;
    }
    Ok(())
}

/// One mailbox in the tool.
#[derive(Debug, Clone, PartialEq)]
pub struct Mailbox {
    pub email: String,
    pub status: String,
    pub warmup: String,
    pub daily_limit: Option<f64>,
}
impl Mailbox {
    pub fn json(&self) -> Value {
        json!({ "email": self.email, "status": self.status, "warmup": self.warmup, "dailyLimit": self.daily_limit.map(super::n) })
    }
}

/// One person going into a campaign; each person's own words travel as custom variables.
#[derive(Debug, Clone, Default)]
pub struct SenderLead {
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub company_name: Option<String>,
    pub website: Option<String>,
    pub job_title: Option<String>,
    pub personalization: Option<String>,
    pub custom: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct PushResult {
    pub added: usize,
    /// blocklist, already, invalid, duplicate
    pub skipped: [usize; 4],
    pub ids: HashMap<String, String>,
}

/// Our default campaign settings, each changeable.
#[derive(Debug, Clone, Default)]
pub struct CampaignSpec {
    pub name: String,
    pub mailboxes: Vec<String>,
    pub timezone: String,
    pub hours: Option<(String, String)>,
    pub days: Option<Vec<i64>>,
    pub start_date: Option<String>,
    pub steps: Option<Vec<(String, String, i64)>>,
    pub daily_limit: Option<i64>,
    pub unsubscribe_header: bool,
}
impl CampaignSpec {
    /// As Node stores it in `outbound_campaigns.settings` (the spec object).
    pub fn json(&self) -> Value {
        json!({ "name": self.name, "mailboxes": self.mailboxes, "timezone": self.timezone, "unsubscribeHeader": self.unsubscribe_header })
    }
}

/// One event the tool reported, already in our words.
#[derive(Debug, Clone, PartialEq)]
pub struct SenderEvent {
    pub external_id: Option<String>,
    pub kind: String,
    pub campaign_id: Option<String>,
    pub email: Option<String>,
    pub mailbox: Option<String>,
    pub step: Option<f64>,
    pub variant: Option<f64>,
    pub at: String,
    pub payload: Value,
}

/// One email a prospect sent back.
#[derive(Debug, Clone, Default)]
pub struct ReceivedEmail {
    pub id: String,
    pub thread_id: Option<String>,
    pub mailbox: String,
    pub from: String,
    pub subject: String,
    pub text: String,
    pub campaign_id: Option<String>,
    pub at: String,
    pub auto_reply: bool,
    pub interest: Option<Value>,
}

/// One answer in the same thread.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub reply_to: String,
    pub mailbox: String,
    pub subject: String,
    pub text: String,
    pub cc: Vec<String>,
    pub to: Vec<String>,
}

/// A lead found by email.
#[derive(Debug, Clone)]
pub struct FoundLead {
    pub id: String,
    pub status: Option<String>,
    pub campaign: Option<String>,
}

/// The tool for a workspace: Instantly on the customer's key, or the made-up one.
#[derive(Clone)]
pub enum Sender {
    Mock(String),
    Instantly(instantly::Instantly),
}

impl Sender {
    pub fn app(&self) -> &'static str {
        "instantly"
    }
    pub async fn check(&self) -> Result<(String, usize, usize)> {
        match self {
            Sender::Mock(ws) => Ok(mock::check(ws)),
            Sender::Instantly(i) => i.check().await,
        }
    }
    pub async fn mailboxes(&self) -> Result<Vec<Mailbox>> {
        match self {
            Sender::Mock(ws) => Ok(mock::mailboxes(ws)),
            Sender::Instantly(i) => i.mailboxes().await,
        }
    }
    /// `{id, name, status, active}` each.
    pub async fn campaigns(&self) -> Result<Vec<Value>> {
        match self {
            Sender::Mock(ws) => Ok(mock::campaigns(ws)),
            Sender::Instantly(i) => i.campaigns().await,
        }
    }
    pub async fn create_campaign(&self, spec: &CampaignSpec) -> Result<(String, String)> {
        match self {
            Sender::Mock(ws) => Ok(mock::create_campaign(ws, &spec.name)),
            Sender::Instantly(i) => i.create_campaign(spec).await,
        }
    }
    pub async fn add_leads(&self, campaign: &str, leads: &[SenderLead]) -> Result<PushResult> {
        match self {
            Sender::Mock(ws) => Ok(mock::add_leads(ws, leads)),
            Sender::Instantly(i) => i.add_leads(campaign, leads).await,
        }
    }
    pub async fn start(&self, id: &str) -> Result<()> {
        match self {
            Sender::Mock(ws) => {
                mock::set_active(ws, id, true);
                Ok(())
            }
            Sender::Instantly(i) => {
                i.post_empty(&format!("/campaigns/{}/activate", enc(id)))
                    .await
            }
        }
    }
    pub async fn pause(&self, id: &str) -> Result<()> {
        match self {
            Sender::Mock(ws) => {
                mock::set_active(ws, id, false);
                Ok(())
            }
            Sender::Instantly(i) => i.post_empty(&format!("/campaigns/{}/pause", enc(id))).await,
        }
    }
    pub async fn block(&self, values: &[String]) -> Result<usize> {
        match self {
            Sender::Mock(_) => Ok(values
                .iter()
                .map(|v| v.to_lowercase())
                .collect::<std::collections::HashSet<_>>()
                .len()),
            Sender::Instantly(i) => i.block(values).await,
        }
    }
    pub async fn ensure_webhook(&self, url: &str, secret: &str) -> Result<&'static str> {
        match self {
            Sender::Mock(_) => Ok("exists"),
            Sender::Instantly(i) => i.ensure_webhook(url, secret).await,
        }
    }
    pub async fn recent_events(&self, since: &str) -> Result<Vec<SenderEvent>> {
        match self {
            Sender::Mock(_) => Ok(vec![]),
            Sender::Instantly(i) => i.recent_events(since).await,
        }
    }
    pub fn parse_event(&self, b: &Value) -> SenderEvent {
        instantly::parse_event(b)
    }
    pub async fn received(
        &self,
        since: Option<&str>,
        lead: Option<&str>,
    ) -> Result<Vec<ReceivedEmail>> {
        match self {
            Sender::Mock(ws) => Ok(mock::received(ws, lead)),
            Sender::Instantly(i) => i.received(since, lead).await,
        }
    }
    pub async fn reply(&self, r: &Reply) -> Result<Option<String>> {
        match self {
            Sender::Mock(ws) => Ok(Some(mock::reply(ws, r))),
            Sender::Instantly(i) => i.reply(r).await,
        }
    }
    /// Whether a reply to `reply_to` went out after `since`: Instantly's sent mail in that thread (or from that
    /// mailbox to one of `leads`); the made-up tool's own sent list. Reconciles a reply send whose outcome is unknown.
    pub async fn sent_in_thread(
        &self,
        reply_to: &str,
        thread: Option<&str>,
        mailbox: &str,
        leads: &[String],
        since: &str,
    ) -> Result<bool> {
        match self {
            Sender::Mock(ws) => Ok(mock::mock_replies(ws)
                .iter()
                .any(|r| r.reply_to == reply_to)),
            Sender::Instantly(i) => i.sent_in_thread(thread, mailbox, leads, since).await,
        }
    }
    pub async fn pause_mailbox(&self, email: &str) -> Result<()> {
        match self {
            Sender::Mock(ws) => {
                mock::pause_box(ws, email, true);
                Ok(())
            }
            Sender::Instantly(i) => {
                i.post_empty(&format!("/accounts/{}/pause", enc(email)))
                    .await
            }
        }
    }
    pub async fn resume_mailbox(&self, email: &str) -> Result<()> {
        match self {
            Sender::Mock(ws) => {
                mock::pause_box(ws, email, false);
                Ok(())
            }
            Sender::Instantly(i) => {
                i.post_empty(&format!("/accounts/{}/resume", enc(email)))
                    .await
            }
        }
    }
    pub async fn set_daily_limit(&self, email: &str, limit: f64) -> Result<()> {
        match self {
            Sender::Mock(ws) => {
                mock::set_limit(ws, email, limit);
                Ok(())
            }
            Sender::Instantly(i) => i.set_daily_limit(email, limit).await,
        }
    }
    pub async fn find_lead(&self, email: &str) -> Result<Option<FoundLead>> {
        match self {
            Sender::Mock(_) => Ok(email.contains('@').then(|| FoundLead {
                id: format!("demo-{email}"),
                status: Some("1".into()),
                campaign: Some(mock::BASE[0].0.into()),
            })),
            Sender::Instantly(i) => i.find_lead(email).await,
        }
    }
    pub async fn update_lead(&self, id: &str, fields: &Value) -> Result<()> {
        match self {
            Sender::Mock(_) => Ok(()),
            Sender::Instantly(i) => i.update_lead(id, fields).await,
        }
    }
}

pub(crate) fn enc(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

/// The tool for this workspace, or None when it isn't connected with a key. Smartlead has no full adapter (its
/// campaigns and leads go through the small key client in `plays/destinations.rs`).
pub async fn sender_for(db: &PgPool, ws: &str, app: &str) -> Result<Option<Sender>> {
    if app != "instantly" {
        return Ok(None);
    }
    let o = Out::for_ws(ws);
    if o.mock {
        return Ok(Some(Sender::Mock(ws.to_owned())));
    }
    Ok(secret(db, ws, key_name(app))
        .await?
        .map(|k| Sender::Instantly(instantly::Instantly::new(&k, &o))))
}
pub async fn smartlead_key(db: &PgPool, ws: &str) -> Result<Option<String>> {
    if Out::for_ws(ws).mock {
        return Ok(None);
    }
    secret(db, ws, key_name("smartlead")).await
}
pub async fn has_key(db: &PgPool, ws: &str, app: &str) -> Result<bool> {
    if Out::for_ws(ws).mock {
        return Ok(false);
    }
    Ok(secret(db, ws, key_name(app)).await?.is_some())
}

/// The secret our webhook URL carries (one per workspace), made on first use.
pub async fn webhook_token(db: &PgPool, ws: &str) -> Result<String> {
    if let Some(t) = secret(db, ws, HOOK).await? {
        return Ok(t);
    }
    use base64::Engine;
    let mut b = [0u8; 18];
    getrandom::fill(&mut b).map_err(|e| Error::Say(e.to_string()))?;
    let t = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b);
    save_secret(db, ws, HOOK, &t).await?;
    Ok(t)
}
pub async fn workspace_for_token(db: &PgPool, token: &str) -> Result<Option<String>> {
    if token.is_empty() || token.encode_utf16().count() < 16 {
        return Ok(None);
    }
    Ok(gtm_connections::keys::tokens::company_for(db, HOOK, token).await?)
}
pub async fn webhook_url(db: &PgPool, ws: &str) -> Result<String> {
    Ok(format!(
        "{}/api/outbound/hooks/sender/{}",
        Out::for_ws(ws).app_url,
        webhook_token(db, ws).await?
    ))
}

/// Proves a Smartlead key works: its campaigns and sending inboxes counted.
async fn check_smartlead(o: &Out, key: &str) -> Result<(String, usize, usize)> {
    let http = gtm_providers::http();
    let get = |path: &str| {
        let sep = if path.contains('?') { '&' } else { '?' };
        let url = format!("{}{path}{sep}api_key={}", o.smartlead_base, enc(key));
        let http = http.clone();
        async move {
            let r = http
                .get(url)
                .timeout(std::time::Duration::from_secs(30))
                .send()
                .await
                .map_err(|_| Error::Say("fetch failed".into()))?;
            let st = r.status().as_u16();
            if st == 401 || st == 403 {
                return say(
                    "Smartlead didn't accept that key. Copy it again from Smartlead › Settings › API key.",
                );
            }
            if !r.status().is_success() {
                return say("Smartlead didn't answer. Try again in a minute.");
            }
            Ok(r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let campaigns = get("/campaigns").await?;
    let boxes = get("/email-accounts/?offset=0&limit=100")
        .await
        .unwrap_or(json!([]));
    let n = |v: &Value| {
        v.as_array()
            .map(Vec::len)
            .or_else(|| v["data"].as_array().map(Vec::len))
            .unwrap_or(0)
    };
    Ok(("Smartlead".into(), n(&boxes), n(&campaigns)))
}

/// Connect with a key: check it (mailboxes and campaigns counted), save it, mark the tool connected (resumes anything
/// waiting for it), and register our webhook when the app has a public address. Errors are written for the customer.
pub async fn connect_sender(
    db: &PgPool,
    ws: &str,
    app: &str,
    api_key: &str,
    user: &str,
) -> Result<Value> {
    let o = Out::for_ws(ws);
    let key = crate::toolkit::js::trim(api_key).to_owned();
    if !o.mock && key.encode_utf16().count() < 20 {
        return say(format!(
            "That doesn't look like a{} {} API key. Copy it again from {}.",
            if app == "instantly" { "n" } else { "" },
            sender_name(app),
            if app == "instantly" {
                "Instantly › Settings › Integrations › API"
            } else {
                "Smartlead › Settings › API key"
            }
        ));
    }
    let s = if o.mock {
        Some(Sender::Mock(ws.to_owned()))
    } else if app == "instantly" {
        Some(Sender::Instantly(instantly::Instantly::new(&key, &o)))
    } else {
        None
    };
    let (workspace, mailboxes, campaigns) = match &s {
        Some(s) => s.check().await?,
        None => check_smartlead(&o, &key).await?,
    };
    let mut webhook = "skipped";
    if !o.mock {
        save_secret(db, ws, key_name(app), &key).await?;
        sqlx::query(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, connected_at, last_checked_at, last_error)
             values ($1::uuid, $2, 'native', null, 'active', $3, now(), now(), null)
             on conflict (company_id, tool_key) do update set provider = 'native', status = 'active', connected_by = excluded.connected_by, connected_at = now(), last_checked_at = now(), last_error = null",
        )
        .bind(ws)
        .bind(app)
        .bind(user)
        .execute(db)
        .await?;
        // A webhook needs an address Instantly can reach; on localhost the 15-minute poll does the job instead.
        let url = webhook_url(db, ws).await?;
        if let Some(s) = &s
            && url.starts_with("https://")
            && !url.contains("localhost")
            && !url.contains("127.0.0.1")
        {
            webhook = s
                .ensure_webhook(&url, &webhook_token(db, ws).await?)
                .await?;
        }
    }
    let resumed = super::settings::set_connection(db, ws, app, true).await?;
    Ok(
        json!({ "workspace": workspace, "mailboxes": mailboxes, "campaigns": campaigns, "webhook": webhook, "resumed": resumed["resumed"] }),
    )
}

pub async fn disconnect_sender(db: &PgPool, ws: &str, app: &str) -> Result<()> {
    sqlx::query("delete from client_secrets where workspace_id::text = $1 and name = $2")
        .bind(ws)
        .bind(key_name(app))
        .execute(db)
        .await?;
    sqlx::query("update connections set status = 'revoked', last_checked_at = now() where company_id::text = $1 and tool_key = $2 and provider = 'native'")
        .bind(ws)
        .bind(app)
        .execute(db)
        .await?;
    super::settings::set_connection(db, ws, app, false).await?;
    Ok(())
}
