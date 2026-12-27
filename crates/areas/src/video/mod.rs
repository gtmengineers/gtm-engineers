//! Video as recipes run by the customer's own Claude Code or Codex.
//!
//! The app ships no video tools. A video job is one folder on this computer; we write the customer's recording, their
//! choices and a recipe into it (plain instructions plus small fixed scripts, `recipe/`), then run their Claude Code or
//! Codex on that folder only. The AI decides (which moments, the hook, the framing); the recipe's fixed commands do the
//! cutting and captions, so two runs of the same plan give the same video. The first job fetches ffmpeg and a free
//! local speech tool from a pinned list, checked by fingerprint, into a shared tools folder.
//!
//! Four kinds: `talk` (a talking-head video from their own recording), `webinar` (clips from a long recording),
//! `recreate` (a storyboard for their product in the shape of a reference ad, then shots on their own fal / Higgsfield
//! key), `presenter` (a script spoken by a presenter, on their own key). Two human reviews: the plan before anything is
//! made (`stage: "plan"`), and each finished clip (`stage: "review"`).
//!
//! A job's state is `job.json` in its folder (the app's own design); the running step is a durable job, so a restart
//! carries on from the files already made.
pub mod cli;
pub mod paid;
pub mod plan;

use cli::Engine;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

pub const PART_BYTES: u64 = 8 * 1024 * 1024;
/// The largest recording we take (a two-hour webinar at a normal bitrate).
pub const MAX_BYTES: u64 = 6 * 1024 * 1024 * 1024;
pub const NEED_AI: &str = "Connect Claude Code or Codex to make videos";
pub const KINDS: [&str; 4] = ["talk", "webinar", "recreate", "presenter"];

const STEP_SH: &str = include_str!("recipe/step.sh");
const TOOLS_LOCK: &str = include_str!("recipe/tools.lock");
const FILES: [(&str, &str); 4] = [
    ("words.awk", include_str!("recipe/words.awk")),
    ("heard.awk", include_str!("recipe/heard.awk")),
    ("cuts.awk", include_str!("recipe/cuts.awk")),
    ("filter.awk", include_str!("recipe/filter.awk")),
];
fn recipe_for(name: &str) -> &'static str {
    match name {
        "talk" => include_str!("recipe/plan-talk.md"),
        "webinar" => include_str!("recipe/plan-webinar.md"),
        "recreate" => include_str!("recipe/plan-recreate.md"),
        "finish" => include_str!("recipe/plan-finish.md"),
        _ => include_str!("recipe/make.md"),
    }
}

/// A refusal the screen shows as is: (HTTP status, plain words).
pub type Fail = (u16, String);
fn say<T>(code: u16, m: &str) -> Result<T, Fail> {
    Err((code, m.to_owned()))
}

/// Everything video needs from outside.
#[derive(Clone)]
pub struct Video {
    pub db: PgPool,
    /// Job folders: `<root>/<company>/<job>/`.
    pub root: PathBuf,
    /// The shared tools folder (fetched once, reused by every job).
    pub tools: PathBuf,
    /// Tests: a stand-in for the CLI.
    pub cli: Option<(Engine, PathBuf)>,
    /// Tests: false = no AI on this computer (nothing is looked up).
    pub detect: bool,
    /// Tests: the picture-model key, instead of the company's saved one.
    pub test_pay: Option<(String, String)>,
    /// Tests: a stand-in for the speech services' address (ElevenLabs, OpenAI).
    pub hear_at: Option<String>,
    pub paid: paid::Gen,
    pub files: gtm_files::Store,
}

static LOCK: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);
type AiSeen = Option<(std::time::Instant, Option<(Engine, PathBuf)>)>;
static AI: LazyLock<std::sync::Mutex<AiSeen>> = LazyLock::new(Default::default);

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn safe_id(s: &str) -> bool {
    (6..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
fn short(v: &Value, max: usize) -> String {
    let t: String = v
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    t.trim().chars().take(max).collect()
}

impl Video {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let uploads = get("UPLOADS_DIR").map_or_else(
            || std::env::current_dir().unwrap_or_default().join(".uploads"),
            PathBuf::from,
        );
        // Beside the uploads, not inside: the tools are the same for everyone and never belong in a backup.
        let tools = get("VIDEO_TOOLS_DIR").map_or_else(
            || {
                uploads
                    .parent()
                    .map_or_else(|| uploads.join(".video-tools"), |p| p.join("video-tools"))
            },
            PathBuf::from,
        );
        let cli = match (
            get("VIDEO_CLI"),
            get("VIDEO_CLI_KIND").and_then(|k| Engine::from_id(&k)),
        ) {
            (Some(p), k) => Some((k.unwrap_or(Engine::Claude), PathBuf::from(p))),
            _ => None,
        };
        Video {
            db,
            root: uploads.join("video"),
            tools,
            cli,
            detect: true,
            test_pay: None,
            hear_at: None,
            paid: paid::Gen::from_env(),
            files: gtm_files::Store::from_env(),
        }
    }

    /// The customer's Claude Code, else Codex, installed and signed in on this computer (looked up at most once a
    /// minute). `VIDEO_ENGINE=codex` prefers Codex.
    pub async fn engine(&self) -> Option<(Engine, PathBuf)> {
        if let Some(c) = &self.cli {
            return Some(c.clone());
        }
        if !self.detect {
            return None;
        }
        if let Some((at, v)) = AI.lock().expect("ai").clone()
            && at.elapsed() < Duration::from_secs(60)
        {
            return v;
        }
        let order = if std::env::var("VIDEO_ENGINE").as_deref() == Ok("codex") {
            [Engine::Codex, Engine::Claude]
        } else {
            [Engine::Claude, Engine::Codex]
        };
        let mut found = None;
        for e in order {
            if let Some(bin) = cli::ready(e).await {
                found = Some((e, bin));
                break;
            }
        }
        *AI.lock().expect("ai") = Some((std::time::Instant::now(), found.clone()));
        found
    }
    pub async fn ai(&self) -> Value {
        match self.engine().await {
            Some((e, _)) => json!({ "ready": true, "engine": e.id(), "name": e.name() }),
            None => json!({ "ready": false, "say": NEED_AI }),
        }
    }

    fn dir(&self, company: &str, id: &str) -> Option<PathBuf> {
        (safe_id(company) && safe_id(id)).then(|| self.root.join(company).join(id))
    }
    async fn read(&self, company: &str, id: &str) -> Option<Value> {
        let d = self.dir(company, id)?;
        let t = tokio::fs::read_to_string(d.join("job.json")).await.ok()?;
        serde_json::from_str(&t).ok()
    }
    async fn write(&self, job: &Value) -> Result<(), Fail> {
        let (co, id) = (
            job["company"].as_str().unwrap_or(""),
            job["id"].as_str().unwrap_or(""),
        );
        let d = self.dir(co, id).ok_or((400, "Bad request".to_owned()))?;
        let tmp = d.join(format!("job.json.{}.tmp", uuid::Uuid::new_v4().simple()));
        let body = serde_json::to_vec_pretty(job).unwrap_or_default();
        let ok = tokio::fs::create_dir_all(&d).await.is_ok()
            && tokio::fs::write(&tmp, body).await.is_ok()
            && tokio::fs::rename(&tmp, d.join("job.json")).await.is_ok();
        if ok {
            Ok(())
        } else {
            say(500, "The video couldn't be saved · check the disk has room")
        }
    }
    /// Read, change, write, one at a time in this process.
    async fn change(
        &self,
        company: &str,
        id: &str,
        f: impl FnOnce(&mut Value),
    ) -> Result<Value, Fail> {
        let _g = LOCK.lock().await;
        let mut job = self
            .read(company, id)
            .await
            .ok_or((404, "Video not found".to_owned()))?;
        f(&mut job);
        job["updated_at"] = json!(now());
        self.write(&job).await?;
        Ok(job)
    }

    /// The company's videos, newest first (`kind` narrows it).
    pub async fn list(&self, company: &str, kind: Option<&str>) -> Vec<Value> {
        let mut out = vec![];
        if !safe_id(company) {
            return out;
        }
        let Ok(mut rd) = tokio::fs::read_dir(self.root.join(company)).await else {
            return out;
        };
        while let Ok(Some(e)) = rd.next_entry().await {
            let id = e.file_name().to_string_lossy().into_owned();
            if let Some(job) = self.read(company, &id).await
                && kind.is_none_or(|k| job["kind"] == k)
            {
                out.push(self.view(&job, false).await);
            }
        }
        out.sort_by(|a, b| b["created_at"].as_str().cmp(&a["created_at"].as_str()));
        out
    }

    /// Start a video. Footage kinds answer with the piece size for the upload; a presenter video starts at once.
    pub async fn create(&self, company: &str, person: &str, b: &Value) -> Result<Value, Fail> {
        let kind = b["kind"].as_str().unwrap_or("talk");
        if !KINDS.contains(&kind) {
            return say(400, "Bad request");
        }
        if self.engine().await.is_none() {
            return say(409, NEED_AI);
        }
        let size = b["size"].as_u64().unwrap_or(0);
        let name = short(&b["name"], 120);
        let needs_file = kind != "presenter";
        if needs_file && (size == 0 || size > MAX_BYTES) {
            return say(
                400,
                if size == 0 {
                    "Pick a recording"
                } else {
                    "That recording is over 6 GB · export a smaller one"
                },
            );
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        if needs_file
            && !["mp4", "mov", "m4v", "webm", "mkv", "mp3", "m4a", "wav"].contains(&ext.as_str())
        {
            return say(400, "Upload a video file (MP4, MOV or WebM)");
        }
        let script = short(&b["script"], 50_000);
        let mut pay = None;
        if kind == "presenter" {
            // Any length: a long script is filmed in takes and joined (phase_shoot).
            if script.trim().is_empty() {
                return say(400, "Write what they say");
            }
            pay = Some(self.pay(company).await.ok_or((409, NEED_KEY.to_owned()))?.0);
        }
        let shape = b["shape"]
            .as_str()
            .filter(|s| ["1:1", "16:9"].contains(s))
            .unwrap_or("9:16");
        // The person's own numbers. Under 2 seconds nothing is said (plan::check_plan).
        let lo = b["clip_min"].as_f64().unwrap_or(30.0).max(2.0);
        let hi = b["clip_max"].as_f64().unwrap_or(60.0).max(lo);
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_owned();
        let color = short(&b["brand"]["color"], 9);
        let job = json!({
            "id": id, "company": company, "by": person, "kind": kind,
            "name": if name.is_empty() { "Presenter video".into() } else { name },
            "created_at": now(), "updated_at": now(),
            "size": size, "received": 0, "ext": ext,
            "stage": if needs_file { "uploading" } else { "making" },
            "choices": {
                "shape": shape,
                "pace": if b["pace"] == "natural" { "natural" } else { "tight" },
                "captions": b["captions"] != false,
                "clips": b["clips"].as_u64().unwrap_or(5).max(1),
                "clip_secs": [lo, hi],
                "topic": short(&b["topic"], 300), "note": short(&b["note"], 600),
                "product": short(&b["product"], 800), "audience": short(&b["audience"], 300),
                "script": script, "presenter": short(&b["presenter"], 64),
            },
            "brand": { "name": short(&b["brand"]["name"], 80), "color": if color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit()) { color } else { String::new() } },
            "pay": pay,
        });
        let d = self
            .dir(company, &id)
            .ok_or((400, "Bad request".to_owned()))?;
        tokio::fs::create_dir_all(d.join("work/in"))
            .await
            .map_err(|_| (500, "The video couldn't be saved".to_owned()))?;
        self.write(&job).await?;
        if !needs_file {
            self.start(company, &id, "shoot").await?;
        }
        Ok(json!({ "id": id, "partBytes": PART_BYTES }))
    }

    /// One piece of the recording, in order. The last piece starts the plan.
    pub async fn upload(
        &self,
        company: &str,
        id: &str,
        part: u64,
        bytes: &[u8],
    ) -> Result<Value, Fail> {
        use tokio::io::AsyncWriteExt;
        let job = self
            .read(company, id)
            .await
            .ok_or((404, "Video not found".to_owned()))?;
        if job["stage"] != "uploading" {
            return say(409, "This recording is already uploaded");
        }
        let (size, got) = (
            job["size"].as_u64().unwrap_or(0),
            job["received"].as_u64().unwrap_or(0),
        );
        if part * PART_BYTES != got {
            // The same piece sent twice (a retry): say where we are.
            return Ok(json!({ "received": got, "done": false }));
        }
        if bytes.is_empty() || bytes.len() as u64 > PART_BYTES || got + bytes.len() as u64 > size {
            return say(400, "That piece doesn't fit the recording");
        }
        let d = self
            .dir(company, id)
            .ok_or((400, "Bad request".to_owned()))?;
        let ext = job["ext"].as_str().unwrap_or("mp4");
        let part_file = d.join("work/in/upload.part");
        let mut f = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_file)
            .await
            .map_err(|_| {
                (
                    500,
                    "The recording couldn't be saved · check the disk has room".to_owned(),
                )
            })?;
        f.write_all(bytes).await.map_err(|_| {
            (
                500,
                "The recording couldn't be saved · check the disk has room".to_owned(),
            )
        })?;
        f.flush().await.ok();
        let now_got = got + bytes.len() as u64;
        let done = now_got >= size;
        if done {
            let _ = tokio::fs::rename(&part_file, d.join(format!("work/in/source.{ext}"))).await;
        }
        self.change(company, id, |j| {
            j["received"] = json!(now_got);
            if done {
                j["stage"] = json!("planning");
            }
        })
        .await?;
        if done {
            self.start(company, id, "plan").await?;
        }
        Ok(json!({ "received": now_got, "done": done }))
    }

    /// One video as the screen shows it.
    pub async fn get(&self, company: &str, id: &str) -> Option<Value> {
        let job = self.read(company, id).await?;
        Some(self.view(&job, true).await)
    }

    async fn view(&self, job: &Value, full: bool) -> Value {
        let (co, id) = (
            job["company"].as_str().unwrap_or(""),
            job["id"].as_str().unwrap_or(""),
        );
        let mut stage = job["stage"].as_str().unwrap_or("failed").to_owned();
        let mut error = job["error"].clone();
        let (mut step, mut pct) = (Value::Null, Value::Null);
        let running = ["planning", "making"].contains(&stage.as_str());
        if running {
            // The recipe's own progress lines; a run that stopped with its process reads as stopped.
            if let Some(d) = self.dir(co, id)
                && let Ok(t) = tokio::fs::read_to_string(d.join("work/progress.log")).await
            {
                for l in t.lines().rev().take(40) {
                    let (p, label) = l.split_once('|').unwrap_or(("", l));
                    if step.is_null() && p != "x" {
                        step = json!(label);
                    }
                    if pct.is_null()
                        && let Ok(n) = p.parse::<u8>()
                    {
                        pct = json!(n.min(99));
                    }
                }
            }
            if let Some(run) = job["run"].as_str()
                && let Some(r) = crate::durable::get(&self.db, "video", run, co).await
                && r.state == "failed"
            {
                stage = "failed".into();
                error = json!(r.error.unwrap_or_else(|| crate::durable::STOPPED.into()));
            }
        }
        let file = |f: &str| {
            format!(
                "/api/video/{id}/file?f={f}&v={}",
                job["made_n"].as_u64().unwrap_or(0)
            )
        };
        let clips: Vec<Value> = job["clips"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                let n = c["n"].as_u64().unwrap_or(0);
                let mut c = c.clone();
                c["video"] = json!(file(&format!("clip-{n}.mp4")));
                c["cover"] = json!(file(&format!("clip-{n}.jpg")));
                c
            })
            .collect();
        let waiting = match stage.as_str() {
            "plan" => "plan",
            "review" if clips.iter().any(|c| c["state"] == "ready") => "clips",
            _ => "",
        };
        let mut v = json!({
            "id": id, "kind": job["kind"], "name": job["name"], "created_at": job["created_at"],
            "stage": stage, "step": step, "pct": pct, "error": error, "failed_stage": job["failed_stage"],
            "engine": job["engine"], "choices": job["choices"], "size": job["size"], "received": job["received"],
            "clips": clips, "waiting": waiting, "stand_in": job["stand_in"],
            "tools_ready": tools_ready(&self.tools),
            // The older "your turn" list reads these two.
            "job": { "id": id, "name": job["name"] }, "status": { "stage": stage },
        });
        if full {
            v["plan"] = job["plan"].clone();
            v["duration"] = job["duration"].clone();
            v["used"] = job["used"].clone();
            v["said"] = job["said"].clone();
        }
        v
    }

    /// A finished file of a job, for the player: `clip-3.mp4`, `clip-3.jpg`, `frames/shot-02.jpg`.
    pub fn file(&self, company: &str, id: &str, f: &str) -> Option<PathBuf> {
        static OK: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"^(clip-\d{1,2}\.(mp4|jpg)|frames/(shot-\d{2}|at-\d{5})\.jpg)$")
                .expect("re")
        });
        if !OK.is_match(f) {
            return None;
        }
        let d = self.dir(company, id)?.join("work");
        let p = if f.starts_with("frames/") {
            d.join(f)
        } else {
            d.join("out").join(f)
        };
        p.is_file().then_some(p)
    }

    /// The customer's buttons.
    pub async fn act(&self, company: &str, id: &str, b: &Value) -> Result<Value, Fail> {
        let job = self
            .read(company, id)
            .await
            .ok_or((404, "Video not found".to_owned()))?;
        let stage = job["stage"].as_str().unwrap_or("");
        let kind = job["kind"].as_str().unwrap_or("");
        match b["action"].as_str().unwrap_or("") {
            // Review 1: the plan, with the customer's edits (titles, hooks, which clips; a storyboard's lines).
            "approve_plan" => {
                if stage != "plan" {
                    return say(409, "This plan is already approved");
                }
                if self.engine().await.is_none() {
                    return say(409, NEED_AI);
                }
                let mut plan = job["plan"].clone();
                if kind == "recreate" {
                    if self.pay(company).await.is_none() {
                        return say(409, NEED_KEY);
                    }
                    for (i, s) in plan["shots"]
                        .as_array_mut()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let e = &b["shots"][i];
                        for k in ["shows", "says", "onscreen"] {
                            if e[k].is_string() {
                                s[k] = json!(short(&e[k], if k == "onscreen" { 60 } else { 300 }));
                            }
                        }
                    }
                    let plan = plan::check_board(&plan).map_err(|e| (400, cap(&e)))?;
                    self.change(company, id, |j| {
                        j["plan"] = plan;
                        j["board"] = j["plan"].clone();
                        j["stage"] = json!("making");
                        j["approved_plan_at"] = json!(now());
                    })
                    .await?;
                    self.start(company, id, "shoot").await?;
                } else {
                    let mut kept = 0;
                    for (i, c) in plan["clips"]
                        .as_array_mut()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let e = &b["clips"][i];
                        if e["title"].is_string() {
                            c["title"] = json!(short(&e["title"], 80));
                        }
                        if e["hook"].is_string() {
                            c["hook"] = json!(short(&e["hook"], 48));
                        }
                        c["keep"] = json!(e["keep"] != false);
                        if c["keep"] == true {
                            kept += 1;
                        }
                    }
                    if kept == 0 {
                        return say(400, "Keep at least one clip");
                    }
                    self.change(company, id, |j| {
                        j["plan"] = plan;
                        j["stage"] = json!("making");
                        j["approved_plan_at"] = json!(now());
                    })
                    .await?;
                    self.start(company, id, "make").await?;
                }
            }
            // "Change it", in words: the AI plans again with the note (from the plan or from a finished clip).
            "change" => {
                if !["plan", "review", "approved"].contains(&stage)
                    || !["talk", "webinar", "recreate"].contains(&kind)
                    || (kind == "recreate" && stage != "plan")
                {
                    return say(409, "This can't be changed right now");
                }
                let note = short(&b["note"], 600);
                if note.len() < 3 {
                    return say(400, "Say what to change");
                }
                if self.engine().await.is_none() {
                    return say(409, NEED_AI);
                }
                self.change(company, id, |j| {
                    let mut said = j["said"].as_array().cloned().unwrap_or_default();
                    said.push(json!(note));
                    j["said"] = json!(said);
                    j["stage"] = json!("planning");
                })
                .await?;
                self.start(company, id, "plan").await?;
            }
            // Review 2: each finished clip.
            "approve_clip" | "unapprove_clip" => {
                if !["review", "approved"].contains(&stage) {
                    return say(409, "This clip isn't ready yet");
                }
                let n = b["n"].as_u64().unwrap_or(0);
                let to = if b["action"] == "approve_clip" {
                    "approved"
                } else {
                    "ready"
                };
                let mut found = false;
                self.change(company, id, |j| {
                    for c in j["clips"].as_array_mut().into_iter().flatten() {
                        if c["n"] == n {
                            c["state"] = json!(to);
                            found = true;
                        }
                    }
                    let all = j["clips"]
                        .as_array()
                        .is_some_and(|a| a.iter().all(|c| c["state"] == "approved"));
                    j["stage"] = json!(if all { "approved" } else { "review" });
                })
                .await?;
                if !found {
                    return say(404, "Clip not found");
                }
            }
            "retry" => {
                let v = self.view(&job, false).await;
                if v["stage"] != "failed" {
                    return say(409, "Nothing to try again");
                }
                if self.engine().await.is_none() {
                    return say(409, NEED_AI);
                }
                let phase = match job["failed_stage"].as_str().or(job["phase"].as_str()) {
                    Some(p @ ("make" | "shoot" | "finish")) => p.to_owned(),
                    _ => "plan".to_owned(),
                };
                // A shot that may have been sent without an answer said so; pressing this is the person's yes to make it
                // again. One the provider is still making, or made, is taken, never bought twice.
                crate::own_gen::again(&self.db, company, &format!("video:{id}:"))
                    .await
                    .map_err(|_| (500, "The video couldn't be started".to_owned()))?;
                self.change(company, id, |j| {
                    j["stage"] = json!(if phase == "plan" {
                        "planning"
                    } else {
                        "making"
                    });
                    j["error"] = Value::Null;
                })
                .await?;
                self.start(company, id, &phase).await?;
            }
            "delete" => {
                if let Some(d) = self.dir(company, id) {
                    let _ = tokio::fs::remove_dir_all(d).await;
                }
                return Ok(json!({ "ok": true }));
            }
            _ => return say(400, "Unknown request"),
        }
        Ok(self.get(company, id).await.unwrap_or_default())
    }

    /// The customer's own picture-model key: fal first, then Higgsfield.
    pub async fn pay(&self, company: &str) -> Option<(String, String)> {
        if self.test_pay.is_some() {
            return self.test_pay.clone();
        }
        for p in ["fal", "higgsfield"] {
            if let Some(k) = crate::infographics::maker::own_key(&self.db, company, p).await {
                return Some((p.to_owned(), k));
            }
        }
        None
    }

    async fn start(&self, company: &str, id: &str, phase: &str) -> Result<(), Fail> {
        let run = crate::durable::start(
            &self.db,
            "video",
            company,
            json!({ "job": id, "phase": phase }),
            json!({}),
            None,
            runner(self.clone()),
        )
        .await
        .map_err(|_| (500, "The video couldn't be started".to_owned()))?;
        let phase = phase.to_owned();
        self.change(company, id, |j| {
            j["run"] = json!(run);
            j["phase"] = json!(phase);
            j["error"] = Value::Null;
        })
        .await?;
        Ok(())
    }

    fn write_recipe(&self, work: &Path, which: &str) -> std::io::Result<()> {
        let r = work.join("recipe");
        std::fs::create_dir_all(&r)?;
        for d in ["in", "tmp", "frames", "out", "make"] {
            std::fs::create_dir_all(work.join(d))?;
        }
        std::fs::write(r.join("step.sh"), STEP_SH)?;
        std::fs::write(r.join("tools.lock"), TOOLS_LOCK)?;
        for (n, t) in FILES {
            std::fs::write(r.join(n), t)?;
        }
        // The tools folder's path, quoted for the shell (the app's data folder has a space in it on a Mac).
        std::fs::write(
            r.join("env"),
            format!(
                "TOOLS='{}'\n",
                self.tools.display().to_string().replace('\'', "'\\''")
            ),
        )?;
        std::fs::write(work.join("RECIPE.md"), recipe_for(which))?;
        let _ = std::fs::remove_file(work.join("progress.log"));
        Ok(())
    }

    /// The company's own speech key, when it saved one (Creatives › Who pays): ElevenLabs first, then OpenAI.
    pub async fn hearing(&self, company: &str) -> Option<(&'static str, String)> {
        for p in HEAR {
            if let Some(k) = self.secret(company, &format!("key:{p}")).await {
                return Some((p, k));
            }
        }
        None
    }

    /// How long the recording is, rounded up a little (the video tools' own reading), so any length is held at its
    /// price; 4 hours when it can't be read yet.
    async fn recording_secs(&self, work: &Path) -> f64 {
        const UNREAD: f64 = 4. * 3600.;
        let source = std::fs::read_dir(work.join("in"))
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("source."))
            .map(|e| e.path());
        let probe = std::fs::read_dir(&self.tools)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("ffprobe"))
            .find(|p| p.is_file());
        let (Some(source), Some(probe)) = (source, probe) else {
            return UNREAD;
        };
        let out = tokio::process::Command::new(probe)
            .args([
                "-v",
                "error",
                "-show_entries",
                "format=duration",
                "-of",
                "csv=p=0",
            ])
            .arg(source)
            .kill_on_drop(true)
            .output();
        tokio::time::timeout(Duration::from_secs(20), out)
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .parse::<f64>()
                    .ok()
            })
            .filter(|s| s.is_finite() && *s > 0.)
            .map_or(UNREAD, |s| s * 1.02 + 5.)
    }

    /// `hear`: this run listens to the recording, so it gets the company's own speech key, if any, in its
    /// environment (only for this run; the recipe sends it to that service and never writes or prints it).
    async fn run_cli(
        &self,
        company: &str,
        id: &str,
        work: &Path,
        mins: u64,
        hear: bool,
    ) -> Result<(), String> {
        let (e, bin) = self.engine().await.ok_or(NEED_AI)?;
        let mut env = vec![];
        let (mut held, mut before) = (None, 0.);
        if hear && let Some((p, k)) = self.hearing(company).await {
            env.push(("HEAR_WITH", p.to_owned()));
            env.push(("HEAR_PASS", k));
            if let Some(at) = &self.hear_at {
                env.push(("HEAR_AT", at.clone()));
            }
            // Paid per minute on their key: held for the recording's length (the recipe refuses a longer one), settled
            // for the minutes sent. A recording already heard isn't sent again.
            if !work.join("transcript.txt").is_file() {
                let secs = self.recording_secs(work).await;
                env.push(("HEAR_MAX", format!("{secs:.0}")));
                before = heard_secs(work);
                held = gtm_providers::spend::hold(gtm_providers::spend::Ask {
                    company: company.to_owned(),
                    what: format!("{p}:speech-to-text"),
                    ceiling_usd: secs / 60. * paid::HEAR_USD_PER_MINUTE,
                    own_key: true,
                    spend_as: Some(("creatives".into(), "creatives.own_key".into())),
                    parent: None,
                    can_shrink: false,
                })
                .await?;
            }
        }
        // The internet is open while tools are to be fetched, and for the speech service.
        let net = !tools_ready(&self.tools) || !env.is_empty();
        let used = cli::run(
            e,
            &bin,
            work,
            &self.tools,
            net,
            &env,
            Duration::from_secs(mins * 60),
        )
        .await;
        if let Some(h) = held {
            let secs = (heard_secs(work) - before).max(0.);
            if secs > 0. {
                h.settle(secs / 60. * paid::HEAR_USD_PER_MINUTE, None).await;
            } else {
                h.release().await;
            }
        }
        let add = used.as_ref().ok().cloned();
        let _ = self
            .change(company, id, |j| {
                j["engine"] = json!(e.id());
                if let Some(u) = add {
                    let mut runs = j["used"].as_array().cloned().unwrap_or_default();
                    runs.push(u.json());
                    j["used"] = json!(runs);
                }
            })
            .await;
        // The recipe's own stop line is the plainest reason.
        if used.is_err()
            && let Ok(t) = tokio::fs::read_to_string(work.join("progress.log")).await
            && let Some(l) = t.lines().rev().find(|l| l.starts_with("x|"))
        {
            return Err(l[2..].to_owned());
        }
        used.map(|_| ())
    }

    /// Plan: the AI listens, looks, and writes `plan.json`; we check it (one chance to fix it).
    async fn phase_plan(&self, company: &str, id: &str, finish: bool) -> Result<(), String> {
        let job = self.read(company, id).await.ok_or("Video not found")?;
        let d = self.dir(company, id).ok_or("Video not found")?;
        let work = d.join("work");
        let kind = job["kind"].as_str().unwrap_or("talk");
        let which = if finish { "finish" } else { kind };
        self.write_recipe(&work, which)
            .map_err(|e| format!("\0recipe: {e}"))?;
        let c = &job["choices"];
        let brief = json!({
            "company": job["brand"]["name"], "video": job["name"], "size": c["shape"],
            "clips_wanted": if kind == "webinar" { c["clips"].clone() } else { json!(1) },
            "clip_seconds": if kind == "webinar" { c["clip_secs"].clone() } else { Value::Null },
            "topic": c["topic"], "customer_note": c["note"],
            "what_they_sell": c["product"], "who_it_is_for": c["audience"], "script": c["script"],
            "asked_to_change": job["said"],
            "last_plan": if job["said"].as_array().is_some_and(|a| !a.is_empty()) { job["plan"].clone() } else { Value::Null },
        });
        let w =
            |n: &str, t: String| std::fs::write(work.join(n), t).map_err(|e| format!("\0{n}: {e}"));
        w(
            "in/brief.json",
            serde_json::to_string_pretty(&brief).unwrap_or_default(),
        )?;
        if kind == "recreate" && !finish {
            w("in/quiet-ok", String::new())?;
        } else {
            let _ = std::fs::remove_file(work.join("in/quiet-ok"));
        }
        let _ = std::fs::remove_file(work.join("in/fix.txt"));
        let _ = std::fs::remove_file(work.join("plan.json"));
        let lim = plan::Limits {
            kind: which.to_owned(),
            clip_secs: (
                c["clip_secs"][0].as_f64().unwrap_or(30.0),
                c["clip_secs"][1].as_f64().unwrap_or(60.0),
            ),
            max_clips: if kind == "webinar" {
                c["clips"].as_u64().unwrap_or(5).max(12) as usize
            } else {
                1
            },
        };
        let mut last = String::new();
        for round in 0..2 {
            self.run_cli(company, id, &work, 40, true).await?;
            // Listening stopped (the speech service refused, say): the recipe's own words, no second try.
            if !work.join("words.tsv").is_file()
                && let Some(l) = std::fs::read_to_string(work.join("progress.log"))
                    .ok()
                    .and_then(|t| t.lines().last().map(str::to_owned))
                    .filter(|l| l.starts_with("x|"))
            {
                return Err(l[2..].to_owned());
            }
            let raw: Option<Value> = std::fs::read_to_string(work.join("plan.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok());
            let words = plan::read_words(
                &std::fs::read_to_string(work.join("words.tsv")).unwrap_or_default(),
            );
            let checked = match &raw {
                None => Err("plan.json is missing or isn't valid JSON".to_owned()),
                Some(r) if kind == "recreate" && !finish => plan::check_board(r),
                Some(r) => plan::check_plan(r, &words, &lim),
            };
            match checked {
                Ok(p) => {
                    let dur = words.last().map_or(0.0, |x| x.e);
                    let auto = finish;
                    self.change(company, id, |j| {
                        j["plan"] = p;
                        j["duration"] = json!(dur.round());
                        j["stage"] = json!(if auto { "making" } else { "plan" });
                        j["clips"] = json!([]);
                    })
                    .await
                    .map_err(|e| e.1)?;
                    return Ok(());
                }
                Err(e) => {
                    last = e;
                    if round == 0 {
                        w("in/fix.txt", format!("{last}\n"))?;
                    }
                }
            }
        }
        eprintln!("video {id}: plan refused twice: {last}");
        Err("The plan didn't come out right · Try again".into())
    }

    /// Make: the approved plan as fixed cuts and captions; the AI runs them and checks each picture.
    async fn phase_make(&self, company: &str, id: &str) -> Result<(), String> {
        let job = self.read(company, id).await.ok_or("Video not found")?;
        let work = self.dir(company, id).ok_or("Video not found")?.join("work");
        self.write_recipe(&work, "make")
            .map_err(|e| format!("\0recipe: {e}"))?;
        let words =
            plan::read_words(&std::fs::read_to_string(work.join("words.tsv")).unwrap_or_default());
        let c = &job["choices"];
        let shape = c["shape"].as_str().unwrap_or("9:16");
        let (w, h) = plan::size_px(shape);
        let pace = c["pace"].as_str().unwrap_or("tight");
        let _ = std::fs::remove_dir_all(work.join("make"));
        let _ = std::fs::remove_dir_all(work.join("out"));
        std::fs::create_dir_all(work.join("make")).map_err(|e| format!("\0make: {e}"))?;
        std::fs::create_dir_all(work.join("out")).map_err(|e| format!("\0out: {e}"))?;
        let mut list = String::new();
        let mut made: Vec<Value> = vec![];
        for clip in job["plan"]["clips"].as_array().into_iter().flatten() {
            if clip["keep"] == false {
                continue;
            }
            let n = clip["n"].as_u64().unwrap_or(0);
            let segs = plan::segments(clip, &words, pace);
            if segs.is_empty() {
                continue;
            }
            let total: f64 = segs.iter().map(|s| s.e - s.s).sum();
            let timed = plan::timed_words(clip, &words, &segs, &job["plan"]["fixes"]);
            let ass = plan::captions_ass(
                &timed,
                clip["hook"].as_str().unwrap_or(""),
                job["brand"]["color"].as_str().unwrap_or(""),
                shape,
                c["captions"] != false,
                total,
            );
            let tsv: String = segs
                .iter()
                .map(|s| format!("{:.2}\t{:.2}\t{}\n", s.s, s.e, s.zoom))
                .collect();
            let put = |name: String, t: String| {
                std::fs::write(work.join("make").join(&name), t)
                    .map_err(|e| format!("\0{name}: {e}"))
            };
            put(format!("clip-{n}.tsv"), tsv)?;
            put(format!("clip-{n}.ass"), ass)?;
            put(
                format!("clip-{n}.env"),
                format!(
                    "W={w}\nH={h}\nCX={}\n",
                    clip["speaker_x"].as_f64().unwrap_or(0.5)
                ),
            )?;
            list.push_str(&format!("{n}\n"));
            made.push(json!({ "n": n, "title": clip["title"], "hook": clip["hook"], "seconds": total.round() }));
        }
        if made.is_empty() {
            return Err("Nothing was kept in the plan".into());
        }
        std::fs::write(work.join("make/list.txt"), list).map_err(|e| format!("\0list: {e}"))?;
        self.run_cli(company, id, &work, 90, false).await?;
        let mut clips = vec![];
        for mut c in made {
            let n = c["n"].as_u64().unwrap_or(0);
            if !work.join(format!("out/clip-{n}.mp4")).is_file() {
                continue;
            }
            let note =
                std::fs::read_to_string(work.join(format!("out/clip-{n}.ok"))).unwrap_or_default();
            let note = note.trim();
            c["state"] = json!("ready");
            c["note"] = json!(if note.eq_ignore_ascii_case("ok") {
                String::new()
            } else {
                cap(&note
                    .chars()
                    .filter(|x| !x.is_control())
                    .take(160)
                    .collect::<String>())
            });
            clips.push(c);
        }
        if clips.is_empty() {
            return Err("No clip could be made · Try again".into());
        }
        self.change(company, id, |j| {
            j["clips"] = json!(clips);
            j["stage"] = json!("review");
            j["made_n"] = json!(j["made_n"].as_u64().unwrap_or(0) + 1);
        })
        .await
        .map_err(|e| e.1)?;
        Ok(())
    }

    /// Shoot: each shot (or each piece of a presenter's script) made on the customer's own key, saved as pieces.
    async fn phase_shoot(&self, company: &str, id: &str) -> Result<(), String> {
        let job = self.read(company, id).await.ok_or("Video not found")?;
        let work = self.dir(company, id).ok_or("Video not found")?.join("work");
        std::fs::create_dir_all(work.join("in")).map_err(|e| format!("\0in: {e}"))?;
        let (pay, key) = self.pay(company).await.ok_or(NEED_KEY)?;
        let c = &job["choices"];
        let shape = c["shape"].as_str().unwrap_or("9:16").to_owned();
        let mut shots: Vec<paid::Shot> = vec![];
        if job["kind"] == "presenter" {
            let still = self
                .presenter_still(company, c["presenter"].as_str().unwrap_or(""))
                .await
                .ok_or("Pick who presents")?;
            let eleven = self.secret(company, "key:elevenlabs").await;
            for (n, text) in plan::pieces_of(c["script"].as_str().unwrap_or(""), 28)
                .into_iter()
                .enumerate()
            {
                // A piece already made is never voiced again: the loop below
                // skips it, so its voice isn't bought either.
                if work.join(format!("in/piece-{:02}.mp4", n + 1)).is_file() {
                    shots.push(paid::Shot::default());
                    continue;
                }
                let secs = ((text.split_whitespace().count() as f64 / 2.6).ceil() as u32 + 1)
                    .clamp(plan::SHOT_SECS.0, plan::SHOT_SECS.1);
                let mut s = paid::Shot {
                    seconds: secs,
                    images: vec![paid::data_url("image/jpeg", &still)],
                    audio: true,
                    size: shape.clone(),
                    ..Default::default()
                };
                s.prompt = match &eleven {
                    Some(k) => {
                        // Each piece's speech is kept once paid for, named by its words: a restart or "try again" uses
                        // it again, and a changed script never does.
                        let (sound, ext, mime) = if pay == "fal" {
                            (paid::Sound::Mp3, "mp3", "audio/mpeg")
                        } else {
                            (paid::Sound::Wav, "wav", "audio/wav")
                        };
                        let saved = work.join(format!("in/voice-{}.{ext}", voice_hash(&text)));
                        let mp3 = match std::fs::read(&saved).ok().filter(|b| !b.is_empty()) {
                            Some(b) => b,
                            None => {
                                let mp3 =
                                    paid::voice(&self.paid, company, k, &text, None, sound).await?;
                                let tmp = saved.with_extension("part");
                                std::fs::write(&tmp, &mp3)
                                    .and_then(|()| std::fs::rename(&tmp, &saved))
                                    .map_err(|e| format!("\0speech: {e}"))?;
                                mp3
                            }
                        };
                        s.audios = vec![paid::data_url(mime, &mp3)];
                        format!(
                            "The person in @image1 talks straight to the phone camera, selfie style, natural light, small head movements, lips matching @audio1 exactly. They say: \"{text}\""
                        )
                    }
                    None => format!(
                        "The person in @image1 talks straight to the phone camera, selfie style, natural light, small head movements. They say, clearly and exactly: \"{text}\""
                    ),
                };
                shots.push(s);
            }
        } else {
            let board = if job["board"].is_object() {
                &job["board"]
            } else {
                &job["plan"]
            };
            for s in board["shots"].as_array().into_iter().flatten() {
                let says = s["says"].as_str().unwrap_or("");
                shots.push(paid::Shot {
                    prompt: format!(
                        "{}{}",
                        s["shows"].as_str().unwrap_or(""),
                        if says.is_empty() {
                            String::new()
                        } else {
                            format!(" A voice says, clearly and exactly: \"{says}\"")
                        }
                    ),
                    seconds: s["seconds"].as_u64().unwrap_or(5) as u32,
                    audio: true,
                    size: shape.clone(),
                    ..Default::default()
                });
            }
            // The reference is never kept: only what was read from it.
            for f in ["words.tsv", "transcript.txt", "plan.json", "shots.tsv"] {
                let _ = std::fs::remove_file(work.join(f));
            }
            if let Ok(rd) = std::fs::read_dir(work.join("in")) {
                for e in rd.flatten() {
                    if e.file_name().to_string_lossy().starts_with("source.") {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
        if shots.is_empty() {
            return Err("There is nothing to make".into());
        }
        let total = shots.len();
        for (i, s) in shots.iter().enumerate() {
            let out = work.join(format!("in/piece-{:02}.mp4", i + 1));
            // A restart carries on from the pieces already paid for.
            if out.is_file() {
                continue;
            }
            let _ = std::fs::write(
                work.join("progress.log"),
                format!(
                    "{}|Filming shot {} of {total} on your {} account\n",
                    5 + 70 * i / total,
                    i + 1,
                    paid::who(&pay)
                ),
            );
            // Named by what it asks for, so a restart and "try again" both wait for (or take) the shot already paid for
            //; only one that failed at the provider is asked for anew.
            let what = format!("{pay}|{}|{}|{}", s.prompt, s.seconds, s.audios.len());
            let keep = paid::Keep {
                db: &self.db,
                company,
                request_key: format!("video:{id}:{}:{}", i + 1, voice_hash(&what)),
            };
            let bytes = paid::shot(&self.paid, keep, &pay, &key, s).await?;
            let tmp = out.with_extension("part");
            std::fs::write(&tmp, bytes)
                .and_then(|()| std::fs::rename(&tmp, &out))
                .map_err(|e| format!("\0piece: {e}"))?;
        }
        Ok(())
    }

    async fn presenter_still(&self, company: &str, presenter: &str) -> Option<Vec<u8>> {
        let key: String = sqlx::query_scalar(
            "select still_key from presenters where id::text = $1 and company_id::text = $2",
        )
        .bind(presenter)
        .bind(company)
        .fetch_optional(&self.db)
        .await
        .ok()??;
        self.files.read(&key).await
    }
    /// A made-up presenter (the app's `makePresenter`): a real-looking phone photo of a person who doesn't exist, from
    /// a short persona, made on the company's own fal or Higgsfield key, kept as `ads/<company>/presenters/<id>.jpg`
    /// and added to `presenters` (source 'made'). `who` is the person who asked (an email, or the agent's name).
    /// Answers the new presenter: { id, name, persona, still_key, source }.
    pub async fn make_presenter(
        &self,
        company: &str,
        who: &str,
        persona: &str,
        setting: &str,
        name: &str,
    ) -> Result<Value, Fail> {
        let clip = |t: &str, n: usize| -> String {
            t.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(n)
                .collect()
        };
        let persona = clip(persona, 200);
        if persona.chars().count() < 8 {
            return say(
                400,
                "Describe the presenter, e.g. 'a finance manager in her 40s'",
            );
        }
        let setting = Some(clip(setting, 160))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "a bright modern office".into());
        let (pay, key) = self.pay(company).await.ok_or((409, NEED_KEY.to_owned()))?;
        let prompt = format!(
            "A real, candid phone photo of {persona}, in {setting}. They hold the phone at arm's length and look straight into the camera, relaxed, about to speak. Head and shoulders, centred, natural window light, real skin texture, slight phone-camera grain, nothing posed or glossy. This person must not resemble any real or famous person. No text, no logos."
        );
        let keep = paid::Keep {
            db: &self.db,
            company,
            request_key: format!("presenter:{company}:{}", uuid::Uuid::new_v4().simple()),
        };
        let bytes = paid::picture(&self.paid, keep, &pay, &key, &prompt)
            .await
            .map_err(|e| {
                (
                    if e.contains("out of credit") {
                        402
                    } else {
                        502
                    },
                    e,
                )
            })?;
        let jpg = presenter_jpeg(&bytes)
            .ok_or_else(|| (502, format!("{} returned no picture", paid::who(&pay))))?;
        let id = uuid::Uuid::new_v4().to_string();
        let still_key = format!(
            "{}presenters/{id}.jpg",
            crate::ads::make::ad_prefix(company)
        );
        self.files
            .put(&still_key, &jpg, "image/jpeg")
            .await
            .map_err(|_| (500, "The photo couldn't be saved".to_owned()))?;
        let name = Some(clip(name, 60))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| persona.split(' ').take(4).collect::<Vec<_>>().join(" "));
        sqlx::query("insert into presenters (id, company_id, name, persona, still_key, source, created_by) values ($1::uuid, $2::uuid, $3, $4, $5, 'made', $6)")
            .bind(&id)
            .bind(company)
            .bind(&name)
            .bind(&persona)
            .bind(&still_key)
            .bind(who)
            .execute(&self.db)
            .await
            .map_err(|_| (500, "The presenter couldn't be saved".to_owned()))?;
        Ok(
            json!({ "id": id, "name": name, "persona": persona, "still_key": still_key, "source": "made" }),
        )
    }

    /// A key the customer saved in Settings › Keys.
    async fn secret(&self, company: &str, name: &str) -> Option<String> {
        gtm_connections::keys::secrets::get(&self.db, company, name)
            .await
            .ok()
            .flatten()
    }
}

/// The speech services a company can bring its own key for, in the order they're used.
pub const HEAR: [&str; 2] = ["elevenlabs", "openai"];
pub fn hear_name(p: &str) -> &'static str {
    if p == "openai" {
        "OpenAI"
    } else {
        "ElevenLabs"
    }
}

/// The company's speech keys as the screen sees them: last four characters only.
pub async fn hear_keys(db: &PgPool, company: &str) -> Value {
    let mut out = serde_json::Map::new();
    for p in HEAR {
        let k = gtm_connections::keys::secrets::get(db, company, &format!("key:{p}"))
            .await
            .ok()
            .flatten();
        out.insert(
            p.into(),
            k.map_or(Value::Null, |k| {
                let c: Vec<char> = k.chars().collect();
                json!({ "last4": c[c.len().saturating_sub(4)..].iter().collect::<String>() })
            }),
        );
    }
    Value::Object(out)
}

/// Checks a speech key without spending: OpenAI lists its models; ElevenLabs gets a request with no sound in it (a
/// good key is told what's missing, which nobody pays for). `base`: a stand-in address (tests). Err: the words to show.
pub async fn check_hear_key(p: &str, key: &str, base: Option<&str>) -> Result<(), String> {
    let name = hear_name(p);
    let http = gtm_providers::http_builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "Couldn't check the key. Try again.".to_owned())?;
    let r = if p == "openai" {
        http.get(format!(
            "{}/v1/models",
            base.unwrap_or("https://api.openai.com")
        ))
        .bearer_auth(key)
        .send()
        .await
    } else {
        http.post(format!(
            "{}/v1/speech-to-text",
            base.unwrap_or("https://api.elevenlabs.io")
        ))
        .header("xi-api-key", key)
        .header("content-type", "application/x-www-form-urlencoded")
        .body("model_id=scribe_v2")
        .send()
        .await
    };
    let Ok(r) = r else {
        return Err(format!("{name} couldn't be reached. Try again."));
    };
    let st = r.status().as_u16();
    let said = r.text().await.unwrap_or_default().to_lowercase();
    let credit = ["quota", "credit", "balance", "billing", "payment"]
        .iter()
        .any(|w| said.contains(w));
    match st {
        402 => Err(format!(
            "Your {name} account is out of credit · add credit there, then try again"
        )),
        401 | 403 if credit => Err(format!(
            "Your {name} account is out of credit · add credit there, then try again"
        )),
        401 | 403 => Err(format!("{name} didn't accept that key")),
        200..=299 | 400 | 405 | 415 | 422 | 429 => Ok(()),
        s => Err(format!("Couldn't check the key ({s}). Try again.")),
    }
}

pub const NEED_KEY: &str = "Add your fal or Higgsfield key to make this · Settings › Pictures";

fn cap(e: &str) -> String {
    let mut c = e.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// This computer's folder name in the pinned list, and the programs' ending.
fn plat() -> (&'static str, &'static str) {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => ("darwin-arm64", ""),
        ("macos", _) => ("darwin-x64", ""),
        ("windows", _) => ("win-x64", ".exe"),
        _ => ("other", ""),
    }
}

impl Video {
    /// ffmpeg for joining video scenes (the 15-second video ad): the pinned one in the shared tools
    /// folder, else one already on this computer, else the pinned one fetched now (checked by fingerprint, by the same
    /// fixed step as every video job, without the speech tool).
    pub async fn ffmpeg(&self) -> Result<PathBuf, String> {
        let (p, exe) = plat();
        let pinned = self.tools.join(p).join(format!("ffmpeg{exe}"));
        if pinned.is_file() {
            return Ok(pinned);
        }
        if let Some(found) = std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|d| d.join(format!("ffmpeg{exe}")))
                .find(|f| f.is_file())
        }) {
            return Ok(found);
        }
        let _one = LOCK.lock().await;
        if pinned.is_file() {
            return Ok(pinned);
        }
        let work = self.root.join(format!(".tools-{}", std::process::id()));
        let r = work.join("recipe");
        std::fs::create_dir_all(&r).map_err(|e| e.to_string())?;
        std::fs::write(r.join("step.sh"), STEP_SH).map_err(|e| e.to_string())?;
        std::fs::write(r.join("tools.lock"), TOOLS_LOCK).map_err(|e| e.to_string())?;
        std::fs::write(
            r.join("env"),
            format!(
                "TOOLS='{}'\n",
                self.tools.display().to_string().replace('\'', "'\\''")
            ),
        )
        .map_err(|e| e.to_string())?;
        let out = tokio::process::Command::new("sh")
            .arg("recipe/step.sh")
            .arg("tools")
            .current_dir(&work)
            // Only ffmpeg and ffprobe: the speech tool isn't needed to join.
            .env("HEAR_WITH", "none")
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&work);
        if pinned.is_file() {
            Ok(pinned)
        } else {
            let why = String::from_utf8_lossy(&out.stderr);
            Err(why
                .lines()
                .find_map(|l| l.strip_prefix("STOP: "))
                .unwrap_or("The video tools couldn't be fetched")
                .to_owned())
        }
    }
}

/// Scenes joined into one video at one size: each cut to `secs` seconds (None: whole), fitted to w×h, no sound.
pub async fn join_scenes(
    ffmpeg: &Path,
    scenes: &[Vec<u8>],
    (w, h): (u32, u32),
    secs: Option<f64>,
) -> Result<Vec<u8>, String> {
    if scenes.len() < 2 {
        return Err("Two scenes or more are needed to join".into());
    }
    let dir = std::env::temp_dir().join(format!(
        "gtm-join-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let done = async {
        let mut cmd = tokio::process::Command::new(ffmpeg);
        cmd.arg("-v").arg("error").arg("-y");
        let mut chain = String::new();
        for (i, b) in scenes.iter().enumerate() {
            let f = dir.join(format!("scene-{i}.mp4"));
            std::fs::write(&f, b).map_err(|e| e.to_string())?;
            cmd.arg("-i").arg(&f);
            let cut = secs.map_or_else(String::new, |s| format!("trim=0:{s},"));
            chain.push_str(&format!(
                "[{i}:v]{cut}setpts=PTS-STARTPTS,scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},fps=30,setsar=1[v{i}];"
            ));
        }
        for i in 0..scenes.len() {
            chain.push_str(&format!("[v{i}]"));
        }
        chain.push_str(&format!("concat=n={}:v=1:a=0[v]", scenes.len()));
        let out = dir.join("joined.mp4");
        let r = cmd
            .arg("-filter_complex")
            .arg(&chain)
            .arg("-map")
            .arg("[v]")
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
            .arg(&out)
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status.success() {
            eprintln!("join scenes: {}", String::from_utf8_lossy(&r.stderr));
            return Err("The scenes couldn't be joined".to_owned());
        }
        std::fs::read(&out).map_err(|e| e.to_string())
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    done
}

/// Every pinned tool for this computer is in the tools folder with its fingerprint mark.
pub fn tools_ready(tools: &Path) -> bool {
    let plat = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "darwin-arm64",
        ("macos", _) => "darwin-x64",
        ("windows", _) => "win-x64",
        _ => "other",
    };
    let mut any = false;
    for l in TOOLS_LOCK.lines().filter(|l| !l.starts_with('#')) {
        let p: Vec<&str> = l.split('|').collect();
        if p.len() < 6 || (p[0] != plat && p[0] != "any") {
            continue;
        }
        any = true;
        if !tools
            .join(p[0])
            .join(format!(".ok-{}-{}", p[1], p[4]))
            .is_file()
        {
            return false;
        }
    }
    // A computer with no pinned tools (Linux): ready when someone put ffmpeg there.
    any || tools.join(plat).join("ffmpeg").is_file()
}

/// The pinned list as (platform, name, address, sha256), for the checks.
pub fn pinned() -> Vec<(String, String, String, String)> {
    TOOLS_LOCK
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').collect();
            (p.len() == 6).then(|| {
                (
                    p[0].to_owned(),
                    p[1].to_owned(),
                    p[3].to_owned(),
                    p[4].to_owned(),
                )
            })
        })
        .collect()
}

/// Seconds of the recording the company's speech service has written down (the recipe keeps each piece it paid for).
fn heard_secs(work: &Path) -> f64 {
    let list = std::fs::read_to_string(work.join("tmp/hear.csv")).unwrap_or_default();
    list.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(',').collect();
            let [name, from, to] = p[..] else { return None };
            if !work.join(format!("tmp/{name}.json")).is_file() {
                return None;
            }
            Some((to.trim().parse::<f64>().ok()? - from.trim().parse::<f64>().ok()?).max(0.))
        })
        .sum()
}

/// A script piece's voice file name: the same words, the same file.
fn voice_hash(text: &str) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(text.as_bytes()))[..16].to_owned()
}

/// The durable runner for kind `video`: one phase of one job; phases that need no human between them follow on.
pub fn runner(v: Video) -> crate::durable::Runner {
    Arc::new(move |c: crate::durable::Ctx| {
        let v = v.clone();
        Box::pin(async move {
            let (company, id) = (
                c.owner.clone(),
                c.input["job"].as_str().unwrap_or("").to_owned(),
            );
            let mut phase = c.input["phase"].as_str().unwrap_or("plan").to_owned();
            loop {
                let _ = v
                    .change(&company, &id, |j| {
                        j["phase"] = json!(phase);
                    })
                    .await;
                let r = match phase.as_str() {
                    "plan" => v.phase_plan(&company, &id, false).await,
                    "finish" => v.phase_plan(&company, &id, true).await,
                    "shoot" => v.phase_shoot(&company, &id).await,
                    _ => v.phase_make(&company, &id).await,
                };
                if let Err(e) = r {
                    let plain = !e.is_empty() && !e.starts_with('\0');
                    let ph = phase.clone();
                    let shown = if plain {
                        e.clone()
                    } else {
                        "Something went wrong · Try again".to_owned()
                    };
                    let _ = v
                        .change(&company, &id, |j| {
                            j["stage"] = json!("failed");
                            j["failed_stage"] = json!(ph);
                            j["error"] = json!(shown);
                        })
                        .await;
                    return Err(e);
                }
                phase = match phase.as_str() {
                    "shoot" => "finish".into(),
                    "finish" => "make".into(),
                    _ => return Ok(None),
                };
            }
        })
    })
}

/// A presenter's photo as we keep it: a JPEG at most 1080 wide (what the picture model wants; the photo's hidden
/// details, like where it was taken, are dropped).
pub fn presenter_jpeg(photo: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(photo)
        .ok()?
        .resize(1080, 1920, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut jpg = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88)
        .encode_image(&img)
        .ok()?;
    Some(jpg.into_inner())
}
