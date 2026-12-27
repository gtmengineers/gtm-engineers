//! Mail and gifts from ABM plays on the customer's own tool accounts (Node `abm-flow/mail.ts`). Postcards: Lob,
//! PostGrid or Thanks.io; handwritten cards: Thanks.io; gifts by email: Goody or Snappy. Keys sit in client_secrets,
//! are checked before saving and never leave the server. Nothing is sent until a person approved it.
//! Each tool's webhook reports delivery; its URL carries a per-company token, and every event must carry a good
//! signature from the saved signing secret (no secret saved: refused).

use super::store::{load, mutate};
use crate::abm_linkedin::util::{js_str, now_iso, now_ms, parse_ms, truthy};
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use sha2::Sha256;
use sqlx::PgPool;

pub const MAIL_APPS: &[&str] = &["lob", "postgrid", "thanks", "goody", "snappy"];
const HOOK: &str = "ABM_MAIL_WEBHOOK_TOKEN";
const GOODY_ENV: &str = "GOODY_ENV";

fn key_name(app: &str) -> &'static str {
    match app {
        "lob" => "LOB_API_KEY",
        "goody" => "GOODY_API_KEY",
        "postgrid" => "POSTGRID_API_KEY",
        "thanks" => "THANKS_API_KEY",
        _ => "SNAPPY_API_KEY",
    }
}
fn sign_name(app: &str) -> &'static str {
    match app {
        "lob" => "LOB_WEBHOOK_SECRET",
        "goody" => "GOODY_WEBHOOK_SECRET",
        "postgrid" => "POSTGRID_WEBHOOK_SECRET",
        "thanks" => "THANKS_WEBHOOK_SECRET",
        _ => "SNAPPY_WEBHOOK_SECRET",
    }
}
pub fn mail_name(app: &str) -> &'static str {
    match app {
        "lob" => "Lob",
        "goody" => "Goody",
        "postgrid" => "PostGrid",
        "thanks" => "Thanks.io",
        _ => "Snappy",
    }
}
pub fn mail_kind(kind: &str) -> &'static str {
    match kind {
        "postcard" => "Postcard",
        "card" => "Handwritten card",
        _ => "Gift",
    }
}

/// The tools' addresses. Node has them fixed; here `<TOOL>_BASE_URL` can point them at a fake.
#[derive(Clone, Debug)]
pub struct Bases {
    pub lob: String,
    pub goody_live: String,
    pub goody_test: String,
    pub postgrid: String,
    pub thanks: String,
    pub snappy: String,
}
impl Bases {
    pub fn from_env() -> Self {
        let get = |k: &str, d: &str| {
            std::env::var(k)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| d.into())
                .trim_end_matches('/')
                .to_owned()
        };
        Bases {
            lob: get("LOB_BASE_URL", "https://api.lob.com/v1"),
            goody_live: get("GOODY_BASE_URL", "https://api.ongoody.com"),
            goody_test: get("GOODY_SANDBOX_BASE_URL", "https://api.sandbox.ongoody.com"),
            postgrid: get(
                "POSTGRID_BASE_URL",
                "https://api.postgrid.com/print-mail/v1",
            ),
            thanks: get("THANKS_BASE_URL", "https://api.thanks.io/api/v2"),
            snappy: get("SNAPPY_BASE_URL", "https://api.snappy.com/public-api/v2"),
        }
    }
    fn goody(&self, env: &str) -> &str {
        if env == "test" {
            &self.goody_test
        } else {
            &self.goody_live
        }
    }
}

#[derive(Clone)]
pub struct Mail {
    pub db: PgPool,
    pub http: reqwest::Client,
    pub bases: Bases,
    pub app_url: String,
}

struct Resp {
    status: u16,
    json: Value,
}
impl Resp {
    fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    fn refused(&self) -> bool {
        self.status == 401 || self.status == 403
    }
}

fn list(j: &Value) -> Vec<Value> {
    for v in [j, &j["data"], &j["campaigns"], &j["results"]] {
        if let Some(a) = v.as_array() {
            return a.clone();
        }
    }
    vec![]
}
fn data_or_self(j: &Value) -> Vec<Value> {
    // `(j.data ?? j ?? [])`, used as an array.
    let v = if j["data"].is_null() { j } else { &j["data"] };
    v.as_array().cloned().unwrap_or_default()
}
fn err_text(j: &Value, status: u16) -> String {
    let v = [&j["error"]["message"], &j["error"], &j["message"]]
        .into_iter()
        .find(|v| !v.is_null())
        .map(|v| match v {
            Value::Object(_) => "[object Object]".to_owned(),
            x => js_str(x),
        })
        .unwrap_or_else(|| status.to_string());
    crate::abm_linkedin::util::cut(&v, 160)
}
fn names(n: &str) -> (String, Value) {
    let mut it = n.split_whitespace();
    let first = it.next().map(str::to_owned).unwrap_or_else(|| n.to_owned());
    let rest = it.collect::<Vec<_>>().join(" ");
    (
        if first.is_empty() {
            n.to_owned()
        } else {
            first
        },
        if rest.is_empty() {
            Value::Null
        } else {
            json!(rest)
        },
    )
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
/// A plain 4×6 postcard: the account's name on the front, the message on the back.
pub fn postcard_html(m: &Value, sender: &str) -> (String, String) {
    let front = format!(
        "<html><body style=\"margin:0;width:6.25in;height:4.25in;display:flex;align-items:flex-end;background:#1e3a8a;color:#fff;font-family:Helvetica,Arial,sans-serif\"><div style=\"padding:0.5in\"><div style=\"font-size:30px;font-weight:700;line-height:1.15\">For {}</div><div style=\"font-size:14px;margin-top:8px;opacity:.85\">From {}</div></div></body></html>",
        esc(&js_str(&m["to"]["company"])),
        esc(sender)
    );
    let back = format!(
        "<html><body style=\"margin:0;width:6.25in;height:4.25in;font-family:Helvetica,Arial,sans-serif\"><div style=\"width:2.9in;padding:0.4in;font-size:13px;line-height:1.45;color:#111\">{}<div style=\"margin-top:14px\">— {}</div></div></body></html>",
        esc(&js_str(&m["message"])).replace('\n', "<br>"),
        esc(sender)
    );
    (front, back)
}
fn or_undef(v: &Value) -> Value {
    if truthy(v) { v.clone() } else { Value::Null }
}
/// JSON with null members dropped (what `JSON.stringify` does with undefined).
fn clean(v: Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.into_iter()
                .filter(|(_, x)| !x.is_null())
                .map(|(k, x)| (k, clean(x)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(clean).collect()),
        x => x,
    }
}
fn failed(note: impl Into<String>) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("status".into(), json!("failed"));
    o.insert("note".into(), json!(note.into()));
    o
}
/// It may have gone out (a lost answer, a 5xx): never sent again on its own; Work asks the person to check.
fn unknown(note: impl Into<String>) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("status".into(), json!("unknown"));
    o.insert("note".into(), json!(note.into()));
    o
}
/// A tool answered with an error: its HTTP status says whether it surely didn't happen (4xx) or may have (5xx).
fn failed_http(note: impl Into<String>, status: u16) -> Map<String, Value> {
    let mut o = failed(note);
    o.insert(HTTP_STATUS.into(), json!(status));
    o
}
const HTTP_STATUS: &str = "httpStatus";
/// The external-action kind of a mailed item: a postcard, a letter, a gift.
pub const MAIL_KIND: &str = "abm.mail";
/// A send's transport error after the connection opened (a timeout, a dropped answer): it may have gone.
const UNSURE: &str = "unsure: ";

impl Mail {
    pub fn from_env(db: PgPool) -> Self {
        let app_url = std::env::var("APP_URL")
            .ok()
            .or_else(|| std::env::var("NEXT_PUBLIC_APP_URL").ok())
            .unwrap_or_else(|| "http://localhost:3300".into())
            .trim_end_matches('/')
            .to_owned();
        Mail {
            db,
            http: gtm_providers::http_builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .unwrap_or_default(),
            bases: Bases::from_env(),
            app_url,
        }
    }
    /// A saved key or the webhook token, opened (sealed secrets v2; plain rows from before are sealed the first time
    /// they're read).
    async fn secret(&self, ws: &str, name: &str) -> Result<Option<String>, sqlx::Error> {
        gtm_connections::keys::secrets::get(&self.db, ws, name).await
    }
    /// Saved sealed (None deletes); the webhook token also keeps its hash, which incoming events are matched on.
    async fn put(&self, ws: &str, name: &str, value: Option<&str>) -> Result<(), sqlx::Error> {
        match value {
            Some(v) if name == HOOK => {
                gtm_connections::keys::tokens::put(&self.db, ws, name, v).await
            }
            v => gtm_connections::keys::secrets::put(&self.db, ws, name, v).await,
        }
    }
    async fn req(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<Resp, String> {
        let mut r = self
            .http
            .request(method.parse().unwrap_or(reqwest::Method::GET), url);
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        if let Some(b) = body {
            r = r
                .header("content-type", "application/json")
                .body(clean(b.clone()).to_string());
        }
        let res = r.send().await.map_err(|_| "fetch failed".to_owned())?;
        let status = res.status().as_u16();
        let json = res.json::<Value>().await.unwrap_or(json!({}));
        Ok(Resp { status, json })
    }
    /// `req` for a send: a transport error says whether it never connected (surely not sent) or may have gone.
    async fn send_req(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: Option<&Value>,
    ) -> Result<Resp, String> {
        let mut r = self
            .http
            .request(method.parse().unwrap_or(reqwest::Method::POST), url);
        for (k, v) in headers {
            r = r.header(*k, v);
        }
        if let Some(b) = body {
            r = r
                .header("content-type", "application/json")
                .body(clean(b.clone()).to_string());
        }
        let res = r.send().await.map_err(|e| {
            if e.is_connect() {
                "fetch failed".to_owned()
            } else {
                format!("{UNSURE}no answer from the tool")
            }
        })?;
        let status = res.status().as_u16();
        let json = res.json::<Value>().await.unwrap_or(json!({}));
        Ok(Resp { status, json })
    }
    fn lob_auth(key: &str) -> Vec<(&'static str, String)> {
        vec![(
            "authorization",
            format!(
                "Basic {}",
                base64::engine::general_purpose::STANDARD.encode(format!("{key}:"))
            ),
        )]
    }
    fn bearer(key: &str) -> Vec<(&'static str, String)> {
        vec![("authorization", format!("Bearer {key}"))]
    }
    fn pg_auth(key: &str) -> Vec<(&'static str, String)> {
        vec![("x-api-key", key.to_owned())]
    }
    fn sn_auth(key: &str) -> Vec<(&'static str, String)> {
        vec![
            ("x-api-key", key.to_owned()),
            ("accept", "application/json".into()),
        ]
    }

    /// Check a key with the tool and save it. "test" or "live"; Err is a plain sentence.
    pub async fn connect_mail(
        &self,
        ws: &str,
        app: &str,
        api_key: &str,
    ) -> Result<&'static str, String> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err("Paste the API key".into());
        }
        let db = |e: sqlx::Error| e.to_string();
        let b = &self.bases;
        match app {
            "lob" => {
                if key.starts_with("test_pub_") || key.starts_with("live_pub_") {
                    return Err(
                        "That's Lob's publishable key; use the secret key (test_… or live_…)"
                            .into(),
                    );
                }
                let r = self
                    .req(
                        "GET",
                        &format!("{}/addresses?limit=1", b.lob),
                        &Self::lob_auth(key),
                        None,
                    )
                    .await?;
                if r.refused() {
                    return Err("Lob didn't accept that key".into());
                }
                if !r.ok() {
                    return Err(format!("Lob answered {} · try again", r.status));
                }
                self.put(ws, key_name("lob"), Some(key)).await.map_err(db)?;
                Ok(if key.starts_with("test_") {
                    "test"
                } else {
                    "live"
                })
            }
            "postgrid" => {
                let r = self
                    .req(
                        "GET",
                        &format!("{}/contacts?limit=1", b.postgrid),
                        &Self::pg_auth(key),
                        None,
                    )
                    .await?;
                if r.refused() {
                    return Err("PostGrid didn't accept that key".into());
                }
                if !r.ok() {
                    return Err(format!("PostGrid answered {} · try again", r.status));
                }
                self.put(ws, key_name("postgrid"), Some(key))
                    .await
                    .map_err(db)?;
                Ok(if key.starts_with("test_") {
                    "test"
                } else {
                    "live"
                })
            }
            "thanks" => {
                let r = self
                    .req(
                        "GET",
                        &format!("{}/image-templates?items_per_page=1", b.thanks),
                        &Self::bearer(key),
                        None,
                    )
                    .await?;
                if r.refused() {
                    return Err("Thanks.io didn't accept that key".into());
                }
                if !r.ok() {
                    return Err(format!("Thanks.io answered {} · try again", r.status));
                }
                self.put(ws, key_name("thanks"), Some(key))
                    .await
                    .map_err(db)?;
                Ok("live")
            }
            "snappy" => {
                let r = self
                    .req(
                        "GET",
                        &format!("{}/authentication/apiKeys", b.snappy),
                        &Self::sn_auth(key),
                        None,
                    )
                    .await?;
                if r.refused() {
                    return Err("Snappy didn't accept that key".into());
                }
                if !r.ok() {
                    return Err(format!("Snappy answered {} · try again", r.status));
                }
                self.put(ws, key_name("snappy"), Some(key))
                    .await
                    .map_err(db)?;
                Ok("live")
            }
            _ => {
                for env in ["live", "test"] {
                    let r = self
                        .req(
                            "GET",
                            &format!("{}/v1/me", b.goody(env)),
                            &Self::bearer(key),
                            None,
                        )
                        .await?;
                    if r.ok() {
                        self.put(ws, key_name("goody"), Some(key))
                            .await
                            .map_err(db)?;
                        self.put(ws, GOODY_ENV, Some(env)).await.map_err(db)?;
                        return Ok(if env == "live" { "live" } else { "test" });
                    }
                    if !r.refused() {
                        return Err(format!("Goody answered {} · try again", r.status));
                    }
                }
                Err("Goody didn't accept that key".into())
            }
        }
    }
    pub async fn disconnect_mail(&self, ws: &str, app: &str) -> Result<(), sqlx::Error> {
        self.put(ws, key_name(app), None).await?;
        self.put(ws, sign_name(app), None).await?;
        if app == "goody" {
            self.put(ws, GOODY_ENV, None).await?;
        }
        Ok(())
    }
    /// The tool's webhook signing secret; None removes it.
    pub async fn set_mail_signing(
        &self,
        ws: &str,
        app: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        let Some(v) = value else {
            return self
                .put(ws, sign_name(app), None)
                .await
                .map_err(|e| e.to_string());
        };
        let v = v.trim();
        if app == "goody"
            && !v.strip_prefix("whsec_").is_some_and(|r| {
                !r.is_empty()
                    && r.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
            })
        {
            return Err("Goody's signing secret starts whsec_".into());
        }
        if v.encode_utf16().count() < 8 {
            return Err("Paste the whole signing secret".into());
        }
        self.put(ws, sign_name(app), Some(v))
            .await
            .map_err(|e| e.to_string())
    }
    pub async fn mail_hook_token(&self, ws: &str) -> Result<String, sqlx::Error> {
        if let Some(t) = self.secret(ws, HOOK).await?.filter(|t| !t.is_empty()) {
            return Ok(t);
        }
        let t = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(crate::abm_linkedin::util::rand_bytes::<18>());
        self.put(ws, HOOK, Some(&t)).await?;
        Ok(t)
    }
    pub async fn workspace_for_token(&self, token: &str) -> Result<Option<String>, sqlx::Error> {
        if token.encode_utf16().count() < 16 {
            return Ok(None);
        }
        gtm_connections::keys::tokens::company_for(&self.db, HOOK, token).await
    }
    pub async fn mail_hook_urls(&self, ws: &str) -> Result<Value, sqlx::Error> {
        let t = self.mail_hook_token(ws).await?;
        let mut o = Map::new();
        for a in MAIL_APPS {
            o.insert(
                (*a).into(),
                json!(format!("{}/api/abm/hooks/mail/{a}/{t}", self.app_url)),
            );
        }
        Ok(Value::Object(o))
    }

    /// Gift choices: Goody's gifts of choice, or Snappy's campaigns.
    pub async fn gift_options(&self, ws: &str, app: &str) -> Result<Vec<Value>, String> {
        let db = |e: sqlx::Error| e.to_string();
        if app == "snappy" {
            let Some(key) = self.secret(ws, key_name("snappy")).await.map_err(db)? else {
                return Ok(vec![]);
            };
            let r = self
                .req(
                    "GET",
                    &format!("{}/campaigns?limit=30", self.bases.snappy),
                    &Self::sn_auth(&key),
                    None,
                )
                .await?;
            if !r.ok() {
                return Ok(vec![]);
            }
            return Ok(list(&r.json)
                .into_iter()
                .take(30)
                .map(|c| {
                    let id = [&c["id"], &c["_id"]].into_iter().find(|v| !v.is_null()).map(js_str).unwrap_or_default();
                    json!({ "id": id, "name": if c["name"].is_null() { "Campaign".into() } else { js_str(&c["name"]) } })
                })
                .filter(|c| c["id"] != "")
                .collect());
        }
        let Some(key) = self.secret(ws, key_name("goody")).await.map_err(db)? else {
            return Ok(vec![]);
        };
        let env = self
            .secret(ws, GOODY_ENV)
            .await
            .map_err(db)?
            .unwrap_or_else(|| "live".into());
        let r = self
            .req(
                "GET",
                &format!("{}/v1/gifts_of_choice", self.bases.goody(&env)),
                &Self::bearer(&key),
                None,
            )
            .await?;
        if !r.ok() {
            return Ok(vec![]);
        }
        Ok(data_or_self(&r.json)
            .into_iter()
            .take(30)
            .map(|g| {
                let id = [&g["id"], &g["product_id"]]
                    .into_iter()
                    .find(|v| !v.is_null())
                    .map(js_str)
                    .unwrap_or_default();
                let name = [&g["name"], &g["title"]]
                    .into_iter()
                    .find(|v| !v.is_null())
                    .map(js_str)
                    .unwrap_or_else(|| "Gift of choice".into());
                let price = if g["price"].is_null() {
                    crate::abm_linkedin::util::js_num(&g["price_cents"]) / 100.0
                } else {
                    crate::abm_linkedin::util::js_num(&g["price"])
                };
                let mut o = json!({ "id": id, "name": name });
                if price.is_finite() && price != 0.0 {
                    o["price"] = crate::abm_linkedin::util::num(price);
                }
                o
            })
            .filter(|g| g["id"] != "")
            .collect())
    }

    async fn lob_postcard(
        &self,
        key: &str,
        m: &Value,
        sender: &str,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        let ad = &m["address"];
        if !truthy(ad) {
            return Ok(failed("No address was given"));
        }
        let (front, back) = postcard_html(m, sender);
        let mut h = Self::lob_auth(key);
        h.push(("idempotency-key", idem.to_owned()));
        let r = self
            .send_req(
                "POST",
                &format!("{}/postcards", self.bases.lob),
                &h,
                Some(&json!({
                    "description": format!("ABM · {}", js_str(&m["to"]["company"])),
                    "to": { "name": m["to"]["name"], "company": m["to"]["company"], "address_line1": ad["line1"], "address_line2": or_undef(&ad["line2"]),
                            "address_city": ad["city"], "address_state": ad["state"], "address_zip": ad["zip"] },
                    "front": front, "back": back, "size": "4x6", "use_type": "marketing", "metadata": { "abm_mail": m["id"] },
                })),
            )
            .await?;
        if !r.ok() {
            return Ok(failed_http(
                format!("Lob: {}", err_text(&r.json, r.status)),
                r.status,
            ));
        }
        let mut o = Map::new();
        o.insert("status".into(), json!("sent"));
        o.insert("sentAt".into(), json!(now_iso()));
        o.insert("ref".into(), r.json["id"].clone());
        o.insert("expected".into(), r.json["expected_delivery_date"].clone());
        o.insert("test".into(), json!(key.starts_with("test_")));
        Ok(o)
    }
    async fn postgrid_postcard(
        &self,
        key: &str,
        m: &Value,
        sender: &str,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        let ad = &m["address"];
        if !truthy(ad) {
            return Ok(failed("No address was given"));
        }
        let (front, back) = postcard_html(m, sender);
        let (first, last) = names(&js_str(&m["to"]["name"]));
        let mut h = Self::pg_auth(key);
        h.push(("idempotency-key", idem.to_owned()));
        let r = self
            .send_req(
                "POST",
                &format!("{}/postcards", self.bases.postgrid),
                &h,
                Some(&json!({
                    "description": format!("ABM · {}", js_str(&m["to"]["company"])), "size": "6x4", "frontHTML": front, "backHTML": back, "metadata": { "abm_mail": m["id"] },
                    "to": { "firstName": first, "lastName": last, "companyName": m["to"]["company"], "addressLine1": ad["line1"], "addressLine2": or_undef(&ad["line2"]),
                            "city": ad["city"], "provinceOrState": ad["state"], "postalOrZip": ad["zip"], "countryCode": "US" },
                })),
            )
            .await?;
        if !r.ok() {
            return Ok(failed_http(
                format!("PostGrid: {}", err_text(&r.json, r.status)),
                r.status,
            ));
        }
        let mut o = Map::new();
        o.insert("status".into(), json!("sent"));
        o.insert("sentAt".into(), json!(now_iso()));
        o.insert("ref".into(), r.json["id"].clone());
        o.insert(
            "test".into(),
            json!(r.json["live"] == false || key.starts_with("test_")),
        );
        Ok(o)
    }
    async fn thanks_mail(
        &self,
        key: &str,
        m: &Value,
        sender: &str,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        let ad = &m["address"];
        if !truthy(ad) {
            return Ok(failed("No address was given"));
        }
        let kind = if m["kind"] == "card" {
            "notecard"
        } else {
            "postcard"
        };
        let t = self
            .req(
                "GET",
                &format!(
                    "{}/image-templates?type={kind}&items_per_page=1",
                    self.bases.thanks
                ),
                &Self::bearer(key),
                None,
            )
            .await
            .ok()
            .filter(Resp::ok)
            .map(|r| r.json)
            .unwrap_or(Value::Null);
        let design = list(&t).first().map(|d| d["id"].clone()).filter(truthy);
        let Some(design) = design else {
            return Ok(failed(format!("Add a {kind} design in Thanks.io first")));
        };
        let mut body = json!({
            "image_template_id": design, "message": format!("{}\n\n{sender}", js_str(&m["message"])),
        });
        if kind == "postcard" {
            body["size"] = json!("4x6");
        }
        body["metadata"] = json!({ "abm_mail": m["id"] });
        body["recipients"] = json!([{ "name": m["to"]["name"], "company": m["to"]["company"], "address": ad["line1"], "address2": or_undef(&ad["line2"]),
            "city": ad["city"], "province": ad["state"], "postal_code": ad["zip"], "country": "US" }]);
        let mut h = Self::bearer(key);
        h.push(("idempotency-key", idem.to_owned()));
        let r = self
            .send_req(
                "POST",
                &format!("{}/send/{kind}", self.bases.thanks),
                &h,
                Some(&body),
            )
            .await?;
        if !r.ok() {
            return Ok(failed_http(
                format!("Thanks.io: {}", err_text(&r.json, r.status)),
                r.status,
            ));
        }
        let mut o = Map::new();
        o.insert("status".into(), json!("sent"));
        o.insert("sentAt".into(), json!(now_iso()));
        o.insert(
            "ref".into(),
            if r.json["id"].is_null() {
                Value::Null
            } else {
                json!(js_str(&r.json["id"]))
            },
        );
        Ok(o)
    }
    async fn goody_gift(
        &self,
        key: &str,
        env: &str,
        m: &Value,
        sender: &str,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        if !truthy(&m["to"]["email"]) {
            return Ok(failed("No email for this person"));
        }
        let base = self.bases.goody(env).to_owned();
        let h = Self::bearer(key);
        let get = |path: String| {
            let h = h.clone();
            async move {
                self.req("GET", &path, &h, None)
                    .await
                    .ok()
                    .filter(Resp::ok)
                    .map(|r| r.json)
                    .unwrap_or(Value::Null)
            }
        };
        let mut product = m["gift"]["id"].clone();
        if !truthy(&product) {
            let g = get(format!("{base}/v1/gifts_of_choice")).await;
            product = data_or_self(&g)
                .first()
                .map(|x| x["id"].clone())
                .unwrap_or(Value::Null);
        }
        if !truthy(&product) {
            return Ok(failed("Pick a gift on the Mail step"));
        }
        let cards = get(format!("{base}/v1/cards")).await;
        let card = data_or_self(&cards)
            .first()
            .map(|x| x["id"].clone())
            .unwrap_or(Value::Null);
        let (first, last) = names(&js_str(&m["to"]["name"]));
        let mut body = Map::new();
        body.insert("from_name".into(), json!(sender));
        if truthy(&card) {
            body.insert("message".into(), m["message"].clone());
            body.insert("card_id".into(), card);
        }
        body.insert("send_method".into(), json!("email_and_link"));
        body.insert("customer_reference_id".into(), m["id"].clone());
        body.insert(
            "recipients".into(),
            json!([{ "first_name": first, "last_name": last, "email": m["to"]["email"] }]),
        );
        body.insert(
            "cart".into(),
            json!({ "items": [{ "product_id": product, "quantity": 1 }] }),
        );
        let mut hk = h.clone();
        hk.push(("idempotency-key", idem.to_owned()));
        let r = self
            .send_req(
                "POST",
                &format!("{base}/v1/order_batches"),
                &hk,
                Some(&Value::Object(body)),
            )
            .await?;
        if !r.ok() {
            return Ok(failed_http(
                format!("Goody: {}", err_text(&r.json, r.status)),
                r.status,
            ));
        }
        let mut o = Map::new();
        o.insert("status".into(), json!("sent"));
        o.insert("sentAt".into(), json!(now_iso()));
        o.insert("ref".into(), r.json["id"].clone());
        o.insert("link".into(), r.json["gift_link_url"].clone());
        o.insert("test".into(), json!(env == "test"));
        Ok(o)
    }
    async fn snappy_gift(
        &self,
        key: &str,
        m: &Value,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        if !truthy(&m["to"]["email"]) {
            return Ok(failed("No email for this person"));
        }
        let mut campaign = m["gift"]["id"].clone();
        if !truthy(&campaign) {
            let c = self
                .req(
                    "GET",
                    &format!("{}/campaigns?limit=1", self.bases.snappy),
                    &Self::sn_auth(key),
                    None,
                )
                .await
                .ok()
                .filter(Resp::ok)
                .map(|r| r.json)
                .unwrap_or(Value::Null);
            campaign = list(&c)
                .first()
                .map(|x| x["id"].clone())
                .unwrap_or(Value::Null);
        }
        if !truthy(&campaign) {
            return Ok(failed("Make a campaign in Snappy first"));
        }
        let (first, last) = names(&js_str(&m["to"]["name"]));
        let mut h = Self::sn_auth(key);
        h.push(("idempotency-key", idem.to_owned()));
        let r = self
            .send_req(
                "POST",
                &format!("{}/gifts", self.bases.snappy),
                &h,
                Some(&json!({ "campaignId": campaign, "metadata": { "abm_mail": m["id"] },
                    "recipients": [{ "firstname": first, "lastname": last, "email": m["to"]["email"], "key": m["id"], "externalId": m["id"] }] })),
            )
            .await?;
        let one = r.json["results"]
            .as_array()
            .and_then(|a| a.first().cloned())
            .unwrap_or(Value::Null);
        if !r.ok() || !truthy(&one["success"]) {
            let why = [&one["message"], &r.json["message"], &r.json["error"]]
                .into_iter()
                .find(|v| !v.is_null())
                .map(js_str)
                .unwrap_or_else(|| r.status.to_string());
            // A 2xx that says "not sent" for this recipient is a definite no.
            let st = if r.ok() { 400 } else { r.status };
            return Ok(failed_http(
                format!("Snappy: {}", crate::abm_linkedin::util::cut(&why, 160)),
                st,
            ));
        }
        let mut o = Map::new();
        o.insert("status".into(), json!("sent"));
        o.insert("sentAt".into(), json!(now_iso()));
        o.insert("ref".into(), one["id"].clone());
        o.insert("link".into(), one["link"].clone());
        Ok(o)
    }

    /// Send one approved item on the company's own key (its id as the idempotency key; the worker goes through
    /// `send_approved`, which claims it first and passes the claim's key).
    pub async fn send_mail(
        &self,
        ws: &str,
        m: &Value,
        sender: &str,
    ) -> Result<Map<String, Value>, String> {
        self.send_mail_keyed(ws, m, sender, &js_str(&m["id"])).await
    }

    async fn send_mail_keyed(
        &self,
        ws: &str,
        m: &Value,
        sender: &str,
        idem: &str,
    ) -> Result<Map<String, Value>, String> {
        let via = js_str(&m["via"]);
        let Some(key) = self
            .secret(ws, key_name(&via))
            .await
            .map_err(|e| e.to_string())?
        else {
            return Ok(failed(format!(
                "{} isn't connected any more",
                mail_name(&via)
            )));
        };
        match via.as_str() {
            "lob" => self.lob_postcard(&key, m, sender, idem).await,
            "postgrid" => self.postgrid_postcard(&key, m, sender, idem).await,
            "thanks" => self.thanks_mail(&key, m, sender, idem).await,
            "snappy" => self.snappy_gift(&key, m, idem).await,
            _ => {
                let env = self
                    .secret(ws, GOODY_ENV)
                    .await
                    .map_err(|e| e.to_string())?
                    .unwrap_or_else(|| "live".into());
                self.goody_gift(&key, &env, m, sender, idem).await
            }
        }
    }

    /// The worker's part: send every approved item on the document; say what happened on the play's step and the
    /// account. True when anything was approved.
    pub async fn send_approved(&self, ws: &str, doc: &mut Value) -> bool {
        let todo: Vec<usize> = doc["mail"]
            .as_array()
            .map(|a| {
                a.iter()
                    .enumerate()
                    .filter(|(_, m)| m["status"] == "approved")
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default();
        if todo.is_empty() {
            return false;
        }
        let sender = [&doc["plan"]["lead"], &doc["team"][0]["name"]]
            .into_iter()
            .find(|v| truthy(v))
            .map(js_str)
            .unwrap_or_else(|| "The team".into());
        for i in todo {
            let m0 = doc["mail"][i].clone();
            // Claimed before anything is bought: a save conflict, a second worker or a restart finds the
            // claim and takes its saved result instead of mailing it again.
            let Some(got) = self.send_claimed(ws, &m0, &sender).await else {
                continue; // going out in another run right now, or the claim couldn't be kept: nothing sent
            };
            for (k, v) in got {
                if v.is_null() {
                    if let Some(o) = doc["mail"][i].as_object_mut() {
                        o.shift_remove(&k);
                    }
                } else {
                    doc["mail"][i][k] = v;
                }
            }
            let m = doc["mail"][i].clone();
            let sent = m["status"] == "sent";
            let unsure = m["status"] == "unknown";
            let test = truthy(&m["test"]);
            let cell = if sent {
                let s = if m["kind"] != "gift" {
                    format!(
                        "Arrives {}{}",
                        if m["expected"].is_null() {
                            "in about 5 days".into()
                        } else {
                            js_str(&m["expected"])
                        },
                        if test { " · test" } else { "" }
                    )
                } else {
                    format!("Gift email sent{}", if test { " · test" } else { "" })
                };
                json!({ "state": "ok", "v": "Sent", "s": s })
            } else if unsure {
                json!({ "state": "off", "v": "Check first", "s": m["note"] })
            } else {
                let mut c = json!({ "state": "off", "v": "Didn't send" });
                if !m["note"].is_null() {
                    c["s"] = m["note"].clone();
                }
                c
            };
            if let Some(pl) = doc["plays"]
                .as_array_mut()
                .and_then(|p| p.iter_mut().find(|p| p["id"] == m["playId"]))
            {
                let acc = js_str(&m["accountId"]);
                if !pl["cells"][&acc].is_object() {
                    pl["cells"][&acc] = json!({});
                }
                pl["cells"][&acc][js_str(&m["stepKey"])] = cell;
            }
            let text = if sent {
                format!(
                    "{} sent to {} · {}{}",
                    mail_kind(m["kind"].as_str().unwrap_or("")),
                    js_str(&m["to"]["name"]),
                    mail_name(m["via"].as_str().unwrap_or("")),
                    if test { " (test, nothing mailed)" } else { "" }
                )
            } else if unsure {
                format!(
                    "{} to {} may have gone out: {}",
                    mail_kind(m["kind"].as_str().unwrap_or("")),
                    js_str(&m["to"]["name"]),
                    js_str(&m["note"])
                )
            } else {
                format!(
                    "{} to {} didn't send: {}",
                    mail_kind(m["kind"].as_str().unwrap_or("")),
                    js_str(&m["to"]["name"]),
                    js_str(&m["note"])
                )
            };
            if let Some(a) = doc["accounts"]
                .as_array_mut()
                .and_then(|x| x.iter_mut().find(|a| a["id"] == m["accountId"]))
            {
                let id = format!("{}-n{}", js_str(&a["id"]), base36(now_ms()));
                if let Some(n) = a["notes"].as_array_mut() {
                    n.insert(0, json!({ "id": id, "at": now_iso(), "by": "Agent", "kind": "agent", "text": text }));
                }
            }
        }
        true
    }

    /// One approved item through the external-action ledger: claimed (by its id and the approved content), sent once
    /// with the claim's idempotency key, the tool's answer saved. What to write on the item, or None to leave it
    /// approved (another run is sending it; the ledger couldn't be reached, so nothing was sent).
    async fn send_claimed(&self, ws: &str, m0: &Value, sender: &str) -> Option<Map<String, Value>> {
        use gtm_db::effects::{self, Claim, Fail, Key, Who};
        let approved = json!({ "to": m0["to"], "address": m0["address"], "via": m0["via"], "kind": m0["kind"],
            "message": m0["message"], "gift": m0["gift"] });
        let id = js_str(&m0["id"]);
        let key = Key::new(ws, MAIL_KIND, &id, Key::content_revision(&approved));
        let via = js_str(&m0["via"]);
        let what = format!(
            "{} to {} · {}",
            mail_kind(m0["kind"].as_str().unwrap_or("")),
            js_str(&m0["to"]["name"]),
            mail_name(&via)
        );
        let unsure = || {
            unknown(format!(
                "Check {} before sending again: it may have gone out",
                mail_name(&via)
            ))
        };
        // An older version of this item that may have gone out: nothing new is mailed until someone checked.
        match effects::open_for(&self.db, ws, MAIL_KIND, &id).await {
            Ok(Some(o)) if o.state == "uncertain" => return Some(unsure()),
            Ok(_) => {}
            Err(e) => {
                eprintln!("abm mail check {id}: {e}");
                return None;
            }
        }
        let claim = effects::claim(
            &self.db,
            &key,
            &Who::approval(None, format!("abm.mail:{id}")),
            &what,
            m0,
        )
        .await;
        match claim {
            Err(e) => {
                eprintln!("abm mail claim {id}: {e}");
                None
            }
            Ok(Claim::Busy(_)) => None,
            Ok(Claim::Uncertain(_)) => Some(unsure()),
            Ok(Claim::Done(s)) => Some(s.result.as_object().cloned().unwrap_or_else(|| {
                let mut o = Map::new();
                o.insert("status".into(), json!("sent"));
                o
            })),
            Ok(Claim::Go(t)) => {
                let got = self.send_mail_keyed(ws, m0, sender, &t.idem).await;
                let (mut o, fail) = match got {
                    Ok(o) if o.get("status") == Some(&json!("sent")) => (o, None),
                    Ok(o) => {
                        let note = o.get("note").map(js_str).unwrap_or_default();
                        let f = match o.get(HTTP_STATUS).and_then(Value::as_u64) {
                            Some(st) => Fail::from_http(st as u16, note),
                            None => Fail::Refused(note),
                        };
                        (o, Some(f))
                    }
                    Err(e) => match e.strip_prefix(UNSURE) {
                        Some(w) => (Map::new(), Some(Fail::Uncertain(w.to_owned()))),
                        None => {
                            let note = crate::abm_linkedin::util::cut(&e, 160);
                            (failed(note.clone()), Some(Fail::Refused(note)))
                        }
                    },
                };
                o.remove(HTTP_STATUS);
                let r = match &fail {
                    None => {
                        let rid = o.get("ref").filter(|v| !v.is_null()).map(js_str);
                        effects::done(&self.db, &t, rid.as_deref(), &Value::Object(o.clone())).await
                    }
                    Some(f) => effects::failed(&self.db, &t, f).await,
                };
                if let Err(e) = r {
                    // The claim stays open; the sweep turns it uncertain, so it's never sent again on its own.
                    eprintln!("abm mail record {id}: {e}");
                }
                Some(match fail {
                    Some(f) if f.is_uncertain() => unsure(),
                    _ => o,
                })
            }
        }
    }

    /// A tool's webhook for the company its URL named: (status, body).
    pub async fn receive_mail_hook(
        &self,
        ws: &str,
        app: &str,
        raw: &str,
        h: &(dyn Fn(&str) -> Option<String> + Sync),
    ) -> Result<(u16, Value), crate::abm_linkedin::Fail> {
        // Every tool signs its events; one with no signing secret saved is refused, never read unsigned (security
        // hole 9): anyone who learnt the link could otherwise mark mail delivered.
        let Some(s) = self
            .secret(ws, sign_name(app))
            .await?
            .filter(|s| !s.is_empty())
        else {
            return Ok((
                401,
                json!({ "error": format!("Save {}'s signing secret in Settings › Connections to read its events", mail_name(app)) }),
            ));
        };
        let Some(text) = verify_mail_hook(app, &s, raw, h, now_ms()) else {
            return Ok((401, json!({ "error": "Bad signature" })));
        };
        let Ok(body) = serde_json::from_str::<Value>(&text) else {
            return Ok((400, json!({ "error": "Send the event as JSON" })));
        };
        let events = parse_mail_event(app, &body);
        let now = now_ms();
        let (mut probe, _) = load(&self.db, ws).await?;
        let tz = crate::schedules::cards::tz_of(&self.db, ws).await;
        if events.is_empty() || apply_mail_events(&mut probe, app, &events, now, &tz) == 0 {
            return Ok((200, json!({ "received": true, "updated": 0 })));
        }
        let n = mutate(&self.db, ws, |d| {
            apply_mail_events(d, app, &events, now, &tz)
        })
        .await?
        .unwrap_or(0);
        Ok((200, json!({ "received": true, "updated": n })))
    }
}

pub fn base36(mut n: i64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n <= 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn safe_eq(a: &str, b: &str) -> bool {
    use subtle_eq::eq;
    a.len() == b.len() && eq(a.as_bytes(), b.as_bytes())
}
mod subtle_eq {
    pub fn eq(a: &[u8], b: &[u8]) -> bool {
        a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }
}
fn hmac_raw(key: &[u8], data: &str) -> Vec<u8> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any key length");
    m.update(data.as_bytes());
    m.finalize().into_bytes().to_vec()
}
fn fresh(ts: Option<&str>, now: i64) -> bool {
    let Some(ts) = ts.filter(|t| !t.is_empty()) else {
        return false;
    };
    let ms = match ts.trim().parse::<f64>() {
        Ok(n) if n.is_finite() => Some(if n > 1e12 {
            n as i64
        } else {
            (n * 1000.0) as i64
        }),
        _ => parse_ms(ts),
    };
    ms.is_some_and(|ms| (now - ms).abs() <= 5 * 60_000)
}
fn is_jwt(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 3
        && p.iter().all(|x| {
            !x.is_empty()
                && x.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

/// Is this event really from the tool? The body to read, or None when the signature is wrong.
pub fn verify_mail_hook(
    app: &str,
    signing: &str,
    raw: &str,
    h: &(dyn Fn(&str) -> Option<String> + Sync),
    now: i64,
) -> Option<String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let b64url = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    match app {
        "lob" => {
            let sig = h("lob-signature").unwrap_or_default();
            let ts = h("lob-signature-timestamp");
            let ok = ts.as_deref().is_some_and(|ts| {
                fresh(Some(ts), now)
                    && safe_eq(
                        &hex::encode(hmac_raw(signing.as_bytes(), &format!("{ts}.{raw}"))),
                        &sig,
                    )
            });
            ok.then(|| raw.to_owned())
        }
        "goody" => {
            let (id, ts) = (
                h("svix-id").filter(|x| !x.is_empty())?,
                h("svix-timestamp").filter(|x| !x.is_empty())?,
            );
            if !fresh(Some(&ts), now) {
                return None;
            }
            let secret = b64
                .decode(signing.strip_prefix("whsec_").unwrap_or(signing))
                .unwrap_or_default();
            let want = b64.encode(hmac_raw(&secret, &format!("{id}.{ts}.{raw}")));
            let sigs = h("svix-signature").unwrap_or_default();
            sigs.split(' ')
                .any(|s| s.strip_prefix("v1,").is_some_and(|x| safe_eq(x, &want)))
                .then(|| raw.to_owned())
        }
        // Thanks.io: `Signature` = hex HMAC-SHA256 of the raw body with the webhook's signing secret (no timestamp).
        "thanks" => {
            let got = h("signature").unwrap_or_default().trim().to_lowercase();
            safe_eq(&hex::encode(hmac_raw(signing.as_bytes(), raw)), &got).then(|| raw.to_owned())
        }
        "snappy" => {
            let got = h("x-snappy-signature")
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            safe_eq(&hex::encode(hmac_raw(signing.as_bytes(), raw)), &got).then(|| raw.to_owned())
        }
        "postgrid" => {
            let mut jwt = raw.trim().to_owned();
            if !is_jwt(&jwt) {
                let j: Value = serde_json::from_str(raw).ok()?;
                jwt = [&j["payload"], &j["token"], &j["data"]]
                    .into_iter()
                    .find(|v| !v.is_null())
                    .map(js_str)
                    .unwrap_or_default();
            }
            let mut p = jwt.split('.');
            let (hd, pl, sg) = (
                p.next().filter(|x| !x.is_empty())?,
                p.next().filter(|x| !x.is_empty())?,
                p.next().filter(|x| !x.is_empty())?,
            );
            let head: Value =
                serde_json::from_slice(&b64url.decode(hd.trim_end_matches('=')).ok()?).ok()?;
            if head["alg"] != "HS256" {
                return None;
            }
            if !safe_eq(
                &b64url.encode(hmac_raw(signing.as_bytes(), &format!("{hd}.{pl}"))),
                sg,
            ) {
                return None;
            }
            String::from_utf8(b64url.decode(pl.trim_end_matches('=')).ok()?).ok()
        }
        _ => None,
    }
}

fn lower(v: &Value) -> String {
    let s = if v.is_null() {
        String::new()
    } else {
        js_str(v)
    }
    .to_lowercase();
    let mut out = String::new();
    let mut run = false;
    for c in s.chars() {
        if c.is_whitespace() || c == '-' {
            if !run {
                out.push('_');
            }
            run = true;
        } else {
            out.push(c);
            run = false;
        }
    }
    out
}
fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js_str(v)
    }
}
fn ev(mail_id: &Value, r#ref: Value, d: &str, note: Option<&str>, at: &Value) -> Value {
    let mut o = Map::new();
    if !mail_id.is_null() {
        o.insert("mailId".into(), mail_id.clone());
    }
    if !r#ref.is_null() {
        o.insert("ref".into(), r#ref);
    }
    o.insert("delivery".into(), json!(d));
    if let Some(n) = note {
        o.insert("note".into(), json!(n));
    }
    if !at.is_null() {
        o.insert("at".into(), at.clone());
    }
    Value::Object(o)
}

/// One tool's event → what happened to which piece. Unknown events give nothing.
pub fn parse_mail_event(app: &str, body: &Value) -> Vec<Value> {
    if let Some(a) = body.as_array() {
        return a.iter().flat_map(|b| parse_mail_event(app, b)).collect();
    }
    if !body.is_object() {
        return vec![];
    }
    let re = |p: &str, s: &str| regex::Regex::new(p).expect("re").is_match(s);
    match app {
        "lob" => {
            let t = if !body["event_type"]["id"].is_null() {
                sv(&body["event_type"]["id"])
            } else {
                sv(&body["event_type"])
            };
            let pc = &body["body"];
            let d = if t.ends_with("delivered") {
                "delivered"
            } else if t.ends_with("returned_to_sender") {
                "returned"
            } else if re(
                r"(in_transit|in_local_area|processed_for_delivery|re-routed|mailed)$",
                &t,
            ) {
                "in_transit"
            } else if re(r"(failed|cancel+ed)$", &t) {
                "failed"
            } else {
                return vec![];
            };
            vec![ev(
                &pc["metadata"]["abm_mail"],
                pc["id"].clone(),
                d,
                (d == "failed").then_some("Lob didn't print it"),
                &body["date_created"],
            )]
        }
        "goody" => {
            let t = if !body["event_type"].is_null() {
                sv(&body["event_type"])
            } else {
                sv(&body["type"])
            };
            let o = &body["data"];
            let d = match t.as_str() {
                "order.gift_opened" => "opened",
                "order.gift_accepted" => "accepted",
                "order.shipped" => "shipped",
                "order.delivered" => "delivered",
                "order.canceled" | "order.refunded" => "failed",
                _ => return vec![],
            };
            let r = if o["order_batch_id"].is_null() {
                o["id"].clone()
            } else {
                o["order_batch_id"].clone()
            };
            let note = (d == "failed").then_some(if t == "order.refunded" {
                "Gift refunded"
            } else {
                "Gift canceled"
            });
            vec![ev(&Value::Null, r, d, note, &Value::Null)]
        }
        "postgrid" => {
            if !sv(&body["type"]).starts_with("postcard.") {
                return vec![];
            }
            let pc = &body["data"];
            let (st, imb) = (lower(&pc["status"]), lower(&pc["imbStatus"]));
            let d = if imb == "returned_to_sender" {
                "returned"
            } else if imb == "delivered" {
                "delivered"
            } else if !imb.is_empty() {
                "in_transit"
            } else if st == "cancelled" {
                "failed"
            } else if st == "completed" {
                "delivered"
            } else if st == "processed_for_delivery" {
                "in_transit"
            } else {
                return vec![];
            };
            vec![ev(
                &pc["metadata"]["abm_mail"],
                pc["id"].clone(),
                d,
                (d == "failed").then_some("Canceled in PostGrid"),
                &Value::Null,
            )]
        }
        "thanks" => {
            let t = sv(&body["event_type"]);
            let x = &body["data"];
            let st = lower(&x["order_item.current_status"]);
            let d = if t == "order_item.delivered" || st == "delivered" {
                "delivered"
            } else if st.contains("returned") {
                "returned"
            } else if re("fail|undeliverable", &st) {
                "failed"
            } else if re(
                "(in_transit|in_local_area|processed_for_delivery|re_routed)",
                &st,
            ) {
                "in_transit"
            } else {
                return vec![];
            };
            let r = if x["order.id"].is_null() {
                Value::Null
            } else {
                json!(js_str(&x["order.id"]))
            };
            let f = x["order_item.failure"].clone();
            let mut e = ev(&x["order.metadata"]["abm_mail"], r, d, None, &Value::Null);
            if !f.is_null() {
                e["note"] = f;
            }
            vec![e]
        }
        _ => {
            let t = sv(&body["webhookData"]["eventType"]);
            let e = &body["eventData"];
            let (st, ds) = (lower(&e["status"]), lower(&e["deliveryStatus"]));
            let d = if t == "gift-status-changed" {
                match st.as_str() {
                    "opened" => "opened",
                    "claimed" => "accepted",
                    "expired" => "failed",
                    _ => "",
                }
            } else if t.ends_with("delivery-status-changed") {
                if ds == "delivered" {
                    "delivered"
                } else if ds.contains("return") {
                    "returned"
                } else if !ds.is_empty() {
                    "shipped"
                } else {
                    ""
                }
            } else if t == "order-status-changed" {
                if re("ship|fulfil", &st) {
                    "shipped"
                } else {
                    ""
                }
            } else if t == "order-canceled" {
                "failed"
            } else {
                ""
            };
            if d.is_empty() {
                return vec![];
            }
            let note = (d == "failed").then_some(if st == "expired" {
                "Gift expired unclaimed"
            } else {
                "Order canceled"
            });
            vec![ev(
                &e["metadata"]["abm_mail"],
                e["giftId"].clone(),
                d,
                note,
                &Value::Null,
            )]
        }
    }
}

fn rank(d: &str) -> i32 {
    match d {
        "in_transit" | "opened" => 1,
        "accepted" => 2,
        "shipped" => 3,
        "delivered" => 4,
        _ => 5,
    }
}
/// Never steps back; true when it changed (Node `applyDelivery`).
pub fn apply_delivery(m: &mut Value, d: &str, at: &str, note: Option<&str>) -> bool {
    if let Some(cur) = m["delivery"].as_str().filter(|s| !s.is_empty())
        && (cur == d || rank(cur) > rank(d))
    {
        return false;
    }
    m["delivery"] = json!(d);
    m["deliveryAt"] = json!(at);
    if d == "delivered" {
        m["deliveredAt"] = json!(at);
    }
    if let Some(n) = note.filter(|n| !n.is_empty()) {
        m["deliveryNote"] = json!(crate::abm_linkedin::util::cut(n, 160));
    }
    true
}
/// "Delivered Nov 14", "Returned to sender · check the address", "Gift accepted" (dates in UTC).
pub fn delivery_words(m: &Value, tz: &str) -> String {
    match m["delivery"].as_str().unwrap_or("") {
        "in_transit" => "In the mail".into(),
        "delivered" => {
            let at = if m["deliveredAt"].is_null() {
                &m["deliveryAt"]
            } else {
                &m["deliveredAt"]
            };
            let day = at
                .as_str()
                .and_then(parse_ms)
                .and_then(|ms| {
                    let t = jiff::Timestamp::from_millisecond(ms).ok()?;
                    let zone = jiff::tz::TimeZone::get(tz).unwrap_or(jiff::tz::TimeZone::UTC);
                    let off = i64::from(zone.to_offset(t).seconds());
                    chrono::DateTime::from_timestamp_millis(ms + off * 1000)
                })
                .map(|d| d.format("%b %-d").to_string())
                .unwrap_or_default();
            format!("Delivered {day}").trim().to_owned()
        }
        "returned" => "Returned to sender · check the address".into(),
        "opened" => "Gift opened".into(),
        "accepted" => "Gift accepted".into(),
        "shipped" => "Gift shipped".into(),
        "failed" => format!(
            "Didn't arrive{}",
            if truthy(&m["deliveryNote"]) {
                format!(" · {}", js_str(&m["deliveryNote"]))
            } else {
                String::new()
            }
        ),
        _ => String::new(),
    }
}

/// Put what the tool said on the mail items, the play's cell and a note on the account. How many changed.
/// `tz`: the company's time zone, for the day in "Delivered Jan 11".
pub fn apply_mail_events(
    doc: &mut Value,
    app: &str,
    events: &[Value],
    now: i64,
    tz: &str,
) -> usize {
    let mut n = 0;
    for e in events {
        let Some(mi) = doc["mail"].as_array().and_then(|a| {
            a.iter().position(|x| {
                x["via"] == app
                    && x["status"] == "sent"
                    && ((truthy(&e["mailId"]) && x["id"] == e["mailId"])
                        || (truthy(&e["ref"]) && x["ref"] == e["ref"]))
            })
        }) else {
            continue;
        };
        let at = e["at"]
            .as_str()
            .and_then(parse_ms)
            .map(crate::abm_linkedin::util::iso)
            .unwrap_or_else(|| crate::abm_linkedin::util::iso(now));
        let note = e["note"].as_str().map(str::to_owned);
        if !apply_delivery(
            &mut doc["mail"][mi],
            e["delivery"].as_str().unwrap_or(""),
            &at,
            note.as_deref(),
        ) {
            continue;
        }
        n += 1;
        let m = doc["mail"][mi].clone();
        let words = delivery_words(&m, tz);
        if let Some(pl) = doc["plays"]
            .as_array_mut()
            .and_then(|p| p.iter_mut().find(|p| p["id"] == m["playId"]))
        {
            let (acc, step) = (js_str(&m["accountId"]), js_str(&m["stepKey"]));
            if pl["cells"]
                .get(&acc)
                .and_then(|x| x.get(&step))
                .is_some_and(truthy)
            {
                pl["cells"][&acc][&step]["s"] = json!(words);
            }
        }
        if let Some(a) = doc["accounts"]
            .as_array_mut()
            .and_then(|x| x.iter_mut().find(|a| a["id"] == m["accountId"]))
        {
            let id = format!("{}-n{}{n}", js_str(&a["id"]), base36(now_ms()));
            if let Some(notes) = a["notes"].as_array_mut() {
                notes.insert(
                    0,
                    json!({ "id": id, "at": crate::abm_linkedin::util::iso(now), "by": "Agent", "kind": "agent",
                        "text": format!("{} to {}: {words}", mail_kind(m["kind"].as_str().unwrap_or("")), js_str(&m["to"]["name"])) }),
                );
            }
        }
    }
    n
}

#[cfg(test)]
mod tz_tests {
    use super::delivery_words;
    use serde_json::json;
    #[test]
    fn delivered_day_in_company_time_zone() {
        let m = json!({ "delivery": "delivered", "deliveredAt": "2027-01-11T03:00:00.000Z" });
        assert_eq!(delivery_words(&m, "America/New_York"), "Delivered Jan 10");
        assert_eq!(delivery_words(&m, "UTC"), "Delivered Jan 11");
        assert_eq!(delivery_words(&m, "Not/AZone"), "Delivered Jan 11");
    }
}
