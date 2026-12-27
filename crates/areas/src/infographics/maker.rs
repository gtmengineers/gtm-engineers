//! Who draws the pictures (Node `apiPicture`): GPT Image 2.5 through the data gateway (the references go up as signed
//! file links, or as the pictures themselves on a person's own computer: `crate::pic_ref`; the real cost is metered), or the company's own fal / Higgsfield key (billed by them). Also the backup
//! checker: a cheap vision model through the gateway, for when the server's AI can't look (Node `eyes.ts`).

use super::safe;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

/// The customer's own image account for this run.
#[derive(Debug, Clone)]
pub struct Own {
    /// fal | higgsfield
    pub provider: String,
    pub key: String,
}

/// What the gateway pictures really cost, and the run's bound: every picture
/// request, on the gateway or the company's own key, counts against `max` (the pictures its hold priced, repair
/// attempts included); one past it is refused before anything is sent.
#[derive(Debug, Default)]
pub struct Meter {
    pub usd: f64,
    pub pictures: u32,
    /// Picture requests sent so far (both payers).
    pub submitted: u32,
    /// The most picture requests this run may send (0 = no bound: a caller outside the engine).
    pub max: u32,
    /// Slides still waiting for their first picture: a repair try never takes what they need, so a long carousel is
    /// always finished within its price.
    pub first: u32,
    /// Where an own-key request keeps its handle, and its stable key: (database, `ig:<job>`); the slot names the
    /// slide and attempt (`<n>:<attempt>`), so a restart polls the request instead of buying it again.
    pub db: Option<sqlx::PgPool>,
    pub job: String,
    pub slot: String,
}

/// An own-key picture's listed price (`social.infographic_image`): it counts at this.
pub const OWN_PICTURE_USD: f64 = 0.02;
/// The most one gateway picture request may cost (sent as its cost cap).
pub const PICTURE_MAX_USD: f64 = 0.06;

impl Meter {
    /// Whether this slide may have picture `attempt`: the first always, a repair only from what the others leave.
    pub fn may_try(&mut self, attempt: u32) -> bool {
        if attempt == 1 {
            self.first = self.first.saturating_sub(1);
            return true;
        }
        self.max == 0 || self.submitted + self.first < self.max
    }
}

pub struct Maker {
    pub files: gtm_files::Store,
    pub providers: Option<gtm_providers::Providers>,
    pub fal_base: String,
    pub higgsfield_base: String,
    /// The wait between status checks (5 s for the gateway, 3 s for an own key, in Node).
    pub poll: Duration,
    pub own_poll: Duration,
}

static FIRST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Generate ONE image and save it as .*\n").expect("re"));
static PORTRAIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Portrait, 4:5 \(for example 1024x1280\)\.?").expect("re"));

fn http() -> reqwest::Client {
    gtm_providers::http_builder()
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap_or_default()
}
async fn fetch_bytes(u: &str, err: &str) -> Result<Vec<u8>, String> {
    let r = http().get(u).send().await.map_err(|_| err.to_owned())?;
    if !r.status().is_success() {
        return Err(err.into());
    }
    Ok(r.bytes().await.map_err(|_| err.to_owned())?.to_vec())
}

impl Maker {
    pub fn from_env(files: gtm_files::Store) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let providers = (get("PROVIDER_MODE").as_deref() != Some("mock")
            || gtm_providers::app_live())
        .then(|| {
            gtm_providers::Providers::new(
                gtm_providers::Mode::Live,
                get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                get("TREG_TOKEN"),
                Default::default(),
            )
            .ok()
        })
        .flatten();
        Self {
            files,
            providers,
            fal_base: "https://queue.fal.run".into(),
            higgsfield_base: "https://api.higgsfield.ai".into(),
            poll: Duration::from_secs(5),
            own_poll: Duration::from_secs(3),
        }
    }
    /// The gateway can answer for this company (Node `dataConnected`, asked per company).
    pub fn live(&self, company: &str) -> bool {
        self.providers
            .as_ref()
            .is_some_and(|p| p.data_connected_for(company))
    }
    async fn call(
        &self,
        endpoint: &str,
        body: &Value,
        o: gtm_providers::CallOptions,
    ) -> Result<gtm_providers::Response, String> {
        let p = self
            .providers
            .as_ref()
            .filter(|p| p.data_connected_for_endpoint(&o.workspace_id, endpoint))
            .ok_or("The picture couldn't be started")?;
        let mut attempts = gtm_providers::Attempts::default();
        p.call(
            endpoint,
            body,
            &o,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .map_err(|e| e.0)
    }

    /// One picture from the references and the prompt.
    pub async fn picture(
        &self,
        company: &str,
        ig_id: &str,
        pics: &[Vec<u8>],
        prompt: &str,
        own: Option<&Own>,
        meter: Option<&Arc<Mutex<Meter>>>,
    ) -> Result<Vec<u8>, String> {
        // The run's bound: refused before anything is uploaded or sent.
        let slot = match meter {
            Some(m) => {
                let mut m = m.lock().expect("meter");
                if m.max > 0 && m.submitted >= m.max {
                    return Err(format!(
                        "This run reached the {} pictures it was priced at, so no more were made",
                        m.max
                    ));
                }
                m.submitted += 1;
                Some((m.db.clone(), format!("{}:{}", m.job, m.slot)))
            }
            None => None,
        };
        let stamp = chrono::Utc::now().timestamp_millis();
        let mut urls = vec![];
        for (n, b) in pics.iter().enumerate() {
            let (ext, ty) = gtm_files::sniff_image(b)
                .filter(|(e, _)| *e == "webp")
                .unwrap_or(("png", "image/png"));
            let k = format!(
                "infographics/{}/ref-{}-{stamp}-{n}.{ext}",
                safe(company),
                safe(ig_id)
            );
            self.files.put(&k, b, ty).await.map_err(|e| e.to_string())?;
            urls.push(crate::pic_ref::link(&self.files, &k).await?);
        }
        let prompt = FIRST.replace(prompt, "Generate one image.\n");
        let prompt = PORTRAIT
            .replace(
                &prompt,
                "Square, 1:1 (1024x1024): design for a square frame.",
            )
            .into_owned();
        if let Some(own) = own {
            // On the company's own account: held at its listed price through the spending guard, its handle kept.
            let Some((Some(db), key)) = slot else {
                return Err("The picture couldn't be started".into());
            };
            let fal = own.provider == "fal";
            let input = if fal {
                json!({ "prompt": prompt, "image_urls": urls, "image_size": { "width": 1024, "height": 1024 }, "quality": "medium", "num_images": 1, "output_format": "png" })
            } else {
                json!({ "prompt": prompt, "image_urls": urls.iter().take(10).collect::<Vec<_>>(), "aspect_ratio": "1:1", "resolution": "1k", "quality": "medium" })
            };
            let out = crate::own_gen::run(crate::own_gen::OwnRun {
                db: &db,
                company,
                request_key: format!("ig:{key}"),
                provider: if fal { "fal" } else { "higgsfield" },
                api_key: &own.key,
                base: if fal {
                    &self.fal_base
                } else {
                    &self.higgsfield_base
                },
                path: if fal {
                    "openai/gpt-image-2.5/sunburst/edit"
                } else {
                    "xai/grok-imagine-image-2.0"
                },
                input: &input,
                wait: self.own_poll,
                polls: 90,
                listed_usd: OWN_PICTURE_USD,
            })
            .await?;
            let u = out["images"][0]["url"]
                .as_str()
                .ok_or("No picture came back from your account")?;
            return fetch_bytes(u, "Couldn't fetch the picture").await;
        }
        let mut body = json!({ "model": "gpt-image-2.5-sunburst-official", "quality": "medium", "size": "1024x1024", "prompt": prompt, "image_urls": urls });
        // Stable for this slide and try: a restart asks for the picture already started instead of buying it again.
        let key = match &slot {
            Some((Some(_), k)) => format!("ig-make:{k}"),
            _ => format!("ig-make:{ig_id}:{stamp}"),
        };
        let task = match gtm_engine::spend::task_of(company, &key).await {
            Some(t) => {
                if let Some(m) = meter {
                    m.lock().expect("meter").pictures += 1;
                }
                t
            }
            None => {
                if let Some(p) = &self.providers {
                    crate::pic_ref::host_on_wallet(p, company, &mut body).await?;
                }
                let mut o = gtm_providers::CallOptions::new(company, key.clone());
                o.max_cost_usd = Some(PICTURE_MAX_USD);
                let r = self.call("reapi.image-gen.gpt-image-2-5", &body, o).await?;
                if let Some(m) = meter {
                    let mut m = m.lock().expect("meter");
                    m.usd += r.cost_usd;
                    m.pictures += 1;
                }
                let t = r.body["id"]
                    .as_str()
                    .or(r.body["data"]["id"].as_str())
                    .ok_or("The picture couldn't be started")?
                    .to_owned();
                if matches!(&slot, Some((Some(_), _))) {
                    gtm_engine::spend::keep_task(company, &key, &t).await;
                }
                t
            }
        };
        for k in 0..60 {
            tokio::time::sleep(self.poll).await;
            let mut o = gtm_providers::CallOptions::new(company, format!("ig-poll:{task}:{k}"));
            o.method = reqwest::Method::GET;
            let s = self
                .call("reapi.tasks.get", &json!({ "id": task }), o)
                .await?;
            if let Some(m) = meter {
                m.lock().expect("meter").usd += s.cost_usd;
            }
            if s.body["status"] == "completed"
                && let Some(u) = s.body["output"]["image_urls"][0].as_str()
            {
                return fetch_bytes(u, "Couldn't fetch the result").await;
            }
            if s.body["status"] == "failed" {
                gtm_engine::spend::forget_task(company, &key).await;
                return Err("The picture failed".into());
            }
        }
        Err("The picture took too long".into())
    }

    /// The backup checker: Gemini Flash answering in text (about $0.0006 a look).
    pub async fn see_backup(
        &self,
        company: &str,
        prompt: &str,
        images: &[Vec<u8>],
    ) -> Result<String, String> {
        use base64::Engine;
        let mut parts = vec![json!({ "text": prompt })];
        for b in images {
            parts.push(json!({ "inlineData": { "mimeType": "image/jpeg", "data": base64::engine::general_purpose::STANDARD.encode(b) } }));
        }
        let body = json!({ "contents": [{ "parts": parts }], "generationConfig": { "responseModalities": ["TEXT"] } });
        let mut o = gtm_providers::CallOptions::new(
            company,
            format!(
                "ig-see:{company}:{}:{}",
                chrono::Utc::now().timestamp_millis(),
                &uuid::Uuid::new_v4().simple().to_string()[..6]
            ),
        );
        o.max_cost_usd = Some(0.2);
        o.query = [
            ("model", "gemini-3.1-flash-image"),
            (
                "fields",
                "candidates(content(parts(text)),finishReason),usageMetadata,modelVersion",
            ),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let r = self
            .call("google-ai.image-gen.gemini-3-1-flash-image", &body, o)
            .await
            .map_err(|_| "The backup checker didn't answer".to_owned())?;
        let text: String = r.body["candidates"][0]["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| p["text"].as_str().unwrap_or(""))
            .collect();
        let text = text.trim().to_owned();
        if r.status >= 400 || text.is_empty() {
            return Err("The backup checker didn't answer".into());
        }
        Ok(text)
    }
}

/// The company's own fal / Higgsfield key (Node `pipeline/ads/keys.ts` `getKey`): sealed per company in `gen_keys`.
pub async fn own_key(db: &sqlx::PgPool, company: &str, provider: &str) -> Option<String> {
    let keys = gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Gen);
    let doc: String = sqlx::query_scalar("select doc from gen_keys where company_id = $1")
        .bind(company)
        .fetch_optional(db)
        .await
        .ok()??;
    let doc: Value = serde_json::from_str(&doc).ok()?;
    let sealed = doc["keys"][provider]["sealed"].as_str()?;
    keys.open_text(&crate::gads::keys::gen_ctx(company, provider), sealed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thirteen slides at sixteen pictures: every slide is made, three get a repair, nothing past the price.
    #[test]
    fn repairs_never_take_a_slides_first_picture() {
        let mut m = Meter {
            max: 16,
            first: 13,
            ..Meter::default()
        };
        let (mut made, mut repairs) = (0, 0);
        for _ in 0..13 {
            for attempt in 1..=2 {
                if m.may_try(attempt) {
                    m.submitted += 1;
                    if attempt == 1 {
                        made += 1
                    } else {
                        repairs += 1
                    }
                }
            }
        }
        assert_eq!((made, repairs, m.submitted), (13, 3, 16));
    }

    /// A run never asks for more pictures than its hold priced, repair tries included.
    #[tokio::test]
    async fn a_run_stops_at_the_pictures_it_was_priced_at() {
        let m = Arc::new(Mutex::new(Meter {
            max: 2,
            submitted: 2,
            ..Meter::default()
        }));
        let e = Maker::from_env(gtm_files::Store {
            r2: None,
            local: std::env::temp_dir(),
            production: false,
        })
        .picture("c", "ig", &[], "A calendar", None, Some(&m))
        .await
        .expect_err("past its price");
        assert!(e.contains("2 pictures it was priced at"), "{e}");
    }
}
