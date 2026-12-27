//! The customer's own image and video account keys for Make an ad (Node `pipeline/ads/keys.ts`): fal or Higgsfield,
//! the alternative to the server's gateway. Sealed (AES-256-GCM, `gen-keys:` key) per company in `gen_keys`. Only the
//! last four characters ever leave the server.

use super::{Gads, now_iso};
use serde_json::{Map, Value, json};

pub const PROVIDERS: [&str; 2] = ["fal", "higgsfield"];
pub fn provider(v: &Value) -> Option<&'static str> {
    let s = match v {
        Value::String(s) => s.as_str(),
        _ => return None,
    };
    PROVIDERS.iter().copied().find(|p| *p == s)
}
const NOT_SET: &str = "Key storage isn't set up yet";

/// What a company's own media key seal is tied to (its `gen_keys` row and the provider).
pub fn gen_ctx(company: &str, provider: &str) -> String {
    format!("gen_keys|{company}|{provider}")
}

impl Gads {
    async fn key_doc(&self, company: &str) -> Result<Value, String> {
        let r: Option<String> =
            sqlx::query_scalar("select doc from gen_keys where company_id = $1")
                .bind(company)
                .fetch_optional(&self.db)
                .await
                .map_err(|e| e.to_string())?;
        match r {
            Some(d) => serde_json::from_str(&d).map_err(|e| e.to_string()),
            None => Ok(json!({ "keys": {} })),
        }
    }
    async fn save_key_doc(&self, company: &str, doc: &Value) -> Result<(), String> {
        sqlx::query("insert into gen_keys (company_id, doc) values ($1, $2) on conflict (company_id) do update set doc = excluded.doc, updated_at = now()")
            .bind(company)
            .bind(doc.to_string())
            .execute(&self.db)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Which keys are connected (last 4 only) and how ads are paid by default.
    pub async fn key_status(&self, company: &str) -> Result<Value, String> {
        let d = self.key_doc(company).await?;
        let mut keys = Map::new();
        for (p, r) in d["keys"].as_object().cloned().unwrap_or_default() {
            if r.is_null() {
                continue;
            }
            keys.insert(p, json!({ "last4": r["last4"], "at": r["at"] }));
        }
        let pay = match d["pay"].as_str() {
            Some(p)
                if !p.is_empty()
                    && (p == "credits" || crate::toolkit::js::truthy(&d["keys"][p])) =>
            {
                p.to_owned()
            }
            _ => "credits".into(),
        };
        Ok(json!({ "keys": keys, "pay": pay }))
    }

    /// The company's own key for a provider, unsealed (None when there's none).
    pub async fn get_key(&self, company: &str, p: &str) -> Result<Option<String>, String> {
        let d = self.key_doc(company).await?;
        let Some(sealed) = d["keys"][p]["sealed"].as_str() else {
            return Ok(None);
        };
        if !self.gen_key.ready() && !gtm_auth::sealed::looks_sealed(sealed) {
            return Err(NOT_SET.into());
        }
        let o = self
            .gen_key
            .open(&gen_ctx(company, p), sealed)
            .ok_or("Unsupported state or unable to authenticate data")?;
        let k = String::from_utf8(o.plain).map_err(|e| e.to_string())?;
        // Sealed the old way: written back as v2.
        if o.stale && self.gen_key.ready() {
            let _ = self.put_key(company, p, &k).await;
        }
        Ok(Some(k))
    }

    pub async fn put_key(&self, company: &str, p: &str, key: &str) -> Result<(), String> {
        let mut d = self.key_doc(company).await?;
        let sealed = self
            .gen_key
            .seal(&gen_ctx(company, p), key.as_bytes())
            .map_err(|e| e.to_string())?;
        let u: Vec<u16> = key.encode_utf16().collect();
        let last4 = String::from_utf16_lossy(&u[u.len().saturating_sub(4)..]);
        if !d["keys"].is_object() {
            d["keys"] = json!({});
        }
        d["keys"][p] = json!({ "sealed": sealed, "last4": last4, "at": now_iso() });
        if d["pay"].is_null() {
            d["pay"] = json!(p);
        }
        self.save_key_doc(company, &d).await
    }

    pub async fn remove_key(&self, company: &str, p: &str) -> Result<(), String> {
        let mut d = self.key_doc(company).await?;
        if let Some(k) = d["keys"].as_object_mut() {
            k.shift_remove(p);
        }
        if d["pay"] == p {
            d["pay"] = json!("credits");
        }
        self.save_key_doc(company, &d).await
    }

    pub async fn set_pay(&self, company: &str, pay: &str) -> Result<(), String> {
        let mut d = self.key_doc(company).await?;
        if pay != "credits" && !crate::toolkit::js::truthy(&d["keys"][pay]) {
            return Err("Connect that account first".into());
        }
        d["pay"] = json!(pay);
        self.save_key_doc(company, &d).await
    }

    /// Checks a key without spending: an empty request to a paid model. A bad key is refused (401/403); a good one
    /// gets "missing fields" (400/422), which nobody is charged for. Err is the words to show.
    pub async fn check_key(&self, p: &str, key: &str) -> Result<(), String> {
        let url = if p == "fal" {
            format!(
                "{}/fal-ai/minimax/hailuo-2.3-fast/standard/image-to-video",
                self.fal_base
            )
        } else {
            format!(
                "{}/minimax/hailuo-2.3/standard/image-to-video",
                self.hf_base
            )
        };
        let r = gtm_providers::http()
            .post(url)
            .header("authorization", format!("Key {key}"))
            .header("content-type", "application/json")
            .body("{}")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await;
        let Ok(r) = r else {
            return Err("Couldn't reach the service. Try again.".into());
        };
        match r.status().as_u16() {
            401 | 403 => Err(if p == "fal" {
                "fal didn't accept that key"
            } else {
                "Higgsfield didn't accept that key"
            }
            .into()),
            400 | 422 | 200..=299 => Ok(()),
            s => Err(format!("Couldn't check the key ({s}). Try again.")),
        }
    }
}
