//! Google Ads through our own Google Cloud app (Node `pipeline/connections/google-ads.ts`). Google Ads API access
//! belongs to the Cloud project that owns the OAuth client, so customers sign in through this server's own client.
//! - Sign-in: Google's consent page (adwords + email), offline, so we get a refresh token. The state (CSRF) lives in a
//!   sealed httpOnly cookie for 10 minutes with the company and person who started it, compared in constant time.
//! - Tokens are sealed at rest (the ABM seal, JSON) in `client_secrets` and never leave the server. Access tokens are
//!   refreshed on use; `invalid_grant` marks the row expired, so Connections says Reconnect.
//! - The customer picks which ad accounts we read. Accounts under a manager account are read through it
//!   (`login-customer-id`).
//! - Where Node calls the warehouse sync (`pipeline/wh/link` `syncWarehouse`), this calls [`GoogleAds::after`]
//!   (`AfterChange`), which does nothing until the warehouse is on Rust.

use crate::{AfterChange, Nothing};
use base64::Engine;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use subtle::ConstantTimeEq;

pub const TOOL: &str = "google-ads";
pub const STATE_COOKIE: &str = "gads_oauth";
const SECRET: &str = "google_ads_oauth";
pub const SCOPES: [&str; 3] = ["https://www.googleapis.com/auth/adwords", "openid", "email"];

/// A Google Ads failure with Node's status, message and code. `google` is false for anything that wasn't one of
/// Node's `GoogleAdsError`s (the database, the network), which the routes answer with their generic words.
#[derive(Debug, Clone, PartialEq)]
pub struct GadsError {
    pub status: u16,
    pub message: String,
    pub code: String,
    pub reconnect: bool,
    pub google: bool,
}
impl GadsError {
    pub fn new(status: u16, message: impl Into<String>, code: &str, reconnect: bool) -> Self {
        Self {
            status,
            message: message.into(),
            code: code.into(),
            reconnect,
            google: true,
        }
    }
    pub fn say(status: u16, message: impl Into<String>) -> Self {
        Self::new(status, message, "", false)
    }
    pub fn other(message: impl Into<String>) -> Self {
        Self {
            status: 500,
            message: message.into(),
            code: String::new(),
            reconnect: false,
            google: false,
        }
    }
}
impl std::fmt::Display for GadsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl From<sqlx::Error> for GadsError {
    fn from(e: sqlx::Error) -> Self {
        Self::other(format!("database: {e}"))
    }
}
type R<T> = Result<T, GadsError>;

fn reconnect() -> GadsError {
    GadsError::new(409, "Reconnect Google Ads to keep going", "reconnect", true)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdAccount {
    pub id: String,
    pub name: String,
    pub via: String,
    pub manager: bool,
    pub currency: String,
    pub test: bool,
}
impl AdAccount {
    pub fn json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "via": self.via, "manager": self.manager, "currency": self.currency, "test": self.test })
    }
    /// One saved account (prefs.accounts), read leniently.
    pub fn from_json(v: &Value) -> Self {
        let s = |k: &str| match &v[k] {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            x => x.to_string(),
        };
        let b = |k: &str| match &v[k] {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.),
            Value::String(s) => !s.is_empty(),
            _ => true,
        };
        AdAccount {
            id: s("id"),
            name: s("name"),
            via: s("via"),
            manager: b("manager"),
            currency: s("currency"),
            test: b("test"),
        }
    }
}
pub fn accounts_json(a: &[AdAccount]) -> Value {
    Value::Array(a.iter().map(AdAccount::json).collect())
}

/// "1234567890" → "123-456-7890".
pub fn fmt_id(id: &str) -> String {
    if id.len() == 10 && id.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &id[..3], &id[3..6], &id[6..])
    } else {
        id.to_owned()
    }
}

/// What Connections shows for the connection: who signed in and which accounts we read.
pub fn label(email: Option<&str>, accounts: &[AdAccount]) -> Value {
    let who = email.unwrap_or("Google");
    if accounts.is_empty() {
        return json!({ "label": format!("{who} · pick the ad accounts to read"), "hover": null, "for": null, "ok": true });
    }
    let label = if accounts.len() == 1 {
        format!("{who} · {}", accounts[0].name)
    } else {
        format!("{who} · {} ad accounts", accounts.len())
    };
    let hover = accounts
        .iter()
        .map(|a| {
            format!(
                "{} ({}){}",
                a.name,
                fmt_id(&a.id),
                if a.test { " · test" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    json!({ "label": label, "hover": hover, "for": null, "ok": true })
}

/// Plain words for Google's errors on screen.
pub fn plain_google(e: &GadsError) -> String {
    use std::sync::LazyLock;
    static TEST: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)NOT_APPROVED|test account|only.*approved for use with test")
            .expect("re")
    });
    if e.reconnect {
        return "Signed out · reconnect Google Ads".into();
    }
    if TEST.is_match(&format!("{} {}", e.code, e.message)) {
        return "Your Google Cloud project is still on Test access · apply for Explorer on its Google Ads API page (usually approved in minutes)".into();
    }
    if e.code == "planner_level" {
        return "Keyword Planner needs Basic access on your Google Cloud project · verify your brand there, then apply (minutes)".into();
    }
    if e.code.contains("USER_PERMISSION_DENIED") || e.code.contains("PERMISSION_DENIED") {
        return "This Google login can't read that ad account · ask its admin for access".into();
    }
    if e.code.contains("CUSTOMER_NOT_ENABLED") || e.code.contains("CUSTOMER_NOT_ACTIVE") {
        return "That ad account is canceled or not set up yet".into();
    }
    if e.code.contains("RESOURCE_EXHAUSTED") || e.status == 429 {
        return "Google asked us to slow down · trying again later".into();
    }
    slice16(&e.message, 160)
}

fn slice16(s: &str, n: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}

/// `${v}` for a JSON value.
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Object(_) => "[object Object]".into(),
        x => x.to_string(),
    }
}

/// A good status with nothing readable in it isn't a yes (`google: false`: what happened there isn't known).
fn readable(j: Value) -> R<Value> {
    if j.is_object() || j.is_array() {
        Ok(j)
    } else {
        Err(GadsError::other("Google's answer couldn't be read"))
    }
}

/// Google's error: the first error code ("quotaError: RESOURCE_EXHAUSTED") and its message, never the whole body.
pub fn read_error(status: u16, j: &Value) -> GadsError {
    let err = if j.is_array() {
        &j[0]["error"]
    } else {
        &j["error"]
    };
    let first = err["details"]
        .as_array()
        .and_then(|d| d.iter().find(|x| x["errors"].is_array()))
        .map_or(&Value::Null, |d| &d["errors"][0]);
    let code = match &first["errorCode"] {
        Value::Null | Value::Bool(false) => match &err["status"] {
            Value::Null => String::new(),
            s => js_str(s),
        },
        Value::String(s) if s.is_empty() => match &err["status"] {
            Value::Null => String::new(),
            s => js_str(s),
        },
        Value::Object(o) => o
            .iter()
            .next()
            .map(|(k, v)| format!("{k}: {}", js_str(v)))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let msg = match (&first["message"], &err["message"]) {
        (Value::Null, Value::Null) => format!("Google Ads answered {status}"),
        (Value::Null, m) | (m, _) => js_str(m),
    };
    GadsError::new(status, slice16(&msg, 300), &code, status == 401)
}

#[derive(Clone)]
pub struct GoogleAds {
    pub db: PgPool,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub developer_token: Option<String>,
    /// Our own address (Node `appUrl()`).
    pub app_url: String,
    pub redirect: Option<String>,
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
    /// `https://googleads.googleapis.com/<version>`.
    pub api: String,
    /// The ABM sealing keys (sealed secrets v2; the old derivation only opens values saved before).
    pub key: gtm_auth::sealed::Keys,
    pub http: reqwest::Client,
    pub after: Arc<dyn AfterChange>,
}

impl GoogleAds {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let raw = |k: &str| std::env::var(k).ok();
        let app_url = raw("APP_URL")
            .or_else(|| raw("NEXT_PUBLIC_APP_URL"))
            .unwrap_or_else(|| "http://localhost:3300".into());
        let app_url = app_url.strip_suffix('/').unwrap_or(&app_url).to_owned();
        GoogleAds {
            db,
            client_id: get("GOOGLE_ADS_CLIENT_ID"),
            client_secret: get("GOOGLE_ADS_CLIENT_SECRET"),
            developer_token: get("GOOGLE_ADS_DEVELOPER_TOKEN"),
            app_url,
            redirect: get("GOOGLE_ADS_REDIRECT_URI"),
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            revoke_url: "https://oauth2.googleapis.com/revoke".into(),
            api: format!(
                "https://googleads.googleapis.com/{}",
                get("GOOGLE_ADS_API_VERSION").unwrap_or_else(|| "v26".into())
            ),
            key: gtm_auth::sealed::Keys::from_lookup(gtm_auth::sealed::Purpose::Abm, &raw),
            http: gtm_providers::http_builder()
                .no_proxy()
                .timeout(std::time::Duration::from_secs(60))
                .build()
                .unwrap_or_default(),
            after: Arc::new(Nothing),
        }
    }

    pub fn configured(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }
    pub fn redirect_uri(&self) -> String {
        self.redirect
            .clone()
            .unwrap_or_else(|| format!("{}/api/connections/google-ads/callback", self.app_url))
    }

    /// The warehouse sync hook (Node `syncWarehouse(companyId)`); nothing happens until the warehouse is on Rust.
    async fn sync_warehouse(&self, company: &str) {
        self.after.changed(company, &[TOOL.to_owned()]).await;
    }

    /// Sealed for one place (`ctx`): the sign-in cookie or one company's row.
    fn seal(&self, ctx: &str, v: &Value) -> R<String> {
        self.key
            .seal(ctx, v.to_string().as_bytes())
            .map_err(|e| GadsError::other(e.to_string()))
    }
    fn unseal(&self, ctx: &str, s: Option<&str>) -> Option<Value> {
        let s = s.filter(|s| !s.is_empty())?;
        serde_json::from_slice(&self.key.open(ctx, s)?.plain).ok()
    }

    // ---- sign-in -------------------------------------------------------------------------------------------------

    /// Where Google sends people back: GOOGLE_ADS_REDIRECT_URI, else the address they're on (else ours).
    pub fn redirect_for(&self, origin: Option<&str>) -> String {
        self.redirect.clone().unwrap_or_else(|| {
            let base = origin.filter(|o| !o.is_empty()).unwrap_or(&self.app_url);
            format!(
                "{}/api/connections/google-ads/callback",
                base.trim_end_matches('/')
            )
        })
    }

    /// The company's Google Ads app (its own, else the server's); a 503 asking for it when there is none.
    async fn creds(&self, company: &str) -> R<std::collections::BTreeMap<String, String>> {
        if let Some(a) = crate::own_apps::app_for(&self.db, company, TOOL).await {
            return Ok(a);
        }
        // This install's own app, as read at start (the environment; tests set it directly).
        if let (Some(id), Some(secret)) = (&self.client_id, &self.client_secret) {
            let mut m = std::collections::BTreeMap::new();
            m.insert("client_id".to_owned(), id.clone());
            m.insert("client_secret".to_owned(), secret.clone());
            m.insert(
                "developer_token".to_owned(),
                self.developer_token.clone().unwrap_or_default(),
            );
            return Ok(m);
        }
        Err(GadsError::new(
            503,
            "Add your Google Ads app first: Settings › Get set up › Ad accounts",
            "not_configured",
            false,
        ))
    }

    /// Step 1: Google's consent page, plus the sealed cookie (state + company + person + where it comes back, 10
    /// minutes). `origin`: the address the person is on; a company's own app is registered with it.
    pub async fn start_auth(
        &self,
        company: &str,
        user: &str,
        now_ms: i64,
        origin: Option<&str>,
    ) -> R<(String, String)> {
        let a = self.creds(company).await?;
        let id = a.get("client_id").cloned().unwrap_or_default();
        let back = match origin {
            Some(o)
                if !o.is_empty() && crate::own_apps::has_own_app(&self.db, company, TOOL).await =>
            {
                format!(
                    "{}/api/connections/google-ads/callback",
                    o.trim_end_matches('/')
                )
            }
            _ => self.redirect_for(origin),
        };
        let mut raw = [0u8; 24];
        getrandom::fill(&mut raw).map_err(|_| GadsError::other("random"))?;
        let state = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw);
        let scope = SCOPES.join(" ");
        let url = reqwest::Url::parse_with_params(
            &self.auth_url,
            [
                ("response_type", "code"),
                ("client_id", id.as_str()),
                ("redirect_uri", back.as_str()),
                ("state", state.as_str()),
                ("scope", scope.as_str()),
                ("access_type", "offline"),
                ("prompt", "consent"),
                ("include_granted_scopes", "false"),
            ],
        )
        .map_err(|e| GadsError::other(e.to_string()))?;
        let cookie = self.seal(
            "cookie|google-ads",
            &json!({ "state": state, "companyId": company, "userId": user, "back": back, "at": now_ms }),
        )?;
        Ok((url.to_string(), cookie))
    }

    /// Where the sign-in was sent back to (kept in the cookie), for the token call.
    fn cookie_back(&self, cookie: Option<&str>) -> Option<String> {
        self.unseal("cookie|google-ads", cookie)?["back"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// The cookie's (state, company, person), or None when missing, broken or over 10 minutes old.
    pub fn read_state_cookie(
        &self,
        cookie: Option<&str>,
        now_ms: i64,
    ) -> Option<(String, String, String)> {
        let c = self.unseal("cookie|google-ads", cookie)?;
        let st = c["state"].as_str().filter(|s| !s.is_empty())?;
        let co = c["companyId"].as_str().filter(|s| !s.is_empty())?;
        let at = match &c["at"] {
            Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
            Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
            Value::Null => 0.,
            _ => f64::NAN,
        };
        if (now_ms as f64 - at) > 600_000. {
            return None;
        }
        let user = c["userId"].as_str().unwrap_or_default();
        Some((st.to_owned(), co.to_owned(), user.to_owned()))
    }

    async fn token_call(&self, company: &str, params: &[(&str, &str)]) -> R<Value> {
        let a = self.creds(company).await?;
        let (id, secret) = (
            a.get("client_id").cloned().unwrap_or_default(),
            a.get("client_secret").cloned().unwrap_or_default(),
        );
        let mut form: Vec<(&str, &str)> = params.to_vec();
        form.push(("client_id", &id));
        form.push(("client_secret", &secret));
        let r = self
            .http
            .post(&self.token_url)
            .form(&form)
            .send()
            .await
            .map_err(|e| GadsError::other(e.to_string()))?;
        let status = r.status().as_u16();
        let text = r.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            let j: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let code = j["error"].as_str().map(str::to_owned);
            return Err(GadsError::new(
                status,
                "Google didn't accept the sign-in",
                code.as_deref().unwrap_or("token"),
                code.as_deref() == Some("invalid_grant"),
            ));
        }
        serde_json::from_str(&text).map_err(|e| GadsError::other(e.to_string()))
    }

    async fn get_tokens(&self, company: &str) -> R<Option<Value>> {
        let v: Option<String> = sqlx::query_scalar(
            "select value from client_secrets where workspace_id::text = $1 and name = $2",
        )
        .bind(company)
        .bind(SECRET)
        .fetch_optional(&self.db)
        .await?;
        let here = crate::keys::ctx(company, SECRET);
        let Some(v) = v.filter(|v| !v.is_empty()) else {
            return Ok(None);
        };
        let Some(o) = self.key.open(&here, &v) else {
            return Ok(None);
        };
        let t: Option<Value> = serde_json::from_slice(&o.plain).ok();
        // Sealed the old way: written back as v2 (only if the row still holds what was read).
        if o.stale
            && let Some(t) = &t
            && let Ok(now) = self.seal(&here, t)
        {
            let _ = sqlx::query("update client_secrets set value = $4 where workspace_id::text = $1 and name = $2 and value = $3")
                .bind(company)
                .bind(SECRET)
                .bind(&v)
                .bind(now)
                .execute(&self.db)
                .await;
        }
        Ok(t)
    }
    async fn put_tokens(&self, company: &str, t: &Value) -> R<()> {
        sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, $2, $3) on conflict (workspace_id, name) do update set value = excluded.value")
            .bind(company)
            .bind(SECRET)
            .bind(self.seal(&crate::keys::ctx(company, SECRET), t)?)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// Step 2: Google sends the person back with code + state. Checks state, swaps the code, stores sealed tokens,
    /// marks the connection active, then reads the ad accounts and picks the account when there's exactly one.
    /// Returns (company, picked, accounts seen).
    pub async fn callback(
        &self,
        code: Option<&str>,
        state: Option<&str>,
        error: Option<&str>,
        cookie: Option<&str>,
        now_ms: i64,
    ) -> R<(String, bool, usize)> {
        let c = self.read_state_cookie(cookie, now_ms);
        let same =
            |a: &str, b: &str| a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()));
        let Some((st, company, user)) = c else {
            return Err(GadsError::new(400, "bad_state", "bad_state", false));
        };
        match state {
            Some(s) if !s.is_empty() && same(s, &st) => {}
            _ => return Err(GadsError::new(400, "bad_state", "bad_state", false)),
        }
        if error.is_some_and(|e| !e.is_empty()) {
            return Err(GadsError::new(400, "denied", "denied", false));
        }
        let Some(code) = code.filter(|c| !c.is_empty()) else {
            return Err(GadsError::new(400, "bad_state", "bad_state", false));
        };
        let redirect = self
            .cookie_back(cookie)
            .unwrap_or_else(|| self.redirect_for(None));
        let t = self
            .token_call(
                &company,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", &redirect),
                ],
            )
            .await?;
        if let Some(scope) = t["scope"].as_str().filter(|s| !s.is_empty())
            && !scope.contains("auth/adwords")
        {
            return Err(GadsError::new(400, "no_scope", "no_scope", false));
        }
        let old = self.get_tokens(&company).await.ok().flatten();
        let refresh = match &t["refresh_token"] {
            Value::Null => old.as_ref().map_or(Value::Null, |o| o["refresh"].clone()),
            r => r.clone(),
        };
        let expires = now_ms as f64 + t["expires_in"].as_f64().unwrap_or(f64::NAN) * 1000.;
        let email = email_of(t["id_token"].as_str());
        let tokens = json!({ "access": t["access_token"], "refresh": refresh, "expires": num(expires), "email": email });
        self.put_tokens(&company, &tokens).await?;
        let picked_before = self.picked_accounts(&company).await;
        sqlx::query(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, connected_at, last_checked_at, last_error, account_info, account_info_at)
             values ($1::uuid, $2, 'native', null, 'active', $3, now(), now(), null, $4::jsonb, now())
             on conflict (company_id, tool_key) do update set provider = 'native', account_id = null, status = 'active', connected_by = excluded.connected_by, connected_at = now(),
               last_checked_at = now(), last_error = null, account_info = excluded.account_info, account_info_at = now()",
        )
        .bind(&company)
        .bind(TOOL)
        .bind(&user)
        .bind(label(email.as_deref(), &picked_before))
        .execute(&self.db)
        .await?;
        let mut picked = false;
        let mut n = 0;
        if let Ok(all) = self.list_accounts(&company).await {
            n = all.len();
            let cur = self.picked_accounts(&company).await;
            let keep: Vec<AdAccount> = cur
                .iter()
                .filter_map(|a| all.iter().find(|x| x.id == a.id).cloned())
                .collect();
            if !keep.is_empty() {
                if self.save_accounts(&company, &keep).await.is_ok() {
                    picked = true;
                }
            } else {
                let ads: Vec<AdAccount> = all.into_iter().filter(|a| !a.manager).collect();
                if ads.len() == 1 && self.save_accounts(&company, &ads).await.is_ok() {
                    picked = true;
                }
            }
        }
        Ok((company, picked, n))
    }

    /// An access token for a service account: a JWT signed with its key, swapped at Google's token endpoint (RFC 7523).
    async fn sa_token(&self, sa: &Value) -> R<Value> {
        let (email, key) = (js_str(&sa["email"]), js_str(&sa["key"]));
        let iat = chrono::Utc::now().timestamp();
        let claims = json!({ "iss": email, "scope": SCOPES[0], "aud": self.token_url, "iat": iat, "exp": iat + 3600 });
        let k = jsonwebtoken::EncodingKey::from_rsa_pem(key.as_bytes()).map_err(|_| {
            GadsError::new(
                400,
                "The key in that file can't be read · make a new key and paste it again",
                "key",
                false,
            )
        })?;
        let jwt = jsonwebtoken::encode(
            &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256),
            &claims,
            &k,
        )
        .map_err(|e| GadsError::other(e.to_string()))?;
        let r = self
            .http
            .post(&self.token_url)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", jwt.as_str()),
            ])
            .send()
            .await
            .map_err(|e| GadsError::other(e.to_string()))?;
        let status = r.status().as_u16();
        let j: Value =
            serde_json::from_str(&r.text().await.unwrap_or_default()).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            // invalid_grant here: the key was deleted or the service account disabled in Google Cloud.
            let code = j["error"].as_str().unwrap_or("token").to_owned();
            return Err(GadsError::new(
                status,
                "Google didn't accept the service account key · make a new key and paste it again",
                &code,
                code == "invalid_grant",
            ));
        }
        Ok(j)
    }

    /// Connect with the company's own service account (no sign-in page): check the key with Google, store it sealed,
    /// mark the connection active, then read the ad accounts it was added to (one account → picked).
    /// → { email, accounts, picked }.
    pub async fn connect_service_account(&self, company: &str, user: &str, raw: &str) -> R<Value> {
        let (email, key) = read_service_account(raw)?;
        let sa = json!({ "email": email, "key": key });
        let t = self.sa_token(&sa).await.map_err(|e| {
            if e.status < 500 {
                GadsError::new(400, "Google didn't accept that key · check the service account still exists, or make a new key", "", false)
            } else {
                e
            }
        })?;
        let now = chrono::Utc::now().timestamp_millis() as f64;
        let tokens = json!({ "access": t["access_token"], "refresh": null, "expires": num(now + t["expires_in"].as_f64().unwrap_or(f64::NAN) * 1000.), "email": email, "sa": sa });
        self.put_tokens(company, &tokens).await?;
        let before = self.picked_accounts(company).await;
        sqlx::query(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, connected_at, last_checked_at, last_error, account_info, account_info_at)
             values ($1::uuid, $2, 'native', null, 'active', $3, now(), now(), null, $4::jsonb, now())
             on conflict (company_id, tool_key) do update set provider = 'native', account_id = null, status = 'active', connected_by = excluded.connected_by, connected_at = now(),
               last_checked_at = now(), last_error = null, account_info = excluded.account_info, account_info_at = now()",
        )
        .bind(company)
        .bind(TOOL)
        .bind(user)
        .bind(label(Some(&email), &before))
        .execute(&self.db)
        .await?;
        let all = match self.list_accounts(company).await {
            Ok(a) => a,
            Err(e) if e.reconnect || !e.google => return Err(e),
            Err(_) => vec![],
        };
        let cur = self.picked_accounts(company).await;
        let keep: Vec<AdAccount> = cur
            .iter()
            .filter_map(|a| all.iter().find(|x| x.id == a.id).cloned())
            .collect();
        let mut picked = false;
        if !keep.is_empty() {
            self.save_accounts(company, &keep).await?;
            picked = true;
        } else {
            let ads: Vec<AdAccount> = all.iter().filter(|a| !a.manager).cloned().collect();
            if ads.len() == 1 {
                self.save_accounts(company, &ads).await?;
                picked = true;
            }
        }
        Ok(json!({ "email": email, "accounts": all.len(), "picked": picked }))
    }

    async fn mark_expired(&self, company: &str, why: &str) {
        let _ = sqlx::query("update connections set status = 'expired', last_checked_at = now(), last_error = $3 where company_id::text = $1 and tool_key = $2 and status = 'active'")
            .bind(company)
            .bind(TOOL)
            .bind(why)
            .execute(&self.db)
            .await;
        self.sync_warehouse(company).await;
    }

    /// A live access token: refreshed when it has under 5 minutes left.
    pub async fn access_token(&self, company: &str) -> R<String> {
        let row: Option<String> = sqlx::query_scalar(
            "select status from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(TOOL)
        .fetch_optional(&self.db)
        .await?;
        match row.as_deref() {
            None | Some("revoked") => {
                return Err(GadsError::new(
                    409,
                    "Connect Google Ads first",
                    "not_connected",
                    false,
                ));
            }
            Some("expired") => return Err(reconnect()),
            _ => {}
        }
        let t = self.get_tokens(company).await?;
        let Some(t) = t.filter(|t| t["access"].as_str().is_some_and(|s| !s.is_empty())) else {
            self.mark_expired(company, "Stored sign-in couldn't be read")
                .await;
            return Err(reconnect());
        };
        let now = chrono::Utc::now().timestamp_millis() as f64;
        let expires = t["expires"].as_f64().unwrap_or(f64::NAN);
        if expires - 300_000. > now {
            return Ok(t["access"].as_str().unwrap_or_default().to_owned());
        }
        // The company's own service account: a fresh token from its key, no sign-in to lose.
        if t["sa"].is_object() {
            return match self.sa_token(&t["sa"]).await {
                Ok(n) => {
                    let mut next = t.clone();
                    next["access"] = n["access_token"].clone();
                    next["expires"] =
                        num(now + n["expires_in"].as_f64().unwrap_or(f64::NAN) * 1000.);
                    self.put_tokens(company, &next).await?;
                    Ok(js_str(&next["access"]))
                }
                Err(e) if e.reconnect => {
                    self.mark_expired(
                        company,
                        "Google refused the service account key · paste a new key",
                    )
                    .await;
                    Err(reconnect())
                }
                Err(_) => Err(GadsError::new(
                    502,
                    "Google didn't answer · trying again later",
                    "token",
                    false,
                )),
            };
        }
        let Some(refresh) = t["refresh"].as_str().filter(|s| !s.is_empty()) else {
            self.mark_expired(company, "Google sign-in expired").await;
            return Err(reconnect());
        };
        match self
            .token_call(
                company,
                &[("grant_type", "refresh_token"), ("refresh_token", refresh)],
            )
            .await
        {
            Ok(n) => {
                let mut next = t.clone();
                next["access"] = n["access_token"].clone();
                if !n["refresh_token"].is_null() {
                    next["refresh"] = n["refresh_token"].clone();
                }
                next["expires"] = num(now + n["expires_in"].as_f64().unwrap_or(f64::NAN) * 1000.);
                self.put_tokens(company, &next).await?;
                Ok(js_str(&next["access"]))
            }
            Err(e) if e.google && e.reconnect => {
                self.mark_expired(company, "Google signed us out").await;
                Err(reconnect())
            }
            Err(_) => Err(GadsError::new(
                502,
                "Google didn't answer · trying again later",
                "token",
                false,
            )),
        }
    }

    /// Connected with one click, on the company's sign-ins account (no Google app of its own)?
    pub async fn signed_in(&self, company: &str) -> R<bool> {
        let p: Option<String> = sqlx::query_scalar(
            "select provider from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(TOOL)
        .fetch_optional(&self.db)
        .await?;
        Ok(p.as_deref() == Some("composio"))
    }

    /// The same call through that sign-in: Google sees the same request, with the account's sign-in added on the way.
    async fn through_sign_in(
        &self,
        company: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        login: Option<&str>,
    ) -> R<Value> {
        let r = crate::proxy::Req {
            endpoint: format!("{}{path}", self.api),
            method: Some(method.to_string()),
            body: body.cloned(),
            headers: login
                .filter(|l| !l.is_empty())
                .map(|l| ("login-customer-id".to_owned(), l.to_owned()))
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let base = crate::composio::Client::base_from_env();
        let raw = crate::proxy::proxy_raw(&self.db, &base, company, TOOL, &r)
            .await
            .map_err(|e| match e.status {
                404 | 409 => reconnect(),
                _ => GadsError::other(e.message),
            })?;
        if !(200..300).contains(&raw.status) {
            let e = read_error(raw.status, &raw.data);
            if e.status == 401 {
                self.mark_expired(company, "Google signed us out").await;
            }
            return Err(e);
        }
        readable(raw.data)
    }

    // ---- API calls -------------------------------------------------------------------------------------------

    /// One Google Ads call as this company. `login` is the manager account an account is reached through.
    pub async fn gads(
        &self,
        company: &str,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        login: Option<&str>,
    ) -> R<Value> {
        if self.signed_in(company).await? {
            return self
                .through_sign_in(company, method, path, body, login)
                .await;
        }
        let token = self.access_token(company).await?;
        let mut req = self
            .http
            .request(method, format!("{}{path}", self.api))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json");
        if let Some(l) = login.filter(|l| !l.is_empty()) {
            req = req.header("login-customer-id", l);
        }
        // Optional now; ignored by Google.
        if let Some(d) = crate::own_apps::app_for(&self.db, company, TOOL)
            .await
            .and_then(|a| a.get("developer_token").cloned())
            .filter(|d| !d.is_empty())
        {
            req = req.header("developer-token", d);
        }
        if let Some(b) = body {
            req = req.body(b.to_string());
        }
        let r = req
            .send()
            .await
            .map_err(|e| GadsError::other(e.to_string()))?;
        let status = r.status().as_u16();
        let j: Value =
            serde_json::from_str(&r.text().await.unwrap_or_default()).unwrap_or(Value::Null);
        if !(200..300).contains(&status) {
            let e = read_error(status, &j);
            if e.status == 401 {
                self.mark_expired(company, "Google signed us out").await;
            }
            return Err(e);
        }
        readable(j)
    }

    /// GAQL through searchStream: every row, flattened from its batches.
    pub async fn search(
        &self,
        company: &str,
        customer: &str,
        query: &str,
        login: Option<&str>,
    ) -> R<Vec<Value>> {
        let login = login.filter(|l| !l.is_empty() && *l != customer);
        let b = self
            .gads(
                company,
                reqwest::Method::POST,
                &format!("/customers/{customer}/googleAds:searchStream"),
                Some(&json!({ "query": query })),
                login,
            )
            .await?;
        let batches = match b {
            Value::Array(a) => a,
            x => vec![x],
        };
        Ok(batches
            .into_iter()
            .flat_map(|b| b["results"].as_array().cloned().unwrap_or_default())
            .collect())
    }

    /// Every ad account this login can reach: its own, and those under any manager account it has.
    pub async fn list_accounts(&self, company: &str) -> R<Vec<AdAccount>> {
        let r = self
            .gads(
                company,
                reqwest::Method::GET,
                "/customers:listAccessibleCustomers",
                None,
                None,
            )
            .await?;
        let roots: Vec<String> = r["resourceNames"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| js_str(x).rsplit('/').next().unwrap_or_default().to_owned())
                    .take(20)
                    .collect()
            })
            .unwrap_or_default();
        let mut out: Vec<AdAccount> = vec![];
        let mut skipped: Option<GadsError> = None;
        for root in &roots {
            let rows = match self.search(company, root, "SELECT customer_client.id, customer_client.descriptive_name, customer_client.manager, customer_client.currency_code, customer_client.test_account, customer_client.status, customer_client.level FROM customer_client WHERE customer_client.status = 'ENABLED' AND customer_client.level <= 2", Some(root)).await {
                Ok(r) => r,
                Err(e) if e.google && !e.reconnect && e.status != 429 => {
                    skipped.get_or_insert(e);
                    continue;
                }
                Err(e) => return Err(e),
            };
            for r in rows {
                let c = &r["customerClient"];
                let id = match &c["id"] {
                    Value::Null => String::new(),
                    v => js_str(v),
                };
                if id.is_empty() {
                    continue;
                }
                let at = out.iter().position(|a| a.id == id);
                if at.is_some_and(|i| out[i].via == id) {
                    continue;
                }
                let name = match &c["descriptiveName"] {
                    Value::Null => String::new(),
                    v => js_str(v),
                };
                let truthy = |v: &Value| match v {
                    Value::Null => false,
                    Value::Bool(b) => *b,
                    Value::String(s) => !s.is_empty(),
                    Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.),
                    _ => true,
                };
                let a = AdAccount {
                    name: if name.is_empty() {
                        format!("Account {}", fmt_id(&id))
                    } else {
                        name
                    },
                    id,
                    via: root.clone(),
                    manager: truthy(&c["manager"]),
                    currency: match &c["currencyCode"] {
                        Value::Null => String::new(),
                        v => js_str(v),
                    },
                    test: truthy(&c["testAccount"]),
                };
                match at {
                    Some(i) => out[i] = a,
                    None => out.push(a),
                }
            }
        }
        if out.is_empty()
            && let Some(e) = skipped
        {
            return Err(e);
        }
        out.sort_by(|a, b| {
            a.manager
                .cmp(&b.manager)
                .then_with(|| locale_cmp(&a.name, &b.name))
        });
        Ok(out)
    }

    // ---- picking and status ------------------------------------------------------------------------------------

    async fn prefs(&self, company: &str) -> Value {
        sqlx::query_scalar::<_, Option<Value>>(
            "select prefs from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(TOOL)
        .fetch_optional(&self.db)
        .await
        .ok()
        .flatten()
        .flatten()
        .unwrap_or_else(|| json!({}))
    }
    pub async fn picked_accounts(&self, company: &str) -> Vec<AdAccount> {
        self.prefs(company).await["accounts"]
            .as_array()
            .map(|a| a.iter().map(AdAccount::from_json).collect())
            .unwrap_or_default()
    }

    async fn save_accounts(&self, company: &str, accounts: &[AdAccount]) -> R<()> {
        let t = self.get_tokens(company).await?;
        let email = t
            .as_ref()
            .and_then(|t| t["email"].as_str().map(str::to_owned));
        sqlx::query("update connections set prefs = coalesce(prefs, '{}'::jsonb) || jsonb_build_object('accounts', $3::jsonb), account_info = $4::jsonb, account_info_at = now() where company_id::text = $1 and tool_key = $2")
            .bind(company)
            .bind(TOOL)
            .bind(accounts_json(accounts))
            .bind(label(email.as_deref(), accounts))
            .execute(&self.db)
            .await?;
        self.sync_warehouse(company).await;
        Ok(())
    }

    /// Pick the accounts to read: each on this login and not a manager account.
    pub async fn pick_accounts(&self, company: &str, ids: &[String]) -> R<Vec<AdAccount>> {
        let mut want: Vec<String> = vec![];
        for x in ids {
            let d: String = x.chars().filter(char::is_ascii_digit).collect();
            if !d.is_empty() && !want.contains(&d) {
                want.push(d);
            }
        }
        if want.is_empty() {
            return Err(GadsError::say(400, "Pick at least one ad account"));
        }
        if want.len() > 20 {
            return Err(GadsError::say(400, "Pick up to 20 ad accounts"));
        }
        let all = self.list_accounts(company).await?;
        let chosen: Vec<Option<&AdAccount>> = want
            .iter()
            .map(|id| all.iter().find(|a| &a.id == id))
            .collect();
        if chosen.iter().any(Option::is_none) {
            return Err(GadsError::say(
                404,
                "That ad account isn't on your Google login",
            ));
        }
        let chosen: Vec<AdAccount> = chosen.into_iter().flatten().cloned().collect();
        if chosen.iter().any(|a| a.manager) {
            return Err(GadsError::say(
                422,
                "That's a manager account · pick the ad accounts under it",
            ));
        }
        self.save_accounts(company, &chosen).await?;
        Ok(chosen)
    }

    pub async fn disconnect(&self, company: &str) -> R<()> {
        if let Some(t) = self.get_tokens(company).await.ok().flatten() {
            let tok = t["refresh"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or(t["access"].as_str().filter(|s| !s.is_empty()));
            if let Some(tok) = tok {
                let url = reqwest::Url::parse_with_params(&self.revoke_url, [("token", tok)]);
                if let Ok(u) = url {
                    let _ = self.http.post(u).send().await;
                }
            }
        }
        sqlx::query("delete from client_secrets where workspace_id::text = $1 and name = $2")
            .bind(company)
            .bind(SECRET)
            .execute(&self.db)
            .await?;
        sqlx::query("update connections set status = 'revoked', last_checked_at = now(), prefs = coalesce(prefs, '{}'::jsonb) - 'accounts' where company_id::text = $1 and tool_key = $2")
            .bind(company)
            .bind(TOOL)
            .execute(&self.db)
            .await?;
        self.sync_warehouse(company).await;
        Ok(())
    }

    /// What Connections shows. Never a token. `accounts` also reads every account on the login (for the picker).
    pub async fn status(&self, company: &str, with_accounts: bool) -> Value {
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "select status, last_error from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(TOOL)
        .fetch_optional(&self.db)
        .await
        .ok()
        .flatten();
        let connected = row.as_ref().is_some_and(|r| r.0 != "revoked");
        let picked = self.picked_accounts(company).await;
        let mut accounts = None;
        let mut error = match &row {
            Some((s, e)) if s == "expired" => {
                Value::from(e.clone().unwrap_or_else(|| "Google signed us out".into()))
            }
            _ => Value::Null,
        };
        if connected && row.as_ref().is_some_and(|r| r.0 == "active") && with_accounts {
            match self.list_accounts(company).await {
                Ok(a) => accounts = Some(a),
                Err(e) => {
                    error = Value::from(if e.google {
                        plain_google(&e)
                    } else {
                        "Couldn't read your ad accounts".into()
                    })
                }
            }
        }
        let state = if !connected {
            "not_connected"
        } else if row.as_ref().is_some_and(|r| r.0 == "expired") {
            "reconnect"
        } else if !picked.is_empty() {
            "ready"
        } else {
            "pick_accounts"
        };
        let sa = if connected {
            self.get_tokens(company)
                .await
                .ok()
                .flatten()
                .and_then(|t| t["sa"]["email"].as_str().map(str::to_owned))
        } else {
            None
        };
        let one_click = crate::keys::for_company(&self.db, company)
            .await
            .ok()
            .flatten()
            .is_some();
        let configured = sa.is_some()
            || one_click
            || self.configured()
            || crate::own_apps::app_for(&self.db, company, TOOL)
                .await
                .is_some();
        let mut o = json!({ "configured": configured, "serviceAccount": sa, "connected": connected, "state": state, "picked": accounts_json(&picked) });
        if let Some(a) = accounts {
            o["accounts"] = accounts_json(&a);
        }
        o["error"] = error;
        o
    }
}

/// Read a pasted service-account key file (JSON) → (email, private key). Plain words for anything else.
pub fn read_service_account(raw: &str) -> R<(String, String)> {
    let j: Value = serde_json::from_str(raw.trim()).map_err(|_| {
        GadsError::say(
            400,
            "Paste the whole key file: it starts with { and ends with }",
        )
    })?;
    let (Some("service_account"), Some(email), Some(key)) = (
        j["type"].as_str(),
        j["client_email"].as_str(),
        j["private_key"].as_str(),
    ) else {
        return Err(GadsError::say(
            400,
            "That isn't a service account key · in Google Cloud: IAM › Service accounts › Keys › Add key › JSON",
        ));
    };
    if jsonwebtoken::EncodingKey::from_rsa_pem(key.as_bytes()).is_err() {
        return Err(GadsError::say(
            400,
            "The key in that file can't be read · make a new key and paste it again",
        ));
    }
    Ok((email.to_lowercase(), key.to_owned()))
}

/// A number as JSON writes it (NaN → null, whole numbers without a decimal point).
fn num(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0. && x.abs() < 9e15 {
        Value::from(x as i64)
    } else {
        Value::from(x)
    }
}

/// The email in Google's id_token (it came straight from Google over TLS, so no signature check).
pub fn email_of(id_token: Option<&str>) -> Option<String> {
    let part = id_token?.split('.').nth(1)?;
    let eng = base64::engine::GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        base64::engine::general_purpose::GeneralPurposeConfig::new()
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let bytes = eng.decode(part.trim_end_matches('=')).ok()?;
    let p: Value = serde_json::from_slice(&bytes).ok()?;
    p["email"].as_str().map(str::to_lowercase)
}

/// An approximation of `a.localeCompare(b)` (ICU root): letters before case, case-insensitive first.
pub fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(u8, String)> {
        s.chars()
            .map(|c| {
                let class = if c.is_alphanumeric() { 1 } else { 0 };
                (class, c.to_lowercase().collect())
            })
            .collect()
    };
    key(a).cmp(&key(b)).then_with(|| {
        // lower case before upper case, as ICU does
        let flip = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_uppercase() {
                        c.to_lowercase().collect::<String>()
                    } else {
                        c.to_uppercase().collect()
                    }
                })
                .collect()
        };
        flip(a).cmp(&flip(b))
    })
}
