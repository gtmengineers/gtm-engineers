//! Connects the customer's LinkedIn (3-legged OAuth) and picks their ad account (Node `linkedin/connection.ts`).
//! - state (CSRF) lives in a sealed, httpOnly cookie for 10 minutes with the company and person who started it; the
//!   callback compares it in constant time.
//! - Tokens are sealed at rest (the ABM key) and never leave the server; refreshed a day before expiry when LinkedIn
//!   gave a refresh token. Any 401 from LinkedIn marks the connection "reconnect".
//! - One ad account per company; Development tier lets our app write to at most 5 ad accounts in total.

use super::util::{DAY, Fail, R, id_of, iso, js_str, now_ms, rand_bytes, s_or, seal, unseal};
use super::{Li, LiResponse};
use gtm_db::effects::{self, Act, Key, Saved, Who};
use serde_json::{Value, json};
use sqlx::Row;

pub const LI_STATE_COOKIE: &str = "abm_li_oauth";
const WRITE_ROLES: &[&str] = &[
    "ACCOUNT_BILLING_ADMIN",
    "ACCOUNT_MANAGER",
    "CAMPAIGN_MANAGER",
];
pub const DEV_TIER_LIMIT: i64 = 5;

/// One row of abm_linkedin (what the code reads).
#[derive(Debug, Clone, Default)]
pub struct LiRow {
    pub sealed: Option<String>,
    pub status: String,
    pub expires_ms: Option<i64>,
    pub ad_account_id: Option<String>,
    pub ad_account_name: Option<String>,
    pub ad_account_role: Option<String>,
    pub currency: Option<String>,
    pub org_urn: Option<String>,
    pub connected_by: Option<String>,
    pub last_error: Option<String>,
}

/// An ad account the member can see.
#[derive(Debug, Clone)]
pub struct AdAccount {
    pub id: String,
    pub urn: Value,
    pub name: String,
    pub role: Value,
    pub can_write: bool,
    pub currency: String,
    pub status: String,
    pub reference: Value,
    pub test: bool,
}
impl AdAccount {
    pub fn json(&self) -> Value {
        let mut o = serde_json::Map::new();
        o.insert("id".into(), json!(self.id));
        if !self.urn.is_null() {
            o.insert("urn".into(), self.urn.clone());
        }
        o.insert("name".into(), json!(self.name));
        if !self.role.is_null() {
            o.insert("role".into(), self.role.clone());
        }
        o.insert("canWrite".into(), json!(self.can_write));
        o.insert("currency".into(), json!(self.currency));
        o.insert("status".into(), json!(self.status));
        o.insert("reference".into(), self.reference.clone());
        o.insert("test".into(), json!(self.test));
        Value::Object(o)
    }
}

fn reconnect_error() -> Fail {
    Fail::code(409, "Reconnect LinkedIn to keep going", "reconnect")
}

/// A call that never reached LinkedIn.
const NOT_SENT: &str = "not_sent";
const CHECK: &str =
    "This may already be on LinkedIn. Check first: Work has the card to say what happened.";
enum Found {
    Yes(String),
    No,
    CantSay,
}

impl Li {
    pub async fn row(&self, company: &str) -> R<Option<LiRow>> {
        let r = sqlx::query(
            "select sealed, status, (extract(epoch from expires_at) * 1000)::float8 as exp, ad_account_id, ad_account_name,
                    ad_account_role, currency, org_urn, connected_by, last_error
               from abm_linkedin where company_id = $1",
        )
        .bind(company)
        .fetch_optional(&self.db)
        .await?;
        Ok(r.map(|r| LiRow {
            sealed: r.get("sealed"),
            status: r.get("status"),
            expires_ms: r.get::<Option<f64>, _>("exp").map(|x| x.round() as i64),
            ad_account_id: r.get("ad_account_id"),
            ad_account_name: r.get("ad_account_name"),
            ad_account_role: r.get("ad_account_role"),
            currency: r.get("currency"),
            org_urn: r.get("org_urn"),
            connected_by: r.get("connected_by"),
            last_error: r.get("last_error"),
        }))
    }

    /// One call with a token. `query` is already Rest.li-encoded.
    pub async fn li(
        &self,
        token: &str,
        method: &str,
        path: &str,
        query: Option<&str>,
        body: Option<&Value>,
        restli: Option<&str>,
    ) -> R<LiResponse> {
        let url = format!(
            "{}{path}{}",
            self.rest,
            query.map(|q| format!("?{q}")).unwrap_or_default()
        );
        let m = reqwest::Method::from_bytes(method.as_bytes()).unwrap_or(reqwest::Method::GET);
        let mut req = self
            .http
            .request(m, &url)
            .header("authorization", format!("Bearer {token}"))
            .header("Linkedin-Version", &self.version)
            .header("X-Restli-Protocol-Version", "2.0.0")
            .timeout(std::time::Duration::from_secs(30));
        if let Some(b) = body {
            req = req
                .header("content-type", "application/json")
                .body(b.to_string());
        }
        if let Some(r) = restli {
            req = req.header("X-RestLi-Method", r);
        }
        let res = req.send().await.map_err(|e| Fail::LinkedIn {
            status: 503,
            message: "LinkedIn didn't answer. Try again in a minute.".into(),
            code: if e.is_connect() { NOT_SENT } else { "" }.into(),
            reconnect: false,
        })?;
        let status = res.status().as_u16();
        let id = res
            .headers()
            .get("x-restli-id")
            .or_else(|| res.headers().get("x-linkedin-id"))
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let text = res.text().await.unwrap_or_default();
        let body: Value = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or(Value::Null)
        };
        if !(200..300).contains(&status) {
            let raw = s_or(&body["message"], "");
            let clean = strip_bearer(&raw);
            let msg = super::util::cut(&clean, 300);
            let msg = if msg.is_empty() {
                format!("LinkedIn refused ({status})")
            } else {
                msg
            };
            let code = if !body["serviceErrorCode"].is_null() {
                js_str(&body["serviceErrorCode"])
            } else if !body["code"].is_null() {
                js_str(&body["code"])
            } else {
                String::new()
            };
            return Err(Fail::LinkedIn {
                status,
                message: msg,
                code,
                reconnect: status == 401,
            });
        }
        Ok(LiResponse { status, body, id })
    }

    /// Where LinkedIn sends people back (the app's `liRedirect`): LINKEDIN_REDIRECT_URI, else this copy's own address.
    pub fn li_redirect(origin: Option<&str>) -> String {
        if let Some(r) = std::env::var("LINKEDIN_REDIRECT_URI")
            .ok()
            .filter(|v| !v.is_empty())
        {
            return r;
        }
        let base = origin
            .filter(|o| !o.is_empty())
            .map(str::to_owned)
            .or_else(|| std::env::var("APP_URL").ok())
            .unwrap_or_default();
        format!("{}/api/abm/linkedin/callback", base.trim_end_matches('/'))
    }

    /// The company's LinkedIn app (its own, else the server's); a 503 asking for it when there is none.
    async fn creds(&self, company: &str) -> R<(String, String)> {
        let a = crate::connections::own_apps::app_for(&self.db, company, "linkedin").await;
        // This install's own app, as read at start (the environment; tests set it directly).
        let a = a.or_else(|| {
            let (id, secret) = (self.client_id.clone()?, self.client_secret.clone()?);
            Some(
                [
                    ("client_id".to_owned(), id),
                    ("client_secret".to_owned(), secret),
                ]
                .into_iter()
                .collect(),
            )
        });
        let Some(a) = a else {
            return Err(Fail::code(
                503,
                "Add your LinkedIn app first: Settings › Get set up › Ad accounts",
                "not_configured",
            ));
        };
        let g = |k: &str| a.get(k).cloned().unwrap_or_default();
        Ok((g("client_id"), g("client_secret")))
    }

    /// Step 1: LinkedIn's consent page and the sealed cookie (state + company + person + where it comes back, 10
    /// minutes). `origin`: the address the person is on; a company's own app is registered with it.
    pub async fn start_auth(
        &self,
        company: &str,
        email: &str,
        origin: Option<&str>,
    ) -> R<(String, String)> {
        let (id, _) = self.creds(company).await?;
        let back = match origin {
            Some(o)
                if !o.is_empty()
                    && crate::connections::own_apps::has_own_app(&self.db, company, "linkedin")
                        .await =>
            {
                format!("{}/api/abm/linkedin/callback", o.trim_end_matches('/'))
            }
            _ => Self::li_redirect(origin),
        };
        let state = base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            rand_bytes::<24>(),
        );
        let q = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("response_type", "code")
            .append_pair("client_id", &id)
            .append_pair("redirect_uri", &back)
            .append_pair("state", &state)
            .append_pair("scope", &self.scopes.join(" "))
            .finish();
        let url = format!("{}/authorization?{q}", self.oauth);
        let cookie = seal(
            &self.key,
            "cookie|abm_linkedin",
            &json!({ "state": state, "companyId": company, "email": email.to_lowercase(), "back": back, "at": now_ms() }),
        )?;
        Ok((url, cookie))
    }

    /// Where the sign-in was sent back to (kept in the cookie), for the token call.
    fn cookie_back(&self, cookie: Option<&str>) -> Option<String> {
        unseal(&self.key, "cookie|abm_linkedin", cookie)?["back"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    /// The cookie: (state, company, email), or None if missing, broken or older than 10 minutes.
    pub fn read_state_cookie(&self, cookie: Option<&str>) -> Option<(String, String, String)> {
        let c = unseal(&self.key, "cookie|abm_linkedin", cookie)?;
        let state = c["state"].as_str().filter(|s| !s.is_empty())?;
        let company = c["companyId"].as_str().filter(|s| !s.is_empty())?;
        let at = super::util::js_num(&c["at"]);
        if !(now_ms() as f64 - at <= 600_000.0) {
            return None;
        }
        Some((
            state.to_owned(),
            company.to_owned(),
            c["email"].as_str().unwrap_or("").to_owned(),
        ))
    }

    async fn token_call(&self, company: &str, params: &[(&str, &str)]) -> R<Value> {
        let (id, secret) = self.creds(company).await?;
        let body = {
            let mut form = url::form_urlencoded::Serializer::new(String::new());
            for (k, v) in params {
                form.append_pair(k, v);
            }
            form.append_pair("client_id", &id);
            form.append_pair("client_secret", &secret);
            form.finish()
        };
        let r = self
            .http
            .post(format!("{}/accessToken", self.oauth))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|e| Fail::Other(format!("LinkedIn token call: {}", e.without_url())))?;
        let st = r.status().as_u16();
        if !(200..300).contains(&st) {
            // Never echo the body.
            return Err(Fail::LinkedIn {
                status: st,
                message: "LinkedIn didn't accept the sign-in".into(),
                code: "token".into(),
                reconnect: st == 400 || st == 401,
            });
        }
        r.json()
            .await
            .map_err(|_| Fail::Other("LinkedIn token answer wasn't JSON".into()))
    }

    fn tokens_of(t: &Value, now: i64, keep_refresh: Option<&Value>) -> Value {
        let n = |v: &Value| super::util::js_num(v);
        let refresh = if t["refresh_token"].is_null() {
            keep_refresh
                .map(|k| k["refresh"].clone())
                .unwrap_or(Value::Null)
        } else {
            t["refresh_token"].clone()
        };
        let rexp = if super::util::truthy(&t["refresh_token_expires_in"]) {
            super::util::num(now as f64 + n(&t["refresh_token_expires_in"]) * 1000.0)
        } else {
            keep_refresh
                .map(|k| k["refreshExpires"].clone())
                .unwrap_or(Value::Null)
        };
        json!({
            "access": t["access_token"],
            "refresh": refresh,
            "expires": super::util::num(now as f64 + n(&t["expires_in"]) * 1000.0),
            "refreshExpires": rexp,
        })
    }

    /// Step 2: LinkedIn sends the member back with code + state. Returns (company, email, picked).
    pub async fn callback(
        &self,
        code: Option<&str>,
        state: Option<&str>,
        error: Option<&str>,
        cookie: Option<&str>,
    ) -> R<(String, String, bool)> {
        let c = self.read_state_cookie(cookie);
        let same =
            |a: &str, b: &str| a.len() == b.len() && subtle_eq(a.as_bytes(), b.as_bytes()) == 1;
        let Some((cstate, company, email)) = c else {
            return Err(Fail::code(400, "bad_state", "bad_state"));
        };
        match state {
            Some(s) if !s.is_empty() && same(s, &cstate) => {}
            _ => return Err(Fail::code(400, "bad_state", "bad_state")),
        }
        if error.is_some_and(|e| !e.is_empty()) {
            return Err(Fail::code(400, "denied", "denied"));
        }
        let Some(code) = code.filter(|c| !c.is_empty()) else {
            return Err(Fail::code(400, "bad_state", "bad_state"));
        };
        let back = self
            .cookie_back(cookie)
            .unwrap_or_else(|| Self::li_redirect(None));
        let t = self
            .token_call(
                &company,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", &back),
                ],
            )
            .await?;
        let now = now_ms();
        let tokens = Self::tokens_of(&t, now, None);
        let expires = tokens["expires"].as_f64().unwrap_or(0.0) as i64;
        let scope = t["scope"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| self.scopes.join(" "));
        sqlx::query(
            "insert into abm_linkedin (company_id, sealed, scopes, status, expires_at, connected_by, connected_at, last_error, updated_at)
             values ($1,$2,$3,'active',$4::timestamptz,$5,$6::timestamptz,null,now())
             on conflict (company_id) do update set sealed = excluded.sealed, scopes = excluded.scopes, status = 'active', expires_at = excluded.expires_at,
               connected_by = excluded.connected_by, connected_at = excluded.connected_at, last_error = null, updated_at = now()",
        )
        .bind(&company)
        .bind(seal(&self.key, &format!("abm_linkedin|{company}"), &tokens)?)
        .bind(&scope)
        .bind(iso(expires))
        .bind(&email)
        .bind(iso(now))
        .execute(&self.db)
        .await?;
        let mut picked = false;
        match self.list_ad_accounts(&company).await {
            Ok(accts) => {
                let cur = self.row(&company).await?;
                let writable: Vec<&AdAccount> = accts.iter().filter(|a| a.can_write).collect();
                if cur
                    .as_ref()
                    .and_then(|c| c.ad_account_id.as_ref())
                    .is_none()
                    && writable.len() == 1
                {
                    match self.pick_ad_account(&company, &writable[0].id).await {
                        Ok(_) => picked = true,
                        Err(e) if !e.is_abm() => eprintln!("abm linkedin accounts {}", e.message()),
                        Err(_) => {}
                    }
                }
            }
            Err(e) if !e.is_abm() => eprintln!("abm linkedin accounts {}", e.message()),
            Err(_) => {}
        }
        Ok((company, email, picked))
    }

    pub async fn mark_reconnect(&self, company: &str, why: &str) -> R<()> {
        sqlx::query("update abm_linkedin set status = 'reconnect', last_error = $2, updated_at = now() where company_id = $1 and status <> 'off'")
            .bind(company)
            .bind(why)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// A live access token for this company: refreshed a day before it expires when we can; "reconnect" when we can't.
    pub async fn access_token(&self, company: &str) -> R<String> {
        let r = self.row(company).await?;
        let Some(r) = r.filter(|r| r.status != "off" && r.sealed.is_some()) else {
            return Err(Fail::code(
                409,
                "Connect LinkedIn Ads first",
                "not_connected",
            ));
        };
        if r.status == "reconnect" {
            return Err(reconnect_error());
        }
        let t = unseal(
            &self.key,
            &format!("abm_linkedin|{company}"),
            r.sealed.as_deref(),
        );
        let Some(t) = t.filter(|t| super::util::truthy(&t["access"])) else {
            self.mark_reconnect(company, "Stored sign-in couldn't be read")
                .await?;
            return Err(reconnect_error());
        };
        let access = js_str(&t["access"]);
        let expires = super::util::js_num(&t["expires"]);
        let now = now_ms() as f64;
        if expires - (DAY as f64) < now {
            let rexp = &t["refreshExpires"];
            if super::util::truthy(&t["refresh"])
                && (!super::util::truthy(rexp) || super::util::js_num(rexp) > now)
            {
                let refresh = js_str(&t["refresh"]);
                match self
                    .token_call(
                        company,
                        &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
                    )
                    .await
                {
                    Ok(n) => {
                        let nt = Self::tokens_of(&n, now_ms(), Some(&t));
                        let exp = nt["expires"].as_f64().unwrap_or(0.0) as i64;
                        sqlx::query("update abm_linkedin set sealed = $2, expires_at = $3::timestamptz, updated_at = now() where company_id = $1")
                            .bind(company)
                            .bind(seal(&self.key, &format!("abm_linkedin|{company}"), &nt)?)
                            .bind(iso(exp))
                            .execute(&self.db)
                            .await?;
                        return Ok(js_str(&nt["access"]));
                    }
                    Err(_) => {
                        if expires > now {
                            return Ok(access);
                        }
                        self.mark_reconnect(company, "LinkedIn sign-in expired")
                            .await?;
                        return Err(reconnect_error());
                    }
                }
            } else if expires <= now {
                self.mark_reconnect(company, "LinkedIn sign-in expired")
                    .await?;
                return Err(reconnect_error());
            }
        }
        Ok(access)
    }

    /// One LinkedIn call as this company. A 401 flips the connection to "Reconnect LinkedIn".
    pub async fn call(
        &self,
        company: &str,
        method: &str,
        path: &str,
        query: Option<&str>,
        body: Option<&Value>,
        restli: Option<&str>,
    ) -> R<LiResponse> {
        let token = self.access_token(company).await?;
        match self.li(&token, method, path, query, body, restli).await {
            Err(Fail::LinkedIn {
                reconnect: true, ..
            }) => {
                self.mark_reconnect(company, "LinkedIn signed us out")
                    .await?;
                Err(reconnect_error())
            }
            x => x,
        }
    }
    pub async fn get(&self, company: &str, path: &str, query: &str) -> R<LiResponse> {
        self.call(company, "GET", path, Some(query), None, None)
            .await
    }
    pub async fn post(&self, company: &str, path: &str, body: &Value) -> R<LiResponse> {
        self.call(company, "POST", path, None, Some(body), None)
            .await
    }
    /// Make one new thing on LinkedIn (a campaign group, campaign, post, creative or audience) once per `target` and
    /// `rev`: claimed first, its id saved before anything else. After a lost answer LinkedIn is asked
    /// whether it is there; when it can't say, a person checks. Its id comes back in `id`.
    #[allow(clippy::too_many_arguments)]
    pub async fn make_once(
        &self,
        company: &str,
        kind: &str,
        target: &str,
        rev: &str,
        what: &str,
        path: &str,
        body: &Value,
    ) -> R<LiResponse> {
        let key = Key::new(company, kind, target, rev);
        let who = Who::approval(None, target);
        let made = |id: String| LiResponse {
            status: 201,
            body: Value::Null,
            id: Some(id),
        };
        for again in [true, false] {
            let mut said: Option<Fail> = None;
            let a = effects::act(&self.db, &key, &who, what, body, |_| async {
                match self.post(company, path, body).await {
                    Ok(r) => match r.id.filter(|i| !i.is_empty()) {
                        Some(id) => Ok((Some(id), Value::Null)),
                        None => Err(effects::Fail::Uncertain("LinkedIn gave no id".into())),
                    },
                    Err(e) => {
                        let f = match &e {
                            Fail::LinkedIn { code, message, .. } if code == NOT_SENT => {
                                effects::Fail::Refused(message.clone())
                            }
                            Fail::LinkedIn {
                                status, message, ..
                            } => effects::Fail::from_http(*status, message.clone()),
                            e => effects::Fail::Refused(e.message()),
                        };
                        said = Some(e);
                        Err(f)
                    }
                }
            })
            .await?;
            let open = match a {
                Act::Did(Some(id), _) => return Ok(made(id)),
                Act::Already(Saved {
                    result_id: Some(id),
                    ..
                }) => return Ok(made(id)),
                // A person said it went out, but its id was never seen.
                Act::Already(s) => Some(s),
                Act::Refused(w) => return Err(said.unwrap_or_else(|| Fail::abm(422, w))),
                Act::Busy => return Err(Fail::abm(409, a.why())),
                Act::Did(None, _) | Act::Uncertain(_) => {
                    effects::open_for(&self.db, company, kind, target).await?
                }
            };
            let Some(x) = open else {
                return Err(Fail::abm(409, CHECK));
            };
            match self.find_made(company, path, &x).await {
                Found::Yes(id) => {
                    if x.state == "done" {
                        sqlx::query("update external_actions set result_id = $2 where id::text = $1 and result_id is null")
                            .bind(&x.id)
                            .bind(&id)
                            .execute(&self.db)
                            .await?;
                    } else {
                        effects::settle_found(&self.db, company, &x.id, Some(&id), &Value::Null)
                            .await?;
                    }
                    if x.input["name"] == body["name"] {
                        return Ok(made(id));
                    }
                }
                Found::No if again && x.state != "done" && x.age > effects::SETTLE_SECONDS => {
                    effects::settle_not_found(&self.db, company, &x.id).await?;
                }
                _ if x.state == "done" => {
                    return Err(Fail::abm(
                        409,
                        "LinkedIn has this one, but its link was lost. Delete it in Campaign Manager, then make a new campaign here",
                    ));
                }
                _ => return Err(Fail::abm(409, CHECK)),
            }
        }
        Err(Fail::abm(409, CHECK))
    }

    /// Ask LinkedIn for the thing a lost answer was about: same name (a creative: same post), made since the claim.
    async fn find_made(&self, company: &str, path: &str, x: &Saved) -> Found {
        let creative = path.ends_with("/creatives");
        let q = if creative {
            format!(
                "q=criteria&campaigns=List({})&pageSize=100",
                super::util::encode_uri_component(x.input["campaign"].as_str().unwrap_or(""))
            )
        } else if path.ends_with("/adCampaigns") || path.ends_with("/adCampaignGroups") {
            "q=search&pageSize=1000".to_owned()
        } else {
            return Found::CantSay;
        };
        let Ok(r) = self.get(company, path, &q).await else {
            return Found::CantSay;
        };
        let Some(list) = r.body["elements"].as_array() else {
            return Found::CantSay;
        };
        // LinkedIn's clock and ours may differ a little.
        let since = now_ms() as f64 - (x.age as f64 + 90.) * 1000.;
        let hit = list.iter().find(|e| {
            let at = if creative {
                super::util::js_num(&e["createdAt"])
            } else {
                super::util::js_num(&e["changeAuditStamps"]["created"]["time"])
            };
            let same = if creative {
                e["content"]["reference"] == x.input["content"]["reference"]
            } else {
                e["name"] == x.input["name"]
            };
            same && at >= since
        });
        match hit {
            Some(e) => Found::Yes(js_str(&e["id"])),
            None if list.len() < if creative { 100 } else { 1000 } => Found::No,
            None => Found::CantSay,
        }
    }

    /// POST … with X-RestLi-Method: PARTIAL_UPDATE and `{ patch: { $set } }`.
    pub async fn patch(&self, company: &str, path: &str, set: Value) -> R<LiResponse> {
        self.call(
            company,
            "POST",
            path,
            None,
            Some(&json!({ "patch": { "$set": set } })),
            Some("PARTIAL_UPDATE"),
        )
        .await
    }

    /// Ad accounts the member can see (adAccountUsers?q=authenticatedUser), with name, currency and Company Page.
    pub async fn list_ad_accounts(&self, company: &str) -> R<Vec<AdAccount>> {
        let users = self
            .get(company, "/adAccountUsers", "q=authenticatedUser")
            .await?;
        let els = users.body["elements"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut out = vec![];
        for u in els.iter().take(25) {
            let urn = s_or(&u["account"], "");
            let id = id_of(&urn);
            let a = match self
                .call(
                    company,
                    "GET",
                    &format!("/adAccounts/{id}"),
                    None,
                    None,
                    None,
                )
                .await
            {
                Ok(r) => {
                    if r.body.is_null() {
                        json!({})
                    } else {
                        r.body
                    }
                }
                Err(e) if e.is_abm() => return Err(e),
                Err(_) => json!({}),
            };
            let role = u["role"].clone();
            out.push(AdAccount {
                id: id.clone(),
                urn: u["account"].clone(),
                name: if a["name"].is_null() {
                    format!("Ad account {id}")
                } else {
                    js_str(&a["name"])
                },
                can_write: role.as_str().is_some_and(|r| WRITE_ROLES.contains(&r)),
                role,
                currency: if a["currency"].is_null() {
                    "USD".into()
                } else {
                    js_str(&a["currency"])
                },
                status: s_or(&a["status"], ""),
                reference: a["reference"].clone(),
                test: super::util::truthy(&a["test"]),
            });
        }
        Ok(out
            .into_iter()
            .filter(|a| a.status.is_empty() || a.status == "ACTIVE")
            .collect())
    }

    /// Pick the ad account campaigns go into. Needs a role that can create campaigns; Development tier caps us at 5.
    pub async fn pick_ad_account(&self, company: &str, ad_account: &str) -> R<AdAccount> {
        let id: String = ad_account.chars().filter(char::is_ascii_digit).collect();
        let Some(a) = self
            .list_ad_accounts(company)
            .await?
            .into_iter()
            .find(|x| x.id == id)
        else {
            return Err(Fail::abm(404, "That ad account isn't on your LinkedIn"));
        };
        if self.read_only(&id) {
            return Err(Fail::abm(403, "That ad account is read-only for ABM"));
        }
        if !a.can_write {
            return Err(Fail::abm(
                422,
                "You can only view that ad account. Ask its admin to make you a Campaign Manager.",
            ));
        }
        if !self.standard {
            let used: Vec<String> = sqlx::query_scalar(
                "select distinct ad_account_id from abm_linkedin where status <> 'off' and ad_account_id is not null and company_id <> $1",
            )
            .bind(company)
            .fetch_all(&self.db)
            .await?;
            if !used.contains(&id) && used.len() as i64 >= DEV_TIER_LIMIT {
                return Err(Fail::code(
                    409,
                    "LinkedIn ads are full for now · ask your GTM Engineers team",
                    "tier_full",
                ));
            }
        }
        let org = a
            .reference
            .as_str()
            .filter(|r| is_org_urn(r))
            .map(str::to_owned);
        sqlx::query("update abm_linkedin set ad_account_id = $2, ad_account_name = $3, ad_account_role = $4, currency = $5, org_urn = $6, updated_at = now() where company_id = $1")
            .bind(company)
            .bind(&a.id)
            .bind(super::util::cut(&a.name, 200))
            .bind(a.role.as_str())
            .bind(&a.currency)
            .bind(org)
            .execute(&self.db)
            .await?;
        // Its numbers start flowing into the warehouse (errors ignored, as Node).
        let _ = crate::wh::link::sync_warehouse(&self.db, company).await;
        Ok(a)
    }

    pub async fn disconnect(&self, company: &str) -> R<()> {
        sqlx::query("update abm_linkedin set status = 'off', sealed = null, updated_at = now() where company_id = $1")
            .bind(company)
            .execute(&self.db)
            .await?;
        let _ = crate::wh::link::sync_warehouse(&self.db, company).await;
        Ok(())
    }

    /// What Settings and the Ads screens show. Never a token.
    pub async fn status(&self, company: &str, accounts: bool, staff: bool) -> R<Value> {
        let r = self.row(company).await?;
        let connected = r
            .as_ref()
            .is_some_and(|r| r.status != "off" && r.sealed.is_some());
        let mut list: Option<Vec<Value>> = None;
        let mut list_err: Option<String> = None;
        if connected && r.as_ref().is_some_and(|r| r.status == "active") && accounts {
            match self.list_ad_accounts(company).await {
                Ok(xs) => {
                    list = Some(
                        xs.into_iter()
                            .map(|mut x| {
                                if self.read_only(&x.id) {
                                    x.can_write = false;
                                }
                                x.json()
                            })
                            .collect(),
                    );
                }
                Err(e) => {
                    list_err = Some(if e.is_abm() || e.is_li() {
                        e.message()
                    } else {
                        "Couldn't read your ad accounts".into()
                    })
                }
            }
        }
        let after = self.row(company).await?;
        let used: Option<i64> = if self.standard {
            None
        } else {
            Some(
                sqlx::query_scalar("select count(distinct ad_account_id)::int8 from abm_linkedin where status <> 'off' and ad_account_id is not null")
                    .fetch_one(&self.db)
                    .await?,
            )
        };
        let state = if !connected {
            "not_connected"
        } else if after.as_ref().is_some_and(|a| a.status == "reconnect") {
            "reconnect"
        } else if after
            .as_ref()
            .and_then(|a| a.ad_account_id.as_ref())
            .is_none()
        {
            "pick_account"
        } else {
            "ready"
        };
        let ad_account = match after.as_ref() {
            Some(a) if a.ad_account_id.is_some() => json!({
                "id": a.ad_account_id, "name": a.ad_account_name, "role": a.ad_account_role, "currency": a.currency, "page": a.org_urn,
            }),
            _ => Value::Null,
        };
        let expires_soon = after
            .as_ref()
            .and_then(|a| a.expires_ms)
            .is_some_and(|e| e - now_ms() < 7 * DAY);
        let error = match after.as_ref() {
            Some(a) if a.status == "reconnect" => json!(a.last_error),
            _ => json!(list_err),
        };
        let mut tier = serde_json::Map::new();
        tier.insert(
            "name".into(),
            json!(if self.standard {
                "standard"
            } else {
                "development"
            }),
        );
        tier.insert(
            "limit".into(),
            if self.standard {
                Value::Null
            } else {
                json!(DEV_TIER_LIMIT)
            },
        );
        if staff {
            tier.insert("used".into(), json!(used));
        }
        let mut o = serde_json::Map::new();
        o.insert(
            "configured".into(),
            json!(
                self.configured()
                    || crate::connections::own_apps::app_for(&self.db, company, "linkedin")
                        .await
                        .is_some()
            ),
        );
        o.insert("connected".into(), json!(connected));
        o.insert("state".into(), json!(state));
        o.insert("adAccount".into(), ad_account);
        o.insert("expiresSoon".into(), json!(expires_soon));
        o.insert(
            "connectedBy".into(),
            json!(after.as_ref().and_then(|a| a.connected_by.clone())),
        );
        o.insert("error".into(), error);
        if let Some(l) = list {
            o.insert("accounts".into(), Value::Array(l));
        }
        o.insert("tier".into(), Value::Object(tier));
        Ok(Value::Object(o))
    }
}

pub fn is_org_urn(s: &str) -> bool {
    s.strip_prefix("urn:li:organization:")
        .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

fn strip_bearer(s: &str) -> String {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"Bearer\s+\S+").expect("re"));
    RE.replace_all(s, "").into_owned()
}

fn subtle_eq(a: &[u8], b: &[u8]) -> u8 {
    let mut d = 0u8;
    for (x, y) in a.iter().zip(b) {
        d |= x ^ y;
    }
    u8::from(d == 0)
}
