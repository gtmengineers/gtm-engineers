//! Publish to Meta with the customer's own key (Node `meta/publish.ts`).
//! Connect: they paste a system-user key; we check it with Meta (who, permissions, expiry, ad accounts), seal it, and
//! they pick the ad account, Page and Pixel. Changes are rows in ad_writes, run by the worker one at a time per company.
//! Ads go up PAUSED. Turning an ad on, or raising a budget, waits for a person. Meta's "too many requests" answers wait
//! 5, 15, then 60 minutes; anything else fails with Meta's own message.

use gtm_db::effects::{self, Claim, Fail, Key, Ticket, Who};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::time::Duration;

pub const CTAS: &[&str] = &[
    "LEARN_MORE",
    "SIGN_UP",
    "DOWNLOAD",
    "GET_QUOTE",
    "CONTACT_US",
    "BOOK_NOW",
    "SUBSCRIBE",
    "APPLY_NOW",
    "REQUEST_TIME",
];
const NEEDED: &[&str] = &["ads_management"];
/// Meta's own "slow down" answers (app, account and business-use-case limits).
const RATE: &[i64] = &[
    4, 17, 32, 613, 80000, 80001, 80002, 80003, 80004, 80005, 80006, 80008, 80014,
];
const BACKOFF: &[i32] = &[5, 15, 60];

#[derive(Debug, Clone)]
pub struct MetaError {
    pub message: String,
    pub code: Option<i64>,
    pub waitable: bool,
    /// Meta may have done it: the answer was lost.
    pub unsure: bool,
}
impl MetaError {
    pub fn say(m: impl Into<String>) -> Self {
        MetaError {
            message: m.into(),
            code: None,
            waitable: false,
            unsure: false,
        }
    }
}
impl std::fmt::Display for MetaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl From<sqlx::Error> for MetaError {
    fn from(e: sqlx::Error) -> Self {
        MetaError::say(format!("Database error: {e}"))
    }
}
pub type Result<T> = std::result::Result<T, MetaError>;

/// One change in Meta: its `ad_writes` id is the target.
pub const WRITE_KIND: &str = "meta.write";

/// In place of a sealed key: the company signed in to Meta with one click (its `meta-ads` connection).
const SIGNED_IN: &str = "signed-in";

/// What a company's Meta token seal is tied to (its `meta_access` row).
pub fn ctx(company: &str) -> String {
    format!("meta_access|{}", company.to_ascii_lowercase())
}

/// Where Meta is, how keys are sealed, and where pictures are read from.
#[derive(Clone)]
pub struct Meta {
    pub db: PgPool,
    pub graph: String,
    pub version: String,
    /// The sealing keys (sealed secrets v2 from GEN_KEYS_SECRET, X_TOKEN_KEY or SEAL_MASTER_KEY); not ready = key
    /// storage isn't set up.
    pub key: gtm_auth::sealed::Keys,
    pub files: gtm_files::Store,
}

impl Meta {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Meta {
            db,
            graph: get("META_GRAPH_URL")
                .unwrap_or_else(|| "https://graph.facebook.com".into())
                .trim_end_matches('/')
                .to_owned(),
            version: get("META_GRAPH_VERSION").unwrap_or_else(|| "v26.0".into()),
            key: gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Meta),
            files: gtm_files::Store::from_env(),
        }
    }

    /// The company's token is tied to its `meta_access` row.
    fn seal(&self, company: &str, v: &str) -> Result<String> {
        self.key
            .seal(&ctx(company), v.as_bytes())
            .map_err(|e| match e {
                gtm_auth::sealed::SealError::NotSetUp => {
                    MetaError::say("Key storage isn't set up yet")
                }
                gtm_auth::sealed::SealError::Failed => MetaError::say("Couldn't seal the key"),
            })
    }
    fn unseal(&self, company: &str, s: &str) -> Result<String> {
        if s == SIGNED_IN {
            return Ok(format!("{SIGNED_IN}:{company}"));
        }
        self.key
            .open_text(&ctx(company), s)
            .ok_or_else(|| MetaError::say("Meta stopped accepting this key · paste a new one"))
    }

    /// One Graph API call: GET puts params in the query, POST sends a form; non-string values go as JSON.
    pub async fn graph(
        &self,
        token: &str,
        method: &str,
        path: &str,
        params: &[(&str, Value)],
    ) -> Result<Value> {
        let url = format!("{}/{}/{}", self.graph, self.version, path);
        if let Some(company) = token
            .strip_prefix(SIGNED_IN)
            .and_then(|t| t.strip_prefix(':'))
        {
            return self.through_sign_in(company, method, url, params).await;
        }
        let mut pairs: Vec<(String, String)> = params
            .iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| {
                (
                    (*k).to_owned(),
                    v.as_str().map_or_else(|| v.to_string(), str::to_owned),
                )
            })
            .collect();
        pairs.push(("access_token".into(), token.to_owned()));
        let c = gtm_providers::http_builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| MetaError::say(e.to_string()))?;
        let req = if method == "GET" {
            c.get(&url).query(&pairs)
        } else {
            c.post(&url).form(&pairs)
        };
        let r = req.send().await.map_err(|e| MetaError {
            unsure: method != "GET" && !e.is_connect(),
            ..MetaError::say("Meta couldn't be reached · try again")
        })?;
        let status = r.status().as_u16();
        let j: Value = r.json().await.unwrap_or_else(|_| json!({}));
        Self::answer(method, status, j)
    }

    /// The same call through the one-click sign-in, which adds the key on the way. A change is sent once.
    async fn through_sign_in(
        &self,
        company: &str,
        method: &str,
        endpoint: String,
        params: &[(&str, Value)],
    ) -> Result<Value> {
        let given = params.iter().filter(|(_, v)| !v.is_null());
        let mut r = gtm_connections::proxy::Req {
            endpoint,
            method: Some(method.to_owned()),
            ..Default::default()
        };
        if method == "GET" {
            r.query = given
                .map(|(k, v)| {
                    (
                        (*k).to_owned(),
                        v.as_str().map_or_else(|| v.to_string(), str::to_owned),
                    )
                })
                .collect();
        } else {
            r.body = Some(Value::Object(
                given.map(|(k, v)| ((*k).to_owned(), v.clone())).collect(),
            ));
        }
        let base = gtm_connections::composio::Client::base_from_env();
        let raw = gtm_connections::proxy::proxy_raw(&self.db, &base, company, "meta-ads", &r)
            .await
            .map_err(|e| match e.status {
                404 | 409 => MetaError::say("Meta signed us out · connect it again"),
                s => MetaError {
                    unsure: method != "GET" && s != 424,
                    ..MetaError::say("Meta couldn't be reached · try again")
                },
            })?;
        Self::answer(method, raw.status, raw.data)
    }

    fn answer(method: &str, status: u16, j: Value) -> Result<Value> {
        if !(200..300).contains(&status) || j.get("error").is_some_and(|e| !e.is_null()) {
            let e = &j["error"];
            let msg = e["error_user_msg"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| e["message"].as_str().filter(|s| !s.is_empty()))
                .map_or_else(|| format!("Meta answered {status}"), str::to_owned);
            let code = e["code"].as_i64();
            return Err(MetaError {
                message: msg.chars().take(300).collect(),
                code,
                waitable: code.is_some_and(|c| RATE.contains(&c)) || status == 429,
                unsure: method != "GET" && (status >= 500 || status == 408),
            });
        }
        // Meta confirms every change with an id or "success": an answer without either isn't a yes.
        let read = j
            .as_object()
            .is_some_and(|o| method == "GET" || !o.is_empty());
        if !read {
            return Err(MetaError {
                unsure: method != "GET",
                ..MetaError::say("Meta's answer couldn't be read")
            });
        }
        Ok(j)
    }

    async fn row(&self, company: &str) -> Result<Option<Value>> {
        Ok(
            sqlx::query_scalar("select to_jsonb(m) from meta_access m where company_id::text = $1")
                .bind(company)
                .fetch_optional(&self.db)
                .await?,
        )
    }

    /// The connection, ready for changes (account and Page picked), with its key.
    async fn ready(&self, company: &str) -> Result<(Value, String)> {
        let r = self
            .row(company)
            .await?
            .ok_or_else(|| MetaError::say("Connect Meta Ads first (Connections → Meta Ads)"))?;
        if r["status"] != "ok" || r["ad_account_id"].is_null() || r["page_id"].is_null() {
            return Err(MetaError::say(
                "Pick the ad account and Page first (Connections → Meta Ads)",
            ));
        }
        let token = self.unseal(company, r["sealed"].as_str().unwrap_or(""))?;
        Ok((r, token))
    }
    pub async fn connection(&self, company: &str) -> Result<Value> {
        Ok(self.ready(company).await?.0)
    }
    /// A call with the company's own key (the media buyer and the Conversions API use this).
    pub async fn call(
        &self,
        company: &str,
        method: &str,
        path: &str,
        params: &[(&str, Value)],
    ) -> Result<Value> {
        let (_, token) = self.ready(company).await?;
        self.graph(&token, method, path, params).await
    }

    pub async fn view(&self, company: &str) -> Result<Value> {
        let Some(r) = self.row(company).await? else {
            return Ok(json!({ "connected": false }));
        };
        let some = |k: &str, v: Value| if r[k].is_null() { Value::Null } else { v };
        Ok(json!({
            "connected": true, "signedIn": r["sealed"] == SIGNED_IN, "status": r["status"], "last4": r["last4"], "metaUser": r["meta_user"], "expiresAt": r["expires_at"], "scopes": r["scopes"],
            "adAccount": some("ad_account_id", json!({ "id": r["ad_account_id"], "name": r["ad_account_name"], "currency": r["currency"] })),
            "page": some("page_id", json!({ "id": r["page_id"], "name": r["page_name"] })),
            "pixel": some("pixel_id", json!({ "id": r["pixel_id"], "name": r["pixel_name"] })),
            "dailyCapUsd": num(&r["daily_cap_usd"]), "lastError": r["last_error"],
        }))
    }

    async fn ad_accounts(&self, token: &str) -> Result<Vec<Value>> {
        let j = self
            .graph(
                token,
                "GET",
                "me/adaccounts",
                &[
                    ("fields", json!("id,name,account_status,currency")),
                    ("limit", json!("100")),
                ],
            )
            .await?;
        Ok(j["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["account_status"] == 1)
            .map(
                |a| json!({ "id": id_str(&a["id"]), "name": a["name"], "currency": a["currency"] }),
            )
            .collect())
    }

    /// Signed in with one click: the ad account and Page are picked next. Signing in again keeps what was picked.
    pub async fn connect_signed_in(&self, company: &str) -> Result<()> {
        let token = format!("{SIGNED_IN}:{company}");
        let me = self
            .graph(&token, "GET", "me", &[("fields", json!("id,name"))])
            .await?;
        sqlx::query(
            "insert into meta_access (company_id, sealed, last4, meta_user, scopes, status, checked_at, connected_at)
             values ($1::uuid, $2, '', $3, '{}', 'choose', now(), now())
             on conflict (company_id) do update set sealed = excluded.sealed, last4 = '', meta_user = excluded.meta_user, scopes = '{}', expires_at = null,
               status = case when meta_access.ad_account_id is not null and meta_access.page_id is not null and meta_access.meta_user is not distinct from excluded.meta_user then 'ok' else 'choose' end,
               ad_account_id = case when meta_access.meta_user is not distinct from excluded.meta_user then meta_access.ad_account_id end,
               page_id = case when meta_access.meta_user is not distinct from excluded.meta_user then meta_access.page_id end,
               pixel_id = case when meta_access.meta_user is not distinct from excluded.meta_user then meta_access.pixel_id end,
               checked_at = now(), connected_at = now(), last_error = null",
        )
        .bind(company)
        .bind(SIGNED_IN)
        .bind(me["name"].as_str())
        .execute(&self.db)
        .await?;
        Ok(())
    }

    /// Check a pasted key with Meta, then keep it sealed. Returns the ad accounts it can manage, to pick from.
    pub async fn connect(&self, company: &str, raw: &str, who: &str) -> Result<Value> {
        let token: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
        if !(token.starts_with("EAA")
            && token.len() >= 43
            && token[3..].chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err(MetaError::say(
                "That doesn't look like a whole Meta access key · copy the full key, it starts with EAA",
            ));
        }
        let dbg = self
            .graph(
                &token,
                "GET",
                "debug_token",
                &[("input_token", json!(token))],
            )
            .await?["data"]
            .clone();
        if dbg["is_valid"] == false {
            return Err(MetaError::say(
                "Meta says this key isn't valid · make a new one",
            ));
        }
        let scopes: Vec<String> = dbg["scopes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect();
        let missing: Vec<&str> = NEEDED
            .iter()
            .copied()
            .filter(|n| !scopes.iter().any(|s| s == n))
            .collect();
        if !missing.is_empty() {
            return Err(MetaError::say(format!(
                "This key is missing {} · tick it when you generate the key",
                missing.join(", ")
            )));
        }
        let me = self
            .graph(&token, "GET", "me", &[("fields", json!("id,name"))])
            .await?;
        let accounts = self.ad_accounts(&token).await?;
        if accounts.is_empty() {
            return Err(MetaError::say(
                "This key can't manage any ad account · in Business Settings, give the system user your ad account",
            ));
        }
        let expires = dbg["expires_at"]
            .as_i64()
            .filter(|e| *e > 0)
            .and_then(|e| chrono::DateTime::from_timestamp(e, 0));
        sqlx::query(
            "insert into meta_access (company_id, sealed, last4, meta_user, scopes, expires_at, status, checked_at, connected_by, connected_at, last_error)
             values ($1::uuid,$2,$3,$4,$5,$6,'choose',now(),$7,now(),null)
             on conflict (company_id) do update set sealed = excluded.sealed, last4 = excluded.last4, meta_user = excluded.meta_user, scopes = excluded.scopes,
               expires_at = excluded.expires_at, status = 'choose', checked_at = now(), connected_by = excluded.connected_by, connected_at = now(), last_error = null,
               ad_account_id = null, ad_account_name = null, currency = null, page_id = null, page_name = null, pixel_id = null, pixel_name = null",
        )
        .bind(company)
        .bind(self.seal(company, &token)?)
        .bind(&token[token.len() - 4..])
        .bind(me["name"].as_str())
        .bind(&scopes)
        .bind(expires)
        .bind(who)
        .execute(&self.db)
        .await?;
        Ok(
            json!({ "accounts": accounts, "metaUser": me["name"], "expiresAt": expires.map(|e| e.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)) }),
        )
    }

    async fn token(&self, company: &str) -> Result<String> {
        let sealed: Option<String> =
            sqlx::query_scalar("select sealed from meta_access where company_id::text = $1")
                .bind(company)
                .fetch_optional(&self.db)
                .await?;
        self.unseal(
            company,
            &sealed
                .ok_or_else(|| MetaError::say("Connect Meta Ads first (Connections → Meta Ads)"))?,
        )
    }

    /// What can be picked: ad accounts; and for one account, its Pages (that can run its ads) and Pixels.
    pub async fn options(&self, company: &str, ad_account: Option<&str>) -> Result<Value> {
        let token = self.token(company).await?;
        let accounts = self.ad_accounts(&token).await?;
        let Some(acc) = ad_account else {
            return Ok(json!({ "accounts": accounts }));
        };
        if !accounts.iter().any(|a| a["id"] == acc) {
            return Err(MetaError::say("This key can't manage that ad account"));
        }
        let list = |j: Value| -> Vec<Value> {
            j["data"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| json!({ "id": id_str(&p["id"]), "name": p["name"] }))
                .collect()
        };
        let (pp, px) = (
            format!("{}/promote_pages", act(acc)),
            format!("{}/adspixels", act(acc)),
        );
        let (pq, xq) = (
            [("fields", json!("id,name")), ("limit", json!("100"))],
            [("fields", json!("id,name")), ("limit", json!("50"))],
        );
        let (pages, pixels) = tokio::join!(
            self.graph(&token, "GET", &pp, &pq),
            self.graph(&token, "GET", &px, &xq)
        );
        Ok(
            json!({ "accounts": accounts, "pages": list(pages?), "pixels": pixels.map(list).unwrap_or_default() }),
        )
    }

    pub async fn choose(
        &self,
        company: &str,
        ad_account: &str,
        page: &str,
        pixel: Option<&str>,
        cap: Option<f64>,
    ) -> Result<Value> {
        let o = self.options(company, Some(ad_account)).await?;
        let a = o["accounts"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["id"] == ad_account)
            .cloned()
            .unwrap_or_default();
        let pg = o["pages"].as_array().into_iter().flatten().find(|p| p["id"] == page).cloned().ok_or_else(|| MetaError::say("That Page can't run this ad account's ads · in Business Settings, give the system user the Page"))?;
        let px = match pixel {
            Some(id) => Some(
                o["pixels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["id"] == id)
                    .cloned()
                    .ok_or_else(|| MetaError::say("That Pixel isn't on this ad account"))?,
            ),
            None => None,
        };
        let cap = cap.map(|c| c.clamp(1., 100_000.));
        sqlx::query(
            "update meta_access set ad_account_id = $2, ad_account_name = $3, currency = $4, page_id = $5, page_name = $6, pixel_id = $7, pixel_name = $8,
             daily_cap_usd = $9, status = 'ok', last_error = null, checked_at = now() where company_id::text = $1",
        )
        .bind(company)
        .bind(a["id"].as_str())
        .bind(a["name"].as_str())
        .bind(a["currency"].as_str())
        .bind(pg["id"].as_str())
        .bind(pg["name"].as_str())
        .bind(px.as_ref().and_then(|p| p["id"].as_str()))
        .bind(px.as_ref().and_then(|p| p["name"].as_str()))
        .bind(cap)
        .execute(&self.db)
        .await?;
        self.view(company).await
    }

    pub async fn disconnect(&self, company: &str) -> Result<Value> {
        sqlx::query("delete from meta_access where company_id::text = $1")
            .bind(company)
            .execute(&self.db)
            .await?;
        sqlx::query("update ad_writes set status = 'declined', error = 'Meta was disconnected', done_at = now() where company_id::text = $1 and status in ('queued','needs_approval')")
            .bind(company)
            .execute(&self.db)
            .await?;
        Ok(json!({ "ok": true }))
    }

    pub async fn ad_sets(&self, company: &str) -> Result<Value> {
        let (row, token) = self.ready(company).await?;
        let j = self
            .graph(
                &token,
                "GET",
                &format!(
                    "{}/adsets",
                    act(row["ad_account_id"].as_str().unwrap_or(""))
                ),
                &[
                    (
                        "fields",
                        json!(
                            "id,name,status,effective_status,daily_budget,campaign{name,objective}"
                        ),
                    ),
                    ("limit", json!("100")),
                ],
            )
            .await?;
        Ok(j["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| {
                let status = if s["effective_status"].is_null() { &s["status"] } else { &s["effective_status"] };
                json!({ "id": id_str(&s["id"]), "name": s["name"], "status": status, "daily_budget": num(&s["daily_budget"]).as_f64().map(|b| b / 100.), "campaign": s["campaign"]["name"], "objective": s["campaign"]["objective"] })
            })
            .collect())
    }

    async fn insert_write(
        &self,
        company: &str,
        kind: &str,
        payload: &Value,
        status: &str,
        who: &str,
        via: &str,
    ) -> Result<String> {
        Ok(sqlx::query_scalar("insert into ad_writes (company_id, platform, kind, payload, status, requested_by, via) values ($1::uuid,'meta',$2,$3,$4,$5,$6) returning id::text")
            .bind(company)
            .bind(kind)
            .bind(payload)
            .bind(status)
            .bind(who)
            .bind(via)
            .fetch_one(&self.db)
            .await?)
    }

    /// A picture's state in the company's Creatives (Make an ad): approved, draft, or not there (discarded or never
    /// made).
    async fn made_state(&self, company: &str, key: &str) -> Result<Option<&'static str>> {
        let doc: Option<Value> = sqlx::query_scalar(
            "select doc from company_state where company_id::text = $1 and key = 'gtm'",
        )
        .bind(company)
        .fetch_optional(&self.db)
        .await?;
        let made = doc
            .as_ref()
            .and_then(|d| d["creatives"]["made"].as_array())
            .and_then(|l| l.iter().find(|x| x["key"].as_str() == Some(key)))
            .cloned();
        Ok(made.map(|m| {
            if m["state"] == "approved" {
                "approved"
            } else {
                "draft"
            }
        }))
    }

    /// Ask for a paused ad upload. Queued straight away: nothing is shown to anyone until a person turns it on.
    pub async fn ask_upload(
        &self,
        company: &str,
        a: &Value,
        who: &str,
        via: &str,
    ) -> Result<Value> {
        self.ready(company).await?;
        let mut a = a.as_object().cloned().unwrap_or_default();
        if let Some(cid) = a
            .get("creativeId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            let c: Option<(Option<String>, String)> = sqlx::query_as("select asset_key, status from creatives where id::text = $1 and company_id::text = $2").bind(cid).bind(company).fetch_optional(&self.db).await?;
            match c {
                Some((Some(k), s)) if ["made", "approved"].contains(&s.as_str()) => {
                    a.insert("imageKey".into(), json!(k));
                }
                _ => return Err(MetaError::say("Pick a finished picture of this company's")),
            }
        }
        let text = |k: &str, max: usize| {
            a.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .chars()
                .take(max)
                .collect::<String>()
        };
        let (headline, primary) = (text("headline", 255), text("primaryText", 2000));
        if headline.is_empty() || primary.is_empty() {
            return Err(MetaError::say("Give the ad a headline and primary text"));
        }
        let link = reqwest::Url::parse(a.get("link").and_then(Value::as_str).unwrap_or(""))
            .map_err(|_| MetaError::say("The link must be a full https:// address"))?;
        if link.scheme() != "https" {
            return Err(MetaError::say("The link must start with https://"));
        }
        // From the app the picture must be approved in Creatives (only the button checked before).
        let by_creative = a
            .get("creativeId")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty());
        if !by_creative && via == "app" {
            let k = a.get("imageKey").and_then(Value::as_str).unwrap_or("");
            if self.made_state(company, k).await? != Some("approved") {
                return Err(MetaError::say("Approve this ad in Creatives first"));
            }
            a.insert("fromApproved".into(), json!(true));
        }
        let key = a
            .get("imageKey")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let own: String = company
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !image_key_ok(&key) || !key.starts_with(&format!("ads/{own}/")) {
            return Err(MetaError::say(
                "Pick one of this company's ad pictures (Approved creatives)",
            ));
        }
        let cta = a
            .get("cta")
            .and_then(Value::as_str)
            .filter(|c| CTAS.contains(c))
            .unwrap_or("LEARN_MORE")
            .to_owned();
        let set = a
            .get("adSetId")
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .unwrap_or_default();
        if !digits(&set) {
            return Err(MetaError::say("Pick an ad set (meta_ad_sets lists them)"));
        }
        let name: String = a
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .unwrap_or(&headline)
            .chars()
            .take(120)
            .collect();
        a.insert("headline".into(), json!(headline));
        a.insert("primaryText".into(), json!(primary));
        a.insert("link".into(), json!(link.to_string()));
        a.insert("cta".into(), json!(cta));
        a.insert("name".into(), json!(name));
        // An AI can't say yes to its own upload: a person does, in the app.
        let state = if via == "app" {
            "queued"
        } else {
            "needs_approval"
        };
        let id = self
            .insert_write(
                company,
                "upload_paused_ad",
                &Value::Object(a),
                state,
                who,
                via,
            )
            .await?;
        Ok(
            json!({ "id": id, "status": state, "note": if via == "app" { "Uploads paused; a person turns it on in the app." } else { "Waiting for a person to approve the upload in the app. It goes up paused." } }),
        )
    }

    /// Ask to turn an ad on or pause it. From an outside AI both wait for a person.
    pub async fn ask_status(
        &self,
        company: &str,
        ad: &str,
        status: &str,
        who: &str,
        via: &str,
    ) -> Result<Value> {
        self.ready(company).await?;
        if !digits(ad) {
            return Err(MetaError::say("Give the ad's id"));
        }
        let s = if via != "app" {
            "needs_approval"
        } else {
            "queued"
        };
        let id = self
            .insert_write(
                company,
                "set_status",
                &json!({ "adId": ad, "status": status }),
                s,
                who,
                via,
            )
            .await?;
        Ok(json!({ "id": id, "status": s }))
    }

    /// The media buyer's suggestion: queued when the company lets it act alone (pausing only), else waiting.
    pub async fn propose(
        &self,
        company: &str,
        kind: &str,
        payload: &Value,
        reason: &str,
        auto: bool,
    ) -> Result<Value> {
        self.ready(company).await?;
        let mut p = payload.as_object().cloned().unwrap_or_default();
        p.insert("reason".into(), json!(reason));
        let s = if auto { "queued" } else { "needs_approval" };
        let id = self
            .insert_write(company, kind, &Value::Object(p), s, "Media buyer", "agent")
            .await?;
        Ok(json!({ "id": id, "status": s }))
    }

    /// Undo a change that was made: the opposite change, queued at once (a person asked).
    pub async fn undo(&self, company: &str, write: &str, who: &str) -> Result<Value> {
        let w: Option<Value> = sqlx::query_scalar("select to_jsonb(w) from ad_writes w where id::text = $1 and company_id::text = $2 and status = 'done'").bind(write).bind(company).fetch_optional(&self.db).await?;
        let w = w.ok_or_else(|| MetaError::say("Only a change that was made can be undone"))?;
        if w["kind"] == "set_status" {
            let back = if w["payload"]["status"] == "PAUSED" {
                "ACTIVE"
            } else {
                "PAUSED"
            };
            return self
                .ask_status(company, &id_str(&w["payload"]["adId"]), back, who, "app")
                .await;
        }
        if w["kind"] == "set_budget"
            && let Some(prev) = num(&w["result"]["prev_usd"]).as_f64()
        {
            let id = self.insert_write(company, "set_budget", &json!({ "adSetId": w["payload"]["adSetId"], "dailyBudgetUsd": prev, "reason": "Undo" }), "queued", who, "app").await?;
            return Ok(json!({ "id": id, "status": "queued" }));
        }
        Err(MetaError::say("That change can't be undone here"))
    }

    pub async fn decide(
        &self,
        company: &str,
        write: &str,
        approve: bool,
        who: &str,
    ) -> Result<Value> {
        let n = sqlx::query(
            "update ad_writes set status = $3, decided_by = $4, decided_at = now(), done_at = case when $3 = 'declined' then now() else null end
             where id::text = $1 and company_id::text = $2 and status = 'needs_approval'",
        )
        .bind(write)
        .bind(company)
        .bind(if approve { "queued" } else { "declined" })
        .bind(who)
        .execute(&self.db)
        .await?
        .rows_affected();
        if n == 0 {
            return Err(MetaError::say("That request isn't waiting any more"));
        }
        Ok(json!({ "ok": true }))
    }

    pub async fn writes(&self, company: &str, limit: i64) -> Result<Vec<Value>> {
        Ok(sqlx::query_scalar(
            "select jsonb_build_object('id', id, 'kind', kind, 'payload', payload, 'status', status, 'result', result, 'error', error, 'attempts', attempts,
               'requested_by', requested_by, 'via', via, 'decided_by', decided_by, 'created_at', created_at, 'done_at', done_at)
             from ad_writes where company_id::text = $1 order by created_at desc limit $2",
        )
        .bind(company)
        .bind(limit)
        .fetch_all(&self.db)
        .await?)
    }

    pub async fn write_status(&self, company: &str, id: &str) -> Result<Value> {
        let r: Option<Value> = sqlx::query_scalar(
            "select jsonb_build_object('id', id, 'kind', kind, 'status', status, 'result', result, 'error', error, 'attempts', attempts, 'created_at', created_at, 'done_at', done_at)
             from ad_writes where id::text = $1 and company_id::text = $2",
        )
        .bind(id)
        .bind(company)
        .fetch_optional(&self.db)
        .await
        .ok()
        .flatten();
        r.ok_or_else(|| MetaError::say("No such request"))
    }

    /// Do one change in Meta. The link gets utm_content=<request id> so results trace back to this ad.
    async fn run(&self, w: &Value) -> Result<Value> {
        let company = w["company_id"].as_str().unwrap_or("");
        let (row, token) = self.ready(company).await?;
        let acc = row["ad_account_id"].as_str().unwrap_or("").to_owned();
        let a = act(&acc);
        let p = &w["payload"];
        match w["kind"].as_str() {
            Some("upload_paused_ad") => {
                let key = p["imageKey"].as_str().unwrap_or("");
                // Unapproved or discarded in Creatives while it waited: it doesn't go up.
                if p["fromApproved"] == true
                    && self.made_state(company, key).await? != Some("approved")
                {
                    return Err(MetaError::say(
                        "Unapproved or discarded in Creatives before it uploaded, so it wasn't uploaded",
                    ));
                }
                let bytes = self
                    .files
                    .read(key)
                    .await
                    .ok_or_else(|| MetaError::say("The picture couldn't be read"))?;
                use base64::Engine;
                let img = self
                    .graph(
                        &token,
                        "POST",
                        &format!("{a}/adimages"),
                        &[(
                            "bytes",
                            json!(base64::engine::general_purpose::STANDARD.encode(bytes)),
                        )],
                    )
                    .await?;
                let hash = img["images"]
                    .as_object()
                    .and_then(|o| o.values().next())
                    .and_then(|v| v["hash"].as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| MetaError::say("Meta didn't take the picture"))?;
                let mut link = reqwest::Url::parse(p["link"].as_str().unwrap_or(""))
                    .map_err(|_| MetaError::say("The link must be a full https:// address"))?;
                let keep: Vec<(String, String)> = link
                    .query_pairs()
                    .filter(|(k, _)| k != "utm_source" && k != "utm_content")
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect();
                link.query_pairs_mut()
                    .clear()
                    .extend_pairs(keep)
                    .append_pair("utm_source", "meta")
                    .append_pair("utm_content", w["id"].as_str().unwrap_or(""));
                let link = link.to_string();
                let name = p["name"].as_str().unwrap_or("");
                let creative = self
                    .graph(&token, "POST", &format!("{a}/adcreatives"), &[
                        ("name", json!(format!("{name} · GTM Engineers"))),
                        ("object_story_spec", json!({ "page_id": row["page_id"], "link_data": { "image_hash": hash, "link": link, "message": p["primaryText"], "name": p["headline"], "call_to_action": { "type": p["cta"], "value": { "link": link } } } })),
                    ])
                    .await?;
                // Kept before the next step, so a stop here leaves a trace of what was made.
                sqlx::query("update ad_writes set result = $2 where id::text = $1")
                    .bind(w["id"].as_str())
                    .bind(json!({ "creative_id": creative["id"], "image_hash": hash }))
                    .execute(&self.db)
                    .await?;
                let ad = self
                    .graph(
                        &token,
                        "POST",
                        &format!("{a}/ads"),
                        &[
                            ("name", json!(name)),
                            ("adset_id", p["adSetId"].clone()),
                            ("creative", json!({ "creative_id": creative["id"] })),
                            ("status", json!("PAUSED")),
                        ],
                    )
                    .await?;
                let ad_id = id_str(&ad["id"]);
                if ad_id.is_empty() {
                    return Err(MetaError {
                        unsure: true,
                        ..MetaError::say("Meta didn't confirm the ad")
                    });
                }
                if let Err(e) = self.placed(w, &acc, &ad_id).await {
                    eprintln!("meta placement {ad_id}: {e}");
                }
                Ok(
                    json!({ "ad_id": ad["id"], "creative_id": creative["id"], "image_hash": hash, "link": link, "status": "PAUSED" }),
                )
            }
            Some("set_status") => {
                self.graph(
                    &token,
                    "POST",
                    &id_str(&p["adId"]),
                    &[("status", p["status"].clone())],
                )
                .await?;
                Ok(json!({ "ad_id": p["adId"], "status": p["status"] }))
            }
            Some("set_budget") => {
                // Never above the company's daily cap, whoever asked.
                let want = num(&p["dailyBudgetUsd"]).as_f64().unwrap_or(0.);
                let cap = num(&row["daily_cap_usd"]).as_f64();
                if want <= 0. {
                    return Err(MetaError::say("A budget must be more than $0"));
                }
                if let Some(c) = cap
                    && want > c
                {
                    return Err(MetaError::say(format!(
                        "${}/day is above your daily cap of ${}",
                        js(want),
                        js(c)
                    )));
                }
                let set = id_str(&p["adSetId"]);
                let cur = self
                    .graph(&token, "GET", &set, &[("fields", json!("daily_budget"))])
                    .await?;
                self.graph(
                    &token,
                    "POST",
                    &set,
                    &[(
                        "daily_budget",
                        json!(((want * 100.).round() as i64).to_string()),
                    )],
                )
                .await?;
                Ok(
                    json!({ "ad_set_id": p["adSetId"], "daily_budget_usd": want, "prev_usd": num(&cur["daily_budget"]).as_f64().map(|b| b / 100.) }),
                )
            }
            other => Err(MetaError::say(format!(
                "Unknown change {}",
                other.unwrap_or("")
            ))),
        }
    }

    /// The picture remembers where it runs: results trace back to its recipe.
    async fn placed(&self, w: &Value, acc: &str, ad_id: &str) -> Result<()> {
        if let Some(cid) = w["payload"]["creativeId"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            sqlx::query("insert into creative_placements (creative_id, platform, account_id, ad_id, utm_content) values ($1::uuid,'meta',$2,$3,$4) on conflict do nothing")
                .bind(cid)
                .bind(acc)
                .bind(ad_id)
                .bind(w["id"].as_str())
                .execute(&self.db)
                .await?;
        }
        Ok(())
    }

    fn key_of(w: &Value) -> Key {
        let id = w["id"].as_str().unwrap_or("");
        Key::new(w["company_id"].as_str().unwrap_or(""), WRITE_KIND, id, "1")
    }
    fn what_of(w: &Value) -> String {
        let p = &w["payload"];
        match w["kind"].as_str() {
            Some("upload_paused_ad") => {
                format!(
                    "Upload “{}” to Meta, paused",
                    p["name"].as_str().unwrap_or("ad")
                )
            }
            Some("set_status") if p["status"] == "ACTIVE" => {
                format!("Turn on Meta ad {}", id_str(&p["adId"]))
            }
            Some("set_status") => format!("Pause Meta ad {}", id_str(&p["adId"])),
            _ => format!(
                "Set a Meta budget to ${} a day",
                js(num(&p["dailyBudgetUsd"]).as_f64().unwrap_or(0.))
            ),
        }
    }

    /// Did Meta do it? Asked by our own mark (the ad link carries this request's id), or by the state it set.
    async fn look(&self, w: &Value) -> Result<Option<Value>> {
        let (row, token) = self.ready(w["company_id"].as_str().unwrap_or("")).await?;
        let p = &w["payload"];
        match w["kind"].as_str() {
            Some("upload_paused_ad") => {
                let id = w["id"].as_str().unwrap_or("-");
                let mut after = Value::Null;
                for _ in 0..20 {
                    let j = self
                        .graph(
                            &token,
                            "GET",
                            &format!("{}/ads", id_str(&p["adSetId"])),
                            &[
                                ("fields", json!("id,name,creative{id,object_story_spec}")),
                                ("limit", json!("100")),
                                ("after", after.clone()),
                            ],
                        )
                        .await?;
                    let list = j["data"]
                        .as_array()
                        .ok_or_else(|| MetaError::say("Meta didn't list the ads"))?;
                    if let Some(ad) = list.iter().find(|a| {
                        a["creative"]["object_story_spec"]["link_data"]["link"]
                            .as_str()
                            .is_some_and(|l| l.contains(&format!("utm_content={id}")))
                    }) {
                        let ad_id = id_str(&ad["id"]);
                        self.placed(w, row["ad_account_id"].as_str().unwrap_or(""), &ad_id)
                            .await?;
                        return Ok(Some(
                            json!({ "ad_id": ad_id, "creative_id": ad["creative"]["id"], "status": "PAUSED" }),
                        ));
                    }
                    after = j["paging"]["cursors"]["after"].clone();
                    if after.is_null() || j["paging"]["next"].is_null() {
                        return Ok(None);
                    }
                }
                Err(MetaError::say("Too many ads to look through"))
            }
            Some("set_status") => {
                let j = self
                    .graph(
                        &token,
                        "GET",
                        &id_str(&p["adId"]),
                        &[("fields", json!("status"))],
                    )
                    .await?;
                match j["status"].as_str() {
                    Some(s) if p["status"] == s => {
                        Ok(Some(json!({ "ad_id": p["adId"], "status": s })))
                    }
                    Some(_) => Ok(None),
                    None => Err(MetaError::say("Meta didn't say")),
                }
            }
            Some("set_budget") => {
                let set = id_str(&p["adSetId"]);
                let j = self
                    .graph(&token, "GET", &set, &[("fields", json!("daily_budget"))])
                    .await?;
                let now = num(&j["daily_budget"])
                    .as_f64()
                    .ok_or_else(|| MetaError::say("Meta didn't say"))?;
                let want = num(&p["dailyBudgetUsd"]).as_f64().unwrap_or(0.);
                Ok((now == (want * 100.).round())
                    .then(|| json!({ "ad_set_id": set, "daily_budget_usd": want, "prev_usd": num(&p["prevUsd"]) })))
            }
            _ => Err(MetaError::say("Unknown change")),
        }
    }

    /// Changes left mid-way (the app closed, or Meta's answer was lost) become "check first" and never hold up the
    /// queue; Meta is asked what happened, and only a clear answer settles them.
    async fn unsure_writes(&self) -> Result<()> {
        // Left running with no claim on record (from before claims): unknown too.
        let old: Vec<Value> = sqlx::query_scalar(
            "select to_jsonb(w) from ad_writes w where w.status = 'running' and exists (select 1 from workspaces c where c.id = w.company_id)
               and not exists (select 1 from external_actions x where x.company_id = w.company_id and x.kind = $1 and x.target = w.id::text)",
        )
        .bind(WRITE_KIND)
        .fetch_all(&self.db)
        .await?;
        for w in &old {
            let who = Who::approval(None, w["requested_by"].as_str().unwrap_or(""));
            if let Claim::Go(t) = effects::claim(
                &self.db,
                &Self::key_of(w),
                &who,
                &Self::what_of(w),
                &w["payload"],
            )
            .await?
            {
                effects::uncertain(&self.db, &t, "The app closed while this was going to Meta.")
                    .await?;
            }
        }
        sqlx::query(
            "update ad_writes w set status = 'unknown', error = 'It may have gone through. Check it in Ads Manager'
               from external_actions x where w.status = 'running' and x.company_id = w.company_id and x.kind = $1 and x.target = w.id::text and x.state = 'uncertain'",
        )
        .bind(WRITE_KIND)
        .execute(&self.db)
        .await?;
        let ask: Vec<(Value, String, i64)> = sqlx::query_as(
            "select to_jsonb(w), x.id::text, extract(epoch from now() - x.claimed_at)::bigint from ad_writes w
               join external_actions x on x.company_id = w.company_id and x.kind = $1 and x.target = w.id::text and x.state = 'uncertain'
              where w.status = 'unknown' and w.not_before <= now() order by w.created_at limit 5",
        )
        .bind(WRITE_KIND)
        .fetch_all(&self.db)
        .await?;
        for (w, action, age) in ask {
            let co = w["company_id"].as_str().unwrap_or("").to_owned();
            match self.look(&w).await {
                Ok(Some(v)) => {
                    effects::settle_found(&self.db, &co, &action, v["ad_id"].as_str(), &v).await?;
                    self.close(&w, Some(&v)).await?;
                }
                Ok(None) if age > effects::SETTLE_SECONDS => {
                    effects::settle_not_found(&self.db, &co, &action).await?;
                    self.close(&w, None).await?;
                }
                _ => {
                    sqlx::query("update ad_writes set not_before = now() + interval '2 minutes' where id::text = $1")
                        .bind(w["id"].as_str())
                        .execute(&self.db)
                        .await?;
                }
            }
        }
        Ok(())
    }
    async fn close(&self, w: &Value, result: Option<&Value>) -> Result<()> {
        sqlx::query(
            "update ad_writes set status = case when $2::jsonb is null then 'failed' else 'done' end, result = coalesce($2, result),
               error = case when $2::jsonb is null then 'It did not go through' end, done_at = now() where id::text = $1 and status = 'unknown'",
        )
        .bind(w["id"].as_str())
        .bind(result)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    /// The worker's minute job: one due change per company per tick, oldest first.
    pub async fn tick(&self) -> Result<Value> {
        self.unsure_writes().await?;
        let mut tx = self.db.begin().await?;
        let cand = sqlx::query(
            "select id, company_id from ad_writes where status = 'queued' and not_before <= now()
               and company_id not in (select company_id from ad_writes where status = 'running') order by created_at limit 200 for update skip locked",
        )
        .fetch_all(&mut *tx)
        .await?;
        let mut first: Vec<(uuid::Uuid, uuid::Uuid)> = vec![];
        for r in cand {
            let (id, co): (uuid::Uuid, uuid::Uuid) = (r.get("id"), r.get("company_id"));
            if !first.iter().any(|f| f.1 == co) {
                first.push((id, co));
            }
        }
        let ids: Vec<uuid::Uuid> = first.iter().map(|f| f.0).collect();
        let due: Vec<Value> = if ids.is_empty() {
            vec![]
        } else {
            sqlx::query_scalar("update ad_writes set status = 'running', attempts = attempts + 1 where id = any($1) returning to_jsonb(ad_writes)").bind(&ids).fetch_all(&mut *tx).await?
        };
        // Claimed together with its row: a stop from here on is seen as "may have gone out".
        let mut tickets: Vec<(Value, Ticket)> = vec![];
        for w in due {
            let who = Who::approval(
                None,
                w["decided_by"]
                    .as_str()
                    .or_else(|| w["requested_by"].as_str())
                    .unwrap_or(""),
            );
            let c = effects::claim_in(
                &mut tx,
                &Self::key_of(&w),
                &who,
                &Self::what_of(&w),
                &w["payload"],
            )
            .await?;
            if let Claim::Go(t) = c {
                tickets.push((w, t));
            }
        }
        tx.commit().await?;
        let (mut done, mut failed, mut waiting) = (0, 0, 0);
        for (w, t) in tickets {
            let id = w["id"].as_str().unwrap_or("").to_owned();
            match self.run(&w).await {
                Ok(result) => {
                    effects::done(&self.db, &t, result["ad_id"].as_str(), &result).await?;
                    sqlx::query("update ad_writes set status = 'done', result = $2, error = null, done_at = now() where id::text = $1").bind(&id).bind(result).execute(&self.db).await?;
                    done += 1;
                }
                Err(m) if m.unsure => {
                    effects::uncertain(&self.db, &t, &m.message).await?;
                    sqlx::query("update ad_writes set status = 'unknown', error = 'It may have gone through. Check it in Ads Manager', not_before = now() where id::text = $1")
                        .bind(&id)
                        .execute(&self.db)
                        .await?;
                    failed += 1;
                }
                Err(m) => {
                    effects::failed(&self.db, &t, &Fail::Refused(m.message.clone())).await?;
                    let attempts = w["attempts"].as_i64().unwrap_or(1);
                    if m.waitable && attempts <= BACKOFF.len() as i64 {
                        let mins = BACKOFF[usize::try_from(attempts - 1).unwrap_or(0)];
                        sqlx::query("update ad_writes set status = 'queued', error = $2, not_before = now() + make_interval(mins => $3) where id::text = $1")
                            .bind(&id)
                            .bind(format!("Meta asked us to slow down · trying again in {mins} min"))
                            .bind(mins)
                            .execute(&self.db)
                            .await?;
                        waiting += 1;
                    } else {
                        sqlx::query("update ad_writes set status = 'failed', error = $2, done_at = now() where id::text = $1").bind(&id).bind(&m.message).execute(&self.db).await?;
                        failed += 1;
                        if m.code == Some(190) {
                            sqlx::query("update meta_access set status = 'failing', last_error = 'Meta stopped accepting this key · paste a new one' where company_id::text = $1")
                                .bind(w["company_id"].as_str())
                                .execute(&self.db)
                                .await?;
                        }
                    }
                }
            }
        }
        Ok(json!({ "done": done, "failed": failed, "waiting": waiting }))
    }
}

pub fn act(id: &str) -> String {
    if id.starts_with("act_") {
        id.to_owned()
    } else {
        format!("act_{id}")
    }
}
fn digits(s: &str) -> bool {
    (5..=30).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
fn id_str(v: &Value) -> String {
    v.as_str().map_or_else(
        || {
            if v.is_null() {
                String::new()
            } else {
                v.to_string()
            }
        },
        str::to_owned,
    )
}
/// A Postgres numeric comes back from to_jsonb as a number; strings from Meta (daily_budget) too.
pub(crate) fn num(v: &Value) -> Value {
    match v {
        Value::String(s) => s.parse::<f64>().map_or(Value::Null, |f| json!(f)),
        Value::Number(_) => v.clone(),
        _ => Value::Null,
    }
}
/// A number the way JS prints it (no trailing .0).
pub(crate) fn js(x: f64) -> String {
    if x.fract() == 0. && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}
/// ads/<company>/<file>.(jpg|jpeg|png)
fn image_key_ok(k: &str) -> bool {
    let parts: Vec<&str> = k.split('/').collect();
    if parts.len() != 3 || parts[0] != "ads" {
        return false;
    }
    let ok_co = !parts[1].is_empty()
        && parts[1]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let Some((stem, ext)) = parts[2].rsplit_once('.') else {
        return false;
    };
    ok_co
        && !stem.is_empty()
        && parts[2]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && ["jpg", "jpeg", "png"].contains(&ext)
}

#[cfg(test)]
mod answers {
    use super::*;

    #[test]
    fn a_change_is_done_only_when_meta_says_so() {
        for j in [Value::Null, json!({}), json!("ok")] {
            let e = Meta::answer("POST", 200, j).expect_err("no confirmation");
            assert!(e.unsure);
        }
        assert!(Meta::answer("POST", 200, json!({ "success": true })).is_ok());
        assert!(
            !Meta::answer("GET", 200, Value::Null)
                .expect_err("nothing")
                .unsure
        );
        assert!(Meta::answer("GET", 200, json!({})).is_ok());
    }
}
