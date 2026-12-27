//! Make an ad, the older job (Node `pipeline/ads/make.ts` `startAd` / `getAdJob`): a picture or a short video, 1–4
//! versions. A picture: the gateway's picture model (through the ad engine's ports) or the customer's own fal /
//! Higgsfield key. A video: the picture first, then a 6-second clip from it. Files go under ads/<company>/. Jobs live
//! in memory while running and are saved to ad_jobs on every change, so a restart can't lose them. Sizes, the fixed
//! prompt and fitting the picture come from `ads::make`.

use super::Gads;
use crate::ads::engine::Ads;
use crate::ads::make::{self as m, BrandLook, Size};
use gtm_engine::ledger::{self, Reserve};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct MakeAd {
    pub company: String,
    pub video: bool,
    pub size: &'static Size,
    pub versions: f64,
    pub headline: String,
    pub sub: Option<String>,
    pub cta: Option<String>,
    pub brief: String,
    pub motion: Option<String>,
    pub brand: BrandLook,
    pub ref_key: Option<String>,
    /// "Add company name" (asked in the form): stamped on the finished pictures.
    pub show_name: bool,
    /// The customer's own (provider, key).
    pub own: Option<(String, String)>,
    pub user: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdJob {
    pub id: String,
    pub company: String,
    pub kind: String,
    pub size: String,
    pub pay: String,
    pub state: String,
    pub versions: Vec<Value>,
    pub started_at: i64,
    pub done_at: Option<i64>,
}

/// What a durable `ad` job saves: everything but the customer's own key (its provider only).
fn make_ad_json(a: &MakeAd, for_job: Option<&str>) -> Value {
    json!({ "forJob": for_job, "companyId": a.company, "video": a.video, "size": a.size.id, "versions": a.versions, "headline": a.headline, "sub": a.sub,
        "cta": a.cta, "brief": a.brief, "motion": a.motion, "brand": a.brand, "refKey": a.ref_key, "showName": a.show_name,
        "ownProvider": a.own.as_ref().map(|o| o.0.clone()), "userId": a.user })
}

/// Carries an `ad` job on after a restart: the job as saved in ad_jobs, the customer's own key read again.
pub fn ad_runner(me: Gads, ads: Ads) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let (me, ads) = (me.clone(), ads.clone());
        async move {
            let i = &c.input;
            let st = |k: &str| i[k].as_str().map(str::to_owned);
            let company = st("companyId").unwrap_or_default();
            let size = m::size(i["size"].as_str().unwrap_or(""))
                .ok_or_else(|| "\u{0}bad ad input".to_owned())?;
            let own = match st("ownProvider") {
                Some(p) => {
                    let key = me.get_key(&company, &p).await.ok().flatten().ok_or_else(|| {
                        format!(
                            "Your {} key isn't connected any more · connect it in Settings › Pictures",
                            if p == "fal" { "fal" } else { "Higgsfield" }
                        )
                    })?;
                    Some((p, key))
                }
                None => None,
            };
            let a = MakeAd {
                company: company.clone(),
                video: i["video"] == true,
                size,
                versions: i["versions"].as_f64().unwrap_or(1.),
                headline: st("headline").unwrap_or_default(),
                sub: st("sub"),
                cta: st("cta"),
                brief: st("brief").unwrap_or_default(),
                motion: st("motion"),
                brand: serde_json::from_value(i["brand"].clone()).unwrap_or_default(),
                ref_key: st("refKey"),
                show_name: i["showName"] == true,
                own,
                user: st("userId"),
            };
            // The job as saved (every change is): back into memory so the screen and the versions read it.
            let saved: Option<(String, String, String, String, Value, f64)> = sqlx::query_as("select kind, size, pay, state, versions, (extract(epoch from started_at) * 1000)::float8 from ad_jobs where id = $1")
                .bind(&c.id)
                .fetch_optional(&me.db)
                .await
                .map_err(|e| format!("\u{0}{e}"))?;
            let Some((kind, size_id, pay, state, versions, started)) = saved else {
                return Ok(None);
            };
            if state != "making" {
                return Ok(None);
            }
            me.mem().ad_jobs.insert(
                c.id.clone(),
                AdJob {
                    id: c.id.clone(),
                    company,
                    kind,
                    size: size_id,
                    pay,
                    state,
                    versions: versions.as_array().cloned().unwrap_or_default(),
                    started_at: started.round() as i64,
                    done_at: None,
                },
            );
            // Its charges keep the job it was approved for, after a restart too: each
            // paid request is checked against that job's maximum and its plan's state and limit.
            let work = me.run_ad(&ads, a, c.id.clone(), c.resumed);
            match st("forJob") {
                Some(j) => gtm_engine::ledger::for_job(&j, work).await,
                None => work.await,
            }
            Ok(None)
        }
    })
}

/// A video version's listed price (picture and clip), as its card priced it (`creatives.ad_video`).
const VIDEO_USD: f64 = 0.22;

const MOTION: &str = "Slow, smooth camera push-in; the background and illustration move gently; every word and the logo stay perfectly still, sharp and unchanged.";

/// Pictures and clips made at the same time, whatever was asked for: the rest wait their turn (picture accounts refuse
/// a burst).
static AT_ONCE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(6);

fn rid() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    b.iter()
        .map(|x| char::from_digit(u32::from(*x) % 36, 36).unwrap_or('0'))
        .collect()
}
fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn ad_in(a: &MakeAd) -> m::AdIn {
    m::AdIn {
        company: a.company.clone(),
        size: a.size,
        headline: a.headline.clone(),
        sub: a.sub.clone(),
        cta: a.cta.clone(),
        brief: a.brief.clone(),
        brand: a.brand.clone(),
        ref_key: a.ref_key.clone(),
        show_name: a.show_name,
    }
}
async fn fetch_bytes(u: &str) -> Result<Vec<u8>, String> {
    let r = reqwest::get(u)
        .await
        .map_err(|_| "Couldn't fetch the result".to_owned())?;
    if !r.status().is_success() {
        return Err("Couldn't fetch the result".into());
    }
    Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

impl Gads {
    fn wait(&self, ms: u64) -> std::time::Duration {
        std::time::Duration::from_millis(self.poll_ms.unwrap_or(ms))
    }

    /// One queued job on the customer's fal account, polled until it's done; under the spending guard at its listed
    /// price, its request handle saved under `request_key` so a restart polls it instead of buying it again.
    #[allow(clippy::too_many_arguments)]
    pub async fn fal_run(
        &self,
        company: &str,
        request_key: String,
        key: &str,
        model: &str,
        input: &Value,
        wait_ms: u64,
        listed_usd: f64,
    ) -> Result<Value, String> {
        crate::own_gen::run(crate::own_gen::OwnRun {
            db: &self.db,
            company,
            request_key,
            provider: "fal",
            api_key: key,
            base: &self.fal_base,
            path: model,
            input,
            wait: self.wait(wait_ms),
            polls: 90,
            listed_usd,
        })
        .await
    }

    /// One queued job on the customer's Higgsfield account, polled until it's done (as [`Self::fal_run`]).
    #[allow(clippy::too_many_arguments)]
    pub async fn hf_run(
        &self,
        company: &str,
        request_key: String,
        key: &str,
        path: &str,
        input: &Value,
        wait_ms: u64,
        listed_usd: f64,
    ) -> Result<Value, String> {
        crate::own_gen::run(crate::own_gen::OwnRun {
            db: &self.db,
            company,
            request_key,
            provider: "higgsfield",
            api_key: key,
            base: &self.hf_base,
            path,
            input,
            wait: self.wait(wait_ms),
            polls: 90,
            listed_usd,
        })
        .await
    }

    async fn own_picture(
        &self,
        a: &MakeAd,
        prov: &str,
        key: &str,
        ref_url: Option<&str>,
        n: usize,
        job: &str,
    ) -> Result<Vec<u8>, String> {
        let rk = format!("ad:{job}:{n}:image");
        let listed = a.size.usd();
        let (w, h) = a.size.model;
        let prompt = m::ad_prompt(&ad_in(a), ref_url.is_some(), n);
        let out = if prov == "fal" {
            let model = if ref_url.is_some() {
                "openai/gpt-image-2.5/sunburst/edit"
            } else {
                "openai/gpt-image-2.5/sunburst/text-to-image"
            };
            let mut input = json!({ "prompt": prompt });
            if let Some(u) = ref_url {
                input["image_urls"] = json!([u]);
            }
            input["image_size"] = json!({ "width": w, "height": h });
            input["quality"] = json!("medium");
            input["num_images"] = json!(1);
            input["output_format"] = json!("jpeg");
            self.fal_run(&a.company, rk, key, model, &input, 3000, listed)
                .await?
        } else {
            let mut input = json!({ "prompt": prompt });
            if let Some(u) = ref_url {
                input["image_urls"] = json!([u]);
            }
            input["aspect_ratio"] = json!(if w == h {
                "1:1"
            } else if w < h {
                "2:3"
            } else {
                "3:2"
            });
            input["resolution"] = json!("1k");
            input["quality"] = json!("medium");
            self.hf_run(
                &a.company,
                rk,
                key,
                "xai/grok-imagine-image-2.0",
                &input,
                3000,
                listed,
            )
            .await?
        };
        let who = if prov == "fal" { "fal" } else { "Higgsfield" };
        let u = out["images"][0]["url"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(format!("{who} returned no picture"))?;
        fetch_bytes(u).await
    }

    async fn picture(
        &self,
        ads: &Ads,
        a: &MakeAd,
        ref_url: Option<&str>,
        n: usize,
        job: &str,
    ) -> Result<String, String> {
        let bytes = match &a.own {
            Some((p, k)) => self.own_picture(a, p, k, ref_url, n, job).await?,
            None => {
                let mut body = m::ad_request(&ad_in(a), ref_url, n);
                body.as_object_mut().map(|o| o.remove("endpoint"));
                ads.ports
                    .picture(&a.company, body, &format!("ad-img:{job}:{n}"))
                    .await?
            }
        };
        let out = m::fit_to(&bytes, a.size)?;
        let out = if a.show_name {
            m::name_overlay(&out, &a.brand.name, &a.brand.colors)?
        } else {
            out
        };
        let key = format!("{}{job}-{n}.jpg", m::ad_prefix(&a.company));
        ads.files
            .put(&key, &out, "image/jpeg")
            .await
            .map_err(|e| e.to_string())?;
        Ok(key)
    }

    async fn clip(
        &self,
        ads: &Ads,
        a: &MakeAd,
        key: &str,
        n: usize,
        job: &str,
    ) -> Result<(String, Option<f64>), String> {
        // The first frame: a link when the pictures are in shared storage, else the picture itself (fal and the video
        // model take it wherever they take a link; Higgsfield's goes through its upload).
        let first = crate::pic_ref::link(&ads.files, key).await?;
        let motion = a
            .motion
            .as_deref()
            .map(crate::toolkit::js::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(MOTION)
            .to_owned();
        let vkey = format!("{}{job}-{n}.mp4", m::ad_prefix(&a.company));
        if let Some((p, k)) = &a.own {
            // The clip's share of a video version's listed price (the picture's is counted on its own).
            let listed = (VIDEO_USD - a.size.usd()).max(0.);
            let rk = format!("ad:{job}:{n}:video");
            let out = if p == "fal" {
                self.fal_run(
                    &a.company,
                    rk,
                    k,
                    "fal-ai/minimax/hailuo-2.3-fast/standard/image-to-video",
                    &json!({ "image_url": first, "prompt": motion, "duration": "6" }),
                    8000,
                    listed,
                )
                .await?
            } else {
                self.hf_run(
                    &a.company,
                    rk,
                    k,
                    "minimax/hailuo-2.3/standard/image-to-video",
                    &json!({ "image_url": first, "prompt": motion, "duration": 6 }),
                    8000,
                    listed,
                )
                .await?
            };
            let u = out["video"]["url"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("No video came back")?;
            let b = fetch_bytes(u).await?;
            ads.files
                .put(&vkey, &b, "video/mp4")
                .await
                .map_err(|e| e.to_string())?;
            return Ok((vkey, None));
        }
        let p = self
            .providers
            .as_ref()
            .ok_or("Live data isn't connected yet.")?;
        let call = |endpoint: &'static str,
                    body: Value,
                    key: String,
                    q: Option<(&'static str, String)>,
                    max: Option<f64>| async move {
            let mut o = gtm_providers::CallOptions::new(&a.company, key);
            o.max_cost_usd = max;
            if let Some((k, v)) = q {
                o.method = reqwest::Method::GET;
                o.query.insert(k.into(), v);
            }
            let mut at = gtm_providers::Attempts::default();
            p.call(endpoint, &body, &o, &mut at, now())
                .await
                .map_err(|e| e.0)
        };
        // A clip already started (before a restart) is asked for again, not bought again.
        let vid = format!("ad-vid:{job}:{n}");
        let mut usd = None;
        let task = match gtm_engine::spend::task_of(&a.company, &vid).await {
            Some(t) => t,
            None => {
                let r = call("minimax.video-gen.from_image", json!({ "model": "MiniMax-Hailuo-2.3-Fast", "first_frame_image": first, "prompt": motion, "duration": 6, "resolution": "768P" }), vid.clone(), None, Some(0.2)).await?;
                usd = Some(r.cost_usd);
                let t = match &r.body["task_id"] {
                    Value::Null => return Err("The video couldn't be started".into()),
                    v => crate::toolkit::js::string(v),
                };
                gtm_engine::spend::keep_task(&a.company, &vid, &t).await;
                t
            }
        };
        for k in 0..60 {
            tokio::time::sleep(self.wait(10_000)).await;
            let s = call(
                "minimax.video-gen.task.status",
                json!({}),
                format!("ad-vpoll:{task}:{k}"),
                Some(("task_id", task.clone())),
                None,
            )
            .await?;
            if s.body["status"] == "Fail" {
                gtm_engine::spend::forget_task(&a.company, &vid).await;
                return Err("The video failed".into());
            }
            if s.body["status"] == "Success" && crate::toolkit::js::truthy(&s.body["file_id"]) {
                let f = call(
                    "minimax.video-gen.result.retrieve",
                    json!({}),
                    format!("ad-vget:{task}"),
                    Some(("file_id", crate::toolkit::js::string(&s.body["file_id"]))),
                    None,
                )
                .await?;
                let u = f.body["file"]["download_url"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("The video couldn't be fetched")?;
                let b = fetch_bytes(u).await?;
                ads.files
                    .put(&vkey, &b, "video/mp4")
                    .await
                    .map_err(|e| e.to_string())?;
                return Ok((vkey, usd));
            }
        }
        Err("The video took too long".into())
    }

    /// Save a job's progress (every state change).
    async fn persist(&self, id: &str) {
        let Some(j) = self.mem().ad_jobs.get(id).cloned() else {
            return;
        };
        self.persist_job(&j).await;
    }
    async fn persist_job(&self, j: &AdJob) {
        let _ = sqlx::query(
            "insert into ad_jobs (id, company_id, kind, size, pay, state, versions, started_at, done_at)
             values ($1,$2,$3,$4,$5,$6,$7, to_timestamp($8 / 1000.0), $9::timestamptz)
             on conflict (id) do update set state = excluded.state, versions = excluded.versions, done_at = excluded.done_at",
        )
        .bind(&j.id)
        .bind(&j.company)
        .bind(&j.kind)
        .bind(&j.size)
        .bind(&j.pay)
        .bind(&j.state)
        .bind(Value::Array(j.versions.clone()))
        .bind(j.started_at as f64)
        .bind(j.done_at.and_then(|d| crate::toolkit::js::iso(d as f64)))
        .execute(&self.db)
        .await;
    }
    fn set_version(&self, id: &str, n: usize, f: impl FnOnce(&mut Value)) {
        if let Some(j) = self.mem().ad_jobs.get_mut(id)
            && let Some(v) = j.versions.get_mut(n)
        {
            f(v);
        }
    }

    /// Starts a job; the versions are made in the background.
    pub async fn start_ad(&self, ads: &Ads, a: MakeAd) -> AdJob {
        let id = rid();
        // As many as were asked for (the price on the card is for each); a few are made at a time.
        let n = a.versions.clamp(1., 1000.).floor() as usize;
        let job = AdJob {
            id: id.clone(),
            company: a.company.clone(),
            kind: if a.video { "video" } else { "image" }.into(),
            size: a.size.id.into(),
            pay: a
                .own
                .as_ref()
                .map_or_else(|| "credits".to_owned(), |o| o.0.clone()),
            state: "making".into(),
            versions: vec![json!({ "state": "making" }); n],
            started_at: now(),
            done_at: None,
        };
        self.mem().ad_jobs.insert(id.clone(), job.clone());
        self.persist_job(&job).await;
        // A durable job (kind `ad`, same id): a restart while it runs no longer stops it; the worker carries on the
        // versions not made yet. The customer's own key is never saved with it (read again when it carries on).
        // The job the versions are made for (a creatives.make job): their charges keep it, made in the background too
        //, and after a restart (saved with the durable job's input).
        let charged_for = gtm_engine::ledger::current_job().map(|u| u.to_string());
        let input = make_ad_json(&a, charged_for.as_deref());
        let first = std::sync::Arc::new(std::sync::Mutex::new(Some(a)));
        let (me, ads2) = (self.clone(), ads.clone());
        let run = crate::durable::runner(move |c: crate::durable::Ctx| {
            let (me, ads, first, charged_for) =
                (me.clone(), ads2.clone(), first.clone(), charged_for.clone());
            async move {
                let taken = first.lock().expect("first").take();
                match taken {
                    Some(a) => {
                        let work = me.run_ad(&ads, a, c.id.clone(), false);
                        match charged_for {
                            Some(j) => gtm_engine::ledger::for_job(&j, work).await,
                            None => work.await,
                        }
                        Ok(None)
                    }
                    None => ad_runner(me, ads)(c).await,
                }
            }
        });
        if let Err(e) = crate::durable::start(
            &self.db,
            "ad",
            &job.company,
            input,
            json!({}),
            Some(id.clone()),
            run,
        )
        .await
        {
            eprintln!("ad start {e}");
            if let Some(j) = self.mem().ad_jobs.get_mut(&id) {
                for v in &mut j.versions {
                    v["state"] = json!("failed");
                    v["error"] = json!("That didn't start. Try again.");
                }
                j.state = "failed".into();
                j.done_at = Some(now());
            }
            self.persist(&id).await;
            return self.mem().ad_jobs.get(&id).cloned().unwrap_or(job);
        }
        job
    }

    /// Makes the versions not made yet. `resumed`: carried on after a restart (a version cut off mid-way keeps its hold
    /// and asks for what was already started).
    async fn run_ad(&self, ads: &Ads, a: MakeAd, id: String, resumed: bool) {
        // A set of many sizes and variants is made in batches, not all at once.
        let _turn = crate::ads::engine::MAKING.acquire().await;
        let me = self.clone();
        if resumed {
            // A picture already made is kept: only the clip carries on (its saved request is polled again); else the picture's own saved request is. The version's hold stays with it: its paid requests are
            // already part of it.
            if let Some(j) = me.mem().ad_jobs.get_mut(&id) {
                for v in &mut j.versions {
                    if v["state"] == "animating" && v["key"].as_str().is_none() {
                        v["state"] = json!("making");
                    }
                }
            }
            me.persist(&id).await;
        }
        let todo: Vec<usize> = me
            .mem()
            .ad_jobs
            .get(&id)
            .map(|j| {
                j.versions
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| v["state"] != "ready" && v["state"] != "failed")
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default();
        // The customer's own account always runs for real; the gateway needs its token (else stand-ins).
        let live = a.own.is_some() || ads.ports.live(&a.company);
        {
            let ads = ads.clone();
            // A reference that can't be read fails the version: never made without it in silence.
            let ref_url = match a.ref_key.as_deref().filter(|_| live) {
                Some(k) => crate::pic_ref::link(&ads.files, k).await.map(Some),
                None => Ok(None),
            };
            let one = |v: usize| {
                let (me, ads, a, id, ref_url) = (
                    me.clone(),
                    ads.clone(),
                    a.clone(),
                    id.clone(),
                    ref_url.clone(),
                );
                async move {
                    let _turn = AT_ONCE.acquire().await;
                    let mut hold: Option<String> = None;
                    let r: Result<(), String> = async {
                        let left = me
                            .mem()
                            .ad_jobs
                            .get(&id)
                            .and_then(|j| j.versions.get(v)?["hold"].as_str().map(str::to_owned))
                            .filter(|_| resumed);
                        if let Some(h) = left
                            && gtm_engine::spend::take_over(&me.db, &a.company, &h).await
                        {
                            if live && a.own.is_none() {
                                hold = Some(h);
                            } else {
                                // Carried on another way (no live data now): its hold goes back.
                                let _ = ledger::refund(&me.db, &h).await;
                            }
                        }
                        if live && a.own.is_none() && hold.is_none() {
                            let r = ledger::reserve(
                                &me.db,
                                Reserve {
                                    company: &a.company,
                                    user: a.user.as_deref().unwrap_or("app"),
                                    agent: "creatives",
                                    action_key: if a.video {
                                        "creatives.ad_video"
                                    } else {
                                        "creatives.ad_image"
                                    },
                                    units: 1.,
                                    reference: &format!("ad:{id}:{v}"),
                                    credits: None,
                                    why: "",
                                },
                                me.credits,
                            )
                            .await
                            .map_err(|e| e.to_string())?;
                            hold = Some(r.id.to_string());
                            // Kept on the version while it's made, so a restart can give the money back.
                            me.set_version(&id, v, |x| x["hold"] = json!(r.id.to_string()));
                            me.persist(&id).await;
                        }
                        let made = me
                            .mem()
                            .ad_jobs
                            .get(&id)
                            .and_then(|j| j.versions.get(v).cloned())
                            .filter(|x| x["state"] == "animating")
                            .and_then(|x| x["key"].as_str().map(str::to_owned));
                        let key = if let Some(k) = made.filter(|_| a.video) {
                            k
                        } else if live {
                            me.picture(&ads, &a, ref_url.clone()?.as_deref(), v, &id)
                                .await?
                        } else if crate::outbound::wf::app_live() {
                            // A live app never makes a stand-in picture: it says a key is needed.
                            return Err(gtm_providers::NEED_DATA_KEY.into());
                        } else {
                            let reference = match &a.ref_key {
                                Some(k) => ads.files.read_local(k).await,
                                None => None,
                            };
                            let out = m::stand_in(&ad_in(&a), v, reference.as_deref())?;
                            let out = if a.show_name {
                                m::name_overlay(&out, &a.brand.name, &a.brand.colors)?
                            } else {
                                out
                            };
                            let key = format!("{}{id}-{v}.jpg", m::ad_prefix(&a.company));
                            ads.files
                                .put(&key, &out, "image/jpeg")
                                .await
                                .map_err(|e| e.to_string())?;
                            key
                        };
                        me.set_version(&id, v, |x| x["key"] = json!(key));
                        let mut clip_usd = None;
                        if a.video {
                            if !live {
                                return Err("Video needs the live connection".into());
                            }
                            me.set_version(&id, v, |x| x["state"] = json!("animating"));
                            me.persist(&id).await;
                            let (video, usd) = me.clip(&ads, &a, &key, v, &id).await?;
                            clip_usd = usd.filter(|u| *u > 0.);
                            me.set_version(&id, v, |x| x["video"] = json!(video));
                        }
                        me.set_version(&id, v, |x| x["state"] = json!("ready"));
                        if let Some(h) = &hold {
                            // A clip's real price is on its own paid requests, taken into this row; when the answer
                            // didn't say one, the listed price. What was held above it goes back either way.
                            let usd = match (a.video, clip_usd) {
                                (true, Some(u)) => u,
                                (true, None) => VIDEO_USD,
                                _ => a.size.usd(),
                            };
                            let _ =
                                ledger::settle(&me.db, h, usd, None, None, None, me.credits).await;
                            me.set_version(&id, v, |x| {
                                if let Some(o) = x.as_object_mut() {
                                    o.remove("hold");
                                }
                            });
                        }
                        Ok(())
                    }
                    .await;
                    if let Err(e) = r {
                        if let Some(h) = &hold {
                            let _ = ledger::refund(&me.db, h).await;
                        }
                        me.set_version(&id, v, |x| {
                            if let Some(o) = x.as_object_mut() {
                                o.remove("hold");
                            }
                            x["state"] = json!("failed");
                            x["error"] = json!(if e.is_empty() {
                                "Something went wrong".to_owned()
                            } else {
                                e
                            });
                        });
                    }
                    me.persist(&id).await;
                }
            };
            futures::future::join_all(todo.into_iter().map(one)).await;
            if let Some(j) = me.mem().ad_jobs.get_mut(&id) {
                j.state = if j.versions.iter().any(|v| v["state"] == "ready") {
                    "ready"
                } else {
                    "failed"
                }
                .into();
                j.done_at = Some(now());
            }
            me.persist(&id).await;
        }
        // Memory only holds running jobs; finished ones are read back from the database.
        let me2 = me.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
            me2.mem().ad_jobs.remove(&id);
        });
    }

    /// A job by id: from memory while this server runs it, else from the database. A saved job still "making" that no
    /// server is running was cut off by a restart: its unfinished versions are marked so the person can make them again.
    pub async fn get_ad_job(&self, id: &str) -> Option<AdJob> {
        // The credit hold is kept with each version while it's made; never shown.
        let strip = |mut j: AdJob| {
            for v in &mut j.versions {
                if let Some(o) = v.as_object_mut() {
                    o.remove("hold");
                }
            }
            j
        };
        if let Some(j) = self.mem().ad_jobs.get(id).cloned() {
            return Some(strip(j));
        }
        type Row = (
            String,
            String,
            String,
            String,
            String,
            String,
            Value,
            f64,
            Option<f64>,
        );
        let r: Row = sqlx::query_as("select id, company_id, kind, size, pay, state, versions, (extract(epoch from started_at) * 1000)::float8, (extract(epoch from done_at) * 1000)::float8 from ad_jobs where id = $1")
            .bind(id)
            .fetch_optional(&self.db)
            .await
            .ok()
            .flatten()?;
        let mut j = AdJob {
            id: r.0,
            company: r.1,
            kind: r.2,
            size: r.3,
            pay: r.4,
            state: r.5,
            versions: r.6.as_array().cloned().unwrap_or_default(),
            started_at: r.7.round() as i64,
            done_at: r.8.map(|d| d.round() as i64),
        };
        // Still running here or carried on by the worker: it's still making. Only a job durable says stopped (or
        // one with no durable row) is marked so the person can make it again.
        let d = crate::durable::get(&self.db, "ad", id, &j.company).await;
        if j.state == "making" && d.as_ref().is_some_and(|d| d.state == "running") {
            return Some(strip(j));
        }
        if j.state == "making" {
            let why = d
                .and_then(|d| d.error)
                .unwrap_or_else(|| "Stopped · make it again".into());
            for v in &mut j.versions {
                if v["state"] == "making" || v["state"] == "animating" {
                    // Its hold goes back: the picture was never finished.
                    if let Some(h) = v["hold"].as_str() {
                        let _ = ledger::refund(&self.db, h).await;
                    }
                    v["state"] = json!("failed");
                    v["error"] = json!(why);
                }
                if let Some(o) = v.as_object_mut() {
                    o.remove("hold");
                }
            }
            j.state = if j.versions.iter().any(|v| v["state"] == "ready") {
                "ready"
            } else {
                "failed"
            }
            .into();
            j.done_at = Some(now());
            self.persist_job(&j).await;
        }
        Some(strip(j))
    }

    /// Make an ad's limit: more than 40 asks in an hour from one company is refused (true = refuse).
    pub fn ad_limited(&self, company: &str) -> bool {
        let t = now();
        let mut m = self.mem();
        let h = m.hits.entry(company.to_owned()).or_default();
        h.retain(|x| *x > t - 3_600_000);
        h.push(t);
        h.len() > 40
    }
}
