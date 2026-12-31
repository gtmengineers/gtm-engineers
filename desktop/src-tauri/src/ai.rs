//! The person's own AI on this computer (stage 7.3f; Electron's desktop/engines.js). The server writes through one
//! OpenAI-style API (AI_BASE_URL, AI_API_KEY, AI_MODEL); on the desktop that API is this bridge on 127.0.0.1, which
//! answers each request with the person's own AI: Claude Code, Codex, Antigravity CLI (or the older Gemini CLI),
//! OpenCode, or an OpenRouter key they pasted in the app. We never read, store or send a CLI's sign-in: each CLI uses
//! the sign-in made with its maker's own flow. A pasted key stays on this computer (keys.rs: the keychain, or a private
//! file with GTM_KEYCHAIN=off); it goes only to its own maker, never to our server, and is never printed.
//!
//! - The model menu's pick ("auto" or "<engine>:<model>") is kept on this computer (ai-choice.json in the data folder)
//!   and read on every request. Jobs come in three kinds: deep, everyday, quick (AI_MODEL_FAST=auto-fast is quick; the
//!   rest go by the ask's words, as engines.js jobKind). Auto takes the best model the person has for the kind; a pick
//!   goes first. If one can't answer (signed out, its limit), the next one does (at most 3) and the answer names who
//!   answered ("Codex · GPT-6.2-Sol"). A chat on Auto is never sorted into a kind: it runs on the model the person's own
//!   Claude Code uses (`chat_plan`).
//! - The CLIs run with their own tools off, in a private folder, with only the person's basic environment (none of the
//!   app's secrets). Pictures go to Claude Code inline, to Codex as files.
//! - Tool calls (the build agent): the tools are described in the prompt and the answer comes back in a fixed JSON
//!   shape (Claude's --json-schema, Codex's --output-schema, Antigravity's --json-schema; asked for in words from the
//!   Gemini CLI and OpenCode), turned into OpenAI tool_calls. An OpenRouter key gets the request as it is (it speaks the
//!   same API, tools included).

use axum::{
    Json, Router, extract::State, http::HeaderMap, http::StatusCode, response::IntoResponse,
    routing::get, routing::post,
};
use base64::Engine as _;
use regex::Regex;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SHAPE: &str = r#"{"type":"object","properties":{"text":{"type":"string"},"tool_calls":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"arguments_json":{"type":"string"}},"required":["name","arguments_json"],"additionalProperties":false}}},"required":["text","tool_calls"],"additionalProperties":false}"#;

/// For the CLIs that can't be held to a schema: the same shape, asked for in words.
const SHAPE_IN_WORDS: &str = "Answer with one JSON object only (no other words, no code fences), in this shape: \
{\"text\": \"…\", \"tool_calls\": [{\"name\": \"…\", \"arguments_json\": \"…\"}]}.";

const OPENROUTER: &str = "https://openrouter.ai/api/v1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Claude,
    Codex,
    /// Google's CLI: Antigravity CLI (`agy`), else the older Gemini CLI (`gemini`). One row; it says which it found.
    Gemini,
    OpenCode,
    /// A key the person pastes in the app.
    OpenRouter,
}

impl Engine {
    /// Auto's order: the person's own plans first, then their OpenRouter key (paid per use).
    pub const ALL: [Engine; 5] = [
        Engine::Claude,
        Engine::Codex,
        Engine::Gemini,
        Engine::OpenCode,
        Engine::OpenRouter,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Engine::Claude => "claude",
            Engine::Codex => "codex",
            Engine::Gemini => "gemini",
            Engine::OpenCode => "opencode",
            Engine::OpenRouter => "openrouter",
        }
    }

    pub fn of(id: &str) -> Option<Engine> {
        Engine::ALL.into_iter().find(|e| e.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Engine::Claude => "Claude Code",
            Engine::Codex => "Codex",
            Engine::Gemini => "Antigravity CLI",
            Engine::OpenCode => "OpenCode",
            Engine::OpenRouter => "OpenRouter",
        }
    }

    pub fn is_key(self) -> bool {
        self == Engine::OpenRouter
    }

    pub fn install(self) -> &'static str {
        match self {
            // The desktop apps: each brings its own signed-in copy of the CLI, found below.
            Engine::Claude => "https://claude.ai/download",
            Engine::Codex => "https://chatgpt.com/download",
            Engine::Gemini => "https://antigravity.google/download",
            Engine::OpenCode => "https://opencode.ai/docs/",
            Engine::OpenRouter => "https://openrouter.ai/settings/keys",
        }
    }
}

/// Where a CLI usually lives, after PATH (an app opened from the Dock doesn't get the shell's PATH).
fn candidates(name: &str) -> Vec<PathBuf> {
    let home = PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .unwrap_or_default(),
    );
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for d in [
        ".local/bin",
        ".claude/local",
        ".npm-global/bin",
        ".bun/bin",
        ".opencode/bin",
        ".volta/bin",
    ] {
        dirs.push(home.join(d));
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(a).join("npm"));
        }
    } else {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        if let Ok(rd) = std::fs::read_dir(home.join(".nvm/versions/node")) {
            dirs.extend(rd.flatten().map(|e| e.path().join("bin")));
        }
    }
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_owned()]
    };
    let mut out: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .collect();
    // The ChatGPT desktop app's own copy of Codex, signed in with the same ChatGPT account.
    if name == "codex" && cfg!(target_os = "macos") {
        for root in [PathBuf::from("/Applications"), home.join("Applications")] {
            out.push(root.join("ChatGPT.app/Contents/Resources/codex-cli/bin/codex"));
        }
    }
    // The Claude desktop app's own copy of Claude Code (newest first), signed in with the same Claude account.
    if name == "claude" && cfg!(target_os = "macos") {
        let root = home.join("Library/Application Support/Claude/claude-code");
        let mut vers: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(&root)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let v = e.file_name().to_string_lossy().into_owned();
                        let n: Vec<u64> = v
                            .split(['.', '-'])
                            .take(3)
                            .map_while(|x| x.parse().ok())
                            .collect();
                        (n.len() == 3)
                            .then(|| (n, e.path().join("claude.app/Contents/MacOS/claude")))
                    })
                    .collect()
            })
            .unwrap_or_default();
        vers.sort_by(|a, b| b.0.cmp(&a.0));
        out.extend(vers.into_iter().map(|v| v.1));
    }
    out
}

fn find_bin(name: &str) -> Option<PathBuf> {
    candidates(name).into_iter().find(|p| p.is_file())
}

/// Where the engine's CLI is (Google's: Antigravity CLI first, else the older Gemini CLI). None for a key.
pub fn find(e: Engine) -> Option<PathBuf> {
    match e {
        Engine::Claude => find_bin("claude"),
        Engine::Codex => find_bin("codex"),
        Engine::Gemini => find_bin("agy").or_else(|| find_bin("gemini")),
        Engine::OpenCode => find_bin("opencode"),
        Engine::OpenRouter => None,
    }
}

/// Antigravity CLI or the older Gemini CLI, from the binary's name.
fn is_agy(bin: &Path) -> bool {
    bin.file_stem().is_some_and(|s| s == "agy")
}

/// The person's own folders. macOS asks "GTM Engineers would like to access files in your Documents folder" when
/// anything we start looks in one, once per folder, and no job here needs them (a file they add to a chat is copied to
/// the app's own folder first).
#[cfg(target_os = "macos")]
const PERSONAL: [&str; 8] = [
    "Documents",
    "Desktop",
    "Downloads",
    "Music",
    "Pictures",
    "Movies",
    "Library/Mobile Documents",
    "Library/CloudStorage",
];

/// The CLI, kept out of [`PERSONAL`] by macOS's own sandbox: a look there is refused at once, with no question on
/// screen. Not when the CLI or its settings live in one of them (it couldn't start or find its sign-in).
#[cfg(target_os = "macos")]
fn away_from_personal_folders(bin: &Path) -> tokio::process::Command {
    match std::env::var_os("HOME").and_then(|h| std::fs::canonicalize(h).ok()) {
        Some(home) => away_from_folders_in(&home, bin),
        None => tokio::process::Command::new(bin),
    }
}

#[cfg(target_os = "macos")]
fn away_from_folders_in(home: &Path, bin: &Path) -> tokio::process::Command {
    let plain = || tokio::process::Command::new(bin);
    let inside = |p: &Path| PERSONAL.iter().any(|d| p.starts_with(home.join(d)));
    // Where a link points, without looking there (looking would ask).
    let lives = |p: PathBuf| match std::fs::read_link(&p) {
        Ok(to) => p.parent().unwrap_or(home).join(to),
        Err(_) => p,
    };
    let settings = [".claude", ".claude.json", ".codex", ".gemini", ".config"];
    let named = ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "XDG_CONFIG_HOME"];
    if inside(&lives(bin.to_owned()))
        || settings.iter().any(|s| inside(&lives(home.join(s))))
        || named
            .iter()
            .filter_map(std::env::var_os)
            .any(|d| inside(Path::new(&d)))
    {
        return plain();
    }
    let folders: String = PERSONAL
        .iter()
        .map(|d| format!("(subpath (string-append (param \"HOME\") \"/{d}\"))"))
        .collect();
    let mut set = std::ffi::OsString::from("HOME=");
    set.push(home);
    let rule = format!("(version 1)(allow default)(deny file-read* file-write* {folders})");
    let kept_out = |bin: &Path| {
        let mut c = tokio::process::Command::new(SANDBOX);
        c.arg("-D").arg(&set).arg("-p").arg(&rule).arg(bin);
        c
    };
    // Tried once with a program that does nothing: on a Mac where this doesn't work, the CLI starts without it.
    static WORKS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *WORKS.get_or_init(|| starts(kept_out(Path::new("/usr/bin/true")))) {
        kept_out(bin)
    } else {
        plain()
    }
}
#[cfg(target_os = "macos")]
const SANDBOX: &str = "/usr/bin/sandbox-exec";
#[cfg(target_os = "macos")]
fn starts(c: tokio::process::Command) -> bool {
    let ok = c.into_std().output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!(
            "gtm desktop: folders can't be closed to AI tools on this Mac; they start without that"
        );
    }
    ok
}
#[cfg(not(target_os = "macos"))]
fn away_from_personal_folders(bin: &Path) -> tokio::process::Command {
    tokio::process::Command::new(bin)
}

/// The person's basics only: the app's settings and secrets never reach the CLI.
fn command(bin: &Path, cwd: &Path) -> tokio::process::Command {
    let mut c = away_from_personal_folders(bin);
    c.env_clear().current_dir(cwd).kill_on_drop(true);
    let keep: &[&str] = if cfg!(windows) {
        &[
            "USERPROFILE",
            "HOMEDRIVE",
            "HOMEPATH",
            "APPDATA",
            "LOCALAPPDATA",
            "SystemRoot",
            "SystemDrive",
            "windir",
            "ComSpec",
            "PATHEXT",
            "TEMP",
            "TMP",
            "ProgramFiles",
            "ProgramData",
            "USERNAME",
            "PATH",
            "LANG",
        ]
    } else {
        &[
            "HOME", "USER", "LOGNAME", "SHELL", "LANG", "LC_ALL", "TMPDIR", "PATH", "TERM",
        ]
    };
    for k in keep {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    gtm_areas::video::cli::own_project(cwd);
    // The person's proxy, certificates, Bedrock / Vertex and the CLIs' own settings: without
    // them a CLI behind a company proxy or on Bedrock can't answer. Only these names; never the app's own (GTM_*,
    // DATABASE_URL, AI_API_KEY …).
    for (k, v) in std::env::vars_os() {
        if let Some(name) = k.to_str()
            && passed_through(name)
        {
            c.env(&k, v);
        }
    }
    if !cfg!(windows) {
        // Claude Code finds its sign-in (in the keychain) by the user name; an app started without USER gets it here.
        if std::env::var_os("USER").is_none()
            && let Some(u) = user_name()
        {
            c.env("USER", u).env("LOGNAME", u);
        }
        let p = std::env::var("PATH").unwrap_or_default();
        c.env(
            "PATH",
            format!("{p}:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin").trim_start_matches(':'),
        );
    }
    c
}

/// Environment names a CLI gets from the person's environment besides the basics.
fn passed_through(name: &str) -> bool {
    const EXACT: &[&str] = &[
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "NO_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "no_proxy",
        "all_proxy",
        "NODE_EXTRA_CA_CERTS",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "REQUESTS_CA_BUNDLE",
        "CLAUDE_CONFIG_DIR",
        "XDG_CONFIG_HOME",
    ];
    const PREFIX: &[&str] = &[
        "CLAUDE_CODE_",
        "ANTHROPIC_",
        "AWS_",
        "OPENAI_",
        "CODEX_",
        "CLOUD_ML_",
        "VERTEX_",
    ];
    EXACT.contains(&name) || PREFIX.iter().any(|p| name.starts_with(p))
}

fn user_name() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let o = std::process::Command::new("/usr/bin/id")
            .arg("-un")
            .output()
            .ok()?;
        let n = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        (o.status.success() && !n.is_empty()).then_some(n)
    })
    .as_deref()
}

pub(crate) async fn quick(bin: &Path, args: &[&str]) -> (bool, String) {
    let (ok, out, err) = quick_out(bin, args, 15).await;
    (ok, format!("{out}{err}"))
}

/// A small command (version, sign-in status, model list): (ok, stdout, stderr), stopped after `secs`.
async fn quick_out(bin: &Path, args: &[&str], secs: u64) -> (bool, String, String) {
    let tmp = std::env::temp_dir();
    let out = tokio::time::timeout(
        Duration::from_secs(secs),
        command(bin, &tmp)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output(),
    )
    .await;
    match out {
        Ok(Ok(o)) => (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        _ => (false, String::new(), String::new()),
    }
}

// ---- job kinds and tiers (engines.js) ----

pub const KINDS: [&str; 3] = ["deep", "everyday", "quick"];

fn re(p: &str) -> Regex {
    Regex::new(p).expect("a fixed pattern")
}

/// What kind of job an ask is, from its words: deep (plans, playbooks, writing, research), quick (short lookups), else
/// everyday (engines.js jobKind; the web's ai-models.ts has the same rule).
pub fn job_kind(text: &str) -> &'static str {
    static DEEP: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(write|draft|rewrite|plan|playbook|strategy|research|analy[sz]e|compare|campaign|outline|brief|report|sequence|landing page|blog|post|proposal|audit)\b",
        )
    });
    static EXPLAIN: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)^(explain|define|what (is|are|does)|what's|in (one|two|a few) (sentences?|words))\b",
        )
    });
    static OURS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(my|our|we|us)\b"));
    static LOOKUP: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)^(how many|what('s| is) (the )?(status|count|total)|status|list|show( me)?|is |are |did |when |who |which )",
        )
    });
    let t = text.trim();
    let n = t.chars().count();
    if n > 500 || DEEP.is_match(t) {
        return "deep";
    }
    if n < 160 && EXPLAIN.is_match(t) && !OURS.is_match(t) {
        return "quick";
    }
    if n < 90 && LOOKUP.is_match(t) {
        return "quick";
    }
    "everyday"
}

/// A model's tier from its own description or name (Codex, OpenRouter, OpenCode lists): engines.js tierOf.
pub fn tier_of(name: &str, description: &str) -> &'static str {
    static EVERY: LazyLock<Regex> = LazyLock::new(|| re(r"everyday|go-to|general|balanced"));
    static DEEP_D: LazyLock<Regex> =
        LazyLock::new(|| re(r"complex|professional|hardest|deep reasoning"));
    static QUICK_D: LazyLock<Regex> =
        LazyLock::new(|| re(r"affordable|easier|simpler|lightweight|cheap"));
    static QUICK_S: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(fast|affordable|easier|simpler|mini|nano|lite|haiku|luna|flash|small)")
    });
    static DEEP_S: LazyLock<Regex> =
        LazyLock::new(|| re(r"(complex|professional|reason|opus|astra|\bpro\b|max|large|r1)"));
    // A model's own description wins ("Fast, go-to model for … everyday work" is the everyday pick, not a quick one).
    let d = description.to_lowercase();
    if EVERY.is_match(&d) {
        return "everyday";
    }
    if DEEP_D.is_match(&d) {
        return "deep";
    }
    if QUICK_D.is_match(&d) {
        return "quick";
    }
    let s = format!("{name} {description}").to_lowercase();
    if QUICK_S.is_match(&s) {
        return "quick";
    }
    if DEEP_S.is_match(&s) {
        return "deep";
    }
    "everyday"
}

// ---- the list: each engine's status and models ----

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub tier: &'static str,
}

fn model(id: &str, name: &str, tier: &'static str) -> Model {
    Model {
        id: id.into(),
        name: name.into(),
        tier,
    }
}

/// One engine as the person has it: found or not, signed in or not (as the CLI itself says), version and models.
#[derive(Clone, Debug)]
pub struct Row {
    pub engine: Engine,
    pub name: String,
    pub installed: bool,
    pub signed_in: bool,
    pub line: String,
    pub version: String,
    pub models: Vec<Model>,
    pub bin: Option<PathBuf>,
    /// Which account the CLI is signed in to, as a hash (never shown, never the email itself): part of a warm Claude
    /// Code's key, so one started under another account is never used. Empty when unknown.
    pub account: String,
}

impl Row {
    fn missing(e: Engine, line: &str) -> Row {
        Row {
            engine: e,
            name: e.name().into(),
            installed: false,
            signed_in: false,
            line: line.into(),
            version: String::new(),
            models: vec![],
            bin: None,
            account: String::new(),
        }
    }

    /// The row the page gets (window.gtmDesktop.ai.list): never a path or a key.
    pub fn json(&self) -> Value {
        json!({
            "id": self.engine.id(), "name": self.name, "kind": if self.engine.is_key() { "key" } else { "cli" },
            "install": self.engine.install(), "installed": self.installed, "signedIn": self.signed_in, "line": self.line,
            "version": self.version,
            "models": self.models.iter().map(|m| json!({ "id": m.id, "name": m.name, "tier": m.tier })).collect::<Vec<_>>(),
        })
    }

    fn ready(&self) -> bool {
        self.installed && self.signed_in
    }
}

fn cli_row(e: Engine, bin: &Path, version: String, signed_in: bool, line: &str) -> Row {
    Row {
        engine: e,
        name: e.name().into(),
        installed: true,
        signed_in,
        line: if signed_in {
            line.into()
        } else {
            "Sign in to use it".into()
        },
        version,
        models: vec![],
        bin: Some(bin.to_owned()),
        account: String::new(),
    }
}

/// The signed-in account in `auth status --json`, as a hash of what tells accounts apart (never the email itself).
pub fn account_of(status: &str) -> String {
    use std::hash::{Hash, Hasher};
    let Ok(j) = serde_json::from_str::<Value>(status.trim()) else {
        return String::new();
    };
    let parts: Vec<String> = [
        "authMethod",
        "apiProvider",
        "apiKeySource",
        "email",
        "accountUuid",
        "orgId",
        "orgName",
        "subscriptionType",
    ]
    .iter()
    .map(|k| j[*k].as_str().unwrap_or_default().to_owned())
    .collect();
    if parts.iter().all(String::is_empty) {
        return String::new();
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Claude Code: Anthropic's own CLI, on the person's Claude plan. Signed in as `auth status` says.
async fn status_claude(bin: &Path) -> Row {
    let (_, v) = quick(bin, &["--version"]).await;
    let (_, out) = quick(bin, &["auth", "status", "--json"]).await;
    let signed = serde_json::from_str::<Value>(out.trim())
        .ok()
        .map(|j| j["loggedIn"] == true || j["logged_in"] == true || j["authenticated"] == true)
        .unwrap_or_else(|| {
            let l = out.to_lowercase();
            (l.contains("logged in") || l.contains("signed in")) && !l.contains("not logged in")
        });
    let mut r = cli_row(
        Engine::Claude,
        bin,
        v.split_whitespace().next().unwrap_or_default().into(),
        signed,
        "On your Claude plan",
    );
    r.account = account_of(&out);
    r.models = claude_models(&r.version);
    r
}

/// Claude Code's model names. Opus comes before Fable, so Auto never lands on Fable by itself: no plan has it as its
/// default, and on some plans it is billed as extra usage. The person picks it. Older Claude Codes don't know it.
fn claude_models(version: &str) -> Vec<Model> {
    let mut v = vec![
        model("opus", "Claude Opus", "deep"),
        model("sonnet", "Claude Sonnet", "everyday"),
        model("haiku", "Claude Haiku", "quick"),
    ];
    let mut n = version
        .split('.')
        .map(|x| x.parse::<u32>().unwrap_or_default());
    let mut part = || n.next().unwrap_or_default();
    if (part(), part(), part()) >= (2, 1, 257) {
        v.insert(1, model("fable", "Claude Fable", "deep"));
    }
    v
}

/// Claude Code's words when the account can't use the model that was picked.
fn model_refused(message: &str) -> bool {
    message
        .to_lowercase()
        .contains("issue with the selected model")
}

/// Codex's own model list (`codex debug models`): hidden and review models left out, by its priority, tiers from each
/// model's description. Empty for an older Codex without the command.
pub fn codex_models(stdout: &str) -> Vec<Model> {
    let Ok(j) = serde_json::from_str::<Value>(stdout.trim()) else {
        return vec![];
    };
    let list = if j.is_array() { &j } else { &j["models"] };
    let mut v: Vec<&Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| {
            x["visibility"] != "hide"
                && x["slug"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && !s.to_lowercase().contains("review"))
        })
        .collect();
    v.sort_by_key(|x| x["priority"].as_i64().unwrap_or(99));
    v.into_iter()
        .map(|x| {
            let slug = x["slug"].as_str().unwrap_or_default();
            let name = x["display_name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(slug);
            Model {
                id: slug.into(),
                name: name.into(),
                tier: tier_of(name, x["description"].as_str().unwrap_or_default()),
            }
        })
        .collect()
}

/// Codex: OpenAI's CLI, on the person's ChatGPT plan. Models come from its own catalogue.
async fn status_codex(bin: &Path) -> Row {
    let (_, v) = quick(bin, &["--version"]).await;
    let (ok, out) = quick(bin, &["login", "status"]).await;
    let l = out.to_lowercase();
    let signed = ok && l.contains("logged in") && !l.contains("not logged in");
    let (_, m, _) = quick_out(bin, &["debug", "models"], 15).await;
    let mut r = cli_row(
        Engine::Codex,
        bin,
        v.split_whitespace().last().unwrap_or_default().into(),
        signed,
        "On your ChatGPT plan",
    );
    r.models = codex_models(&m);
    if r.models.is_empty() {
        r.models = vec![model("", "Codex default", "everyday")];
    }
    r
}

/// Antigravity's `agy models`: the Gemini model slugs it names (at most 12), tiers from the slug.
pub fn agy_models(stdout: &str) -> Vec<Model> {
    static SLUG: LazyLock<Regex> = LazyLock::new(|| re(r"\bgemini-[a-z0-9.-]*[a-z0-9]\b"));
    static DEEP: LazyLock<Regex> = LazyLock::new(|| re(r"xhigh|high|pro|orchestrator"));
    static QUICK: LazyLock<Regex> = LazyLock::new(|| re(r"low|flash"));
    let mut ids: Vec<&str> = vec![];
    for m in SLUG.find_iter(stdout) {
        if !ids.contains(&m.as_str()) {
            ids.push(m.as_str());
        }
    }
    ids.into_iter()
        .take(12)
        .map(|id| Model {
            id: id.into(),
            name: format!("Gemini {}", &id["gemini-".len()..]).replace('-', " "),
            tier: if DEEP.is_match(id) {
                "deep"
            } else if QUICK.is_match(id) {
                "quick"
            } else {
                "everyday"
            },
        })
        .collect()
}

/// Google's CLI. Antigravity CLI has no sign-in status command; `agy usage --json` shows the quota without starting a
/// session, so it works only signed in. The older Gemini CLI: a cached Google sign-in or GEMINI_API_KEY.
async fn status_google(bin: &Path, home: &Path) -> Row {
    let (_, v) = quick(bin, &["--version"]).await;
    let version = v.trim().to_owned();
    if is_agy(bin) {
        static AUTH: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)auth|sign ?in|log ?in"));
        let (ok, _, err) = quick_out(bin, &["usage", "--json"], 15).await;
        let signed = ok && !AUTH.is_match(&err);
        let mut r = cli_row(
            Engine::Gemini,
            bin,
            version,
            signed,
            "On your Google account",
        );
        r.models = if signed {
            let (ok, out, _) = quick_out(bin, &["models"], 20).await;
            if ok { agy_models(&out) } else { vec![] }
        } else {
            vec![]
        };
        if r.models.is_empty() {
            r.models = vec![model("", "Gemini (its default)", "everyday")];
        }
        return r;
    }
    let signed = std::env::var_os("GEMINI_API_KEY").is_some_and(|k| !k.is_empty())
        || home.join(".gemini/oauth_creds.json").is_file()
        || home.join(".gemini/google_accounts.json").is_file();
    let mut r = cli_row(
        Engine::Gemini,
        bin,
        version,
        signed,
        "On your Google account",
    );
    r.name = "Gemini CLI".into();
    r.models = vec![
        model("pro", "Gemini Pro", "deep"),
        model("flash", "Gemini Flash", "everyday"),
        model("flash-lite", "Gemini Flash-Lite", "quick"),
    ];
    r
}

/// OpenCode's `opencode models`: one "provider/model" per line (at most 40).
pub fn opencode_models(stdout: &str) -> Vec<Model> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| re(r"^[\w.-]+/[\w.:-]+$"));
    let mut ids: Vec<&str> = vec![];
    for l in stdout.lines().map(str::trim) {
        if LINE.is_match(l) && !ids.contains(&l) {
            ids.push(l);
        }
    }
    ids.into_iter()
        .take(40)
        .map(|id| model(id, id, tier_of(id, "")))
        .collect()
}

/// OpenCode: the open CLI that reaches DeepSeek, Qwen, Kimi and more on the person's own keys. Signed in = it lists
/// models from at least one connected provider.
async fn status_opencode(bin: &Path) -> Row {
    let (_, v) = quick(bin, &["--version"]).await;
    let (ok, out, _) = quick_out(bin, &["models"], 20).await;
    let models = if ok { opencode_models(&out) } else { vec![] };
    let signed = !models.is_empty();
    let mut r = cli_row(
        Engine::OpenCode,
        bin,
        v.trim().to_owned(),
        signed,
        "On your own providers",
    );
    if !signed {
        r.line = "Connect a provider in OpenCode (/connect)".into();
    }
    r.models = if signed {
        models
    } else {
        vec![model("", "OpenCode default", "everyday")]
    };
    r
}

/// OpenRouter lists hundreds: offer the newest (by `created`) of each family people ask for, in this order.
pub fn openrouter_pick(data: &[Value]) -> Vec<Model> {
    static FAMILIES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r"^anthropic/claude-opus",
            r"^anthropic/claude-sonnet",
            r"^anthropic/claude-haiku",
            r"^openai/gpt-[\d.]+$",
            r"^google/gemini-[\d.]+-pro",
            r"^google/gemini-[\d.]+-flash$",
            r"^deepseek/deepseek-(chat|v[\d.]+)",
            r"^deepseek/deepseek-r",
            r"^qwen/qwen[\d.]*-max",
            r"^moonshotai/kimi",
        ]
        .into_iter()
        .map(re)
        .collect()
    });
    static OWNER: LazyLock<Regex> = LazyLock::new(|| re(r"^[\w-]+/"));
    let mut out: Vec<String> = vec![];
    for f in FAMILIES.iter() {
        let best = data
            .iter()
            .filter_map(|x| Some((x["id"].as_str()?, x["created"].as_i64().unwrap_or(0))))
            .filter(|(id, _)| f.is_match(id))
            .max_by_key(|(_, c)| *c);
        if let Some((id, _)) = best
            && !out.iter().any(|o| o == id)
        {
            out.push(id.to_owned());
        }
    }
    out.iter()
        .map(|id| model(id, &OWNER.replace(id, ""), tier_of(id, "")))
        .collect()
}

/// The key's row, kept 10 minutes (the menu bar looks every minute); forgotten when the key changes.
static KEY_ROW: Mutex<Option<(Instant, u64, Row)>> = Mutex::new(None);

fn key_hash(key: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

fn forget_key_row() {
    if let Ok(mut g) = KEY_ROW.lock() {
        *g = None;
    }
}

/// A pasted key's row: its models from its maker (a network call, made only here, at run time).
async fn status_openrouter(key: Option<String>) -> Row {
    let e = Engine::OpenRouter;
    let Some(key) = key else {
        return Row::missing(e, "Paste a key to use it");
    };
    let h = key_hash(&key);
    if let Ok(g) = KEY_ROW.lock()
        && let Some((at, kh, row)) = g.as_ref()
        && *kh == h
        && at.elapsed() < Duration::from_secs(600)
    {
        return row.clone();
    }
    let got = async {
        let r = gtm_providers::http_builder()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?
            .get(format!("{OPENROUTER}/models"))
            .bearer_auth(&key)
            .send()
            .await
            .ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.json::<Value>().await.ok()
    }
    .await;
    let mut row = Row::missing(e, "The key didn't work: paste it again");
    row.installed = true;
    if let Some(j) = got {
        let tail: String = key
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        row.signed_in = true;
        row.line = format!("Your OpenRouter key, ending {tail}");
        row.models = openrouter_pick(j["data"].as_array().map(Vec::as_slice).unwrap_or_default());
        if let Ok(mut g) = KEY_ROW.lock() {
            *g = Some((Instant::now(), h, row.clone()));
        }
    }
    row
}

/// Every engine's row, in Auto's order (each looks at once; a few small commands each).
pub async fn rows(data: &Path) -> Vec<Row> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let one = |e: Engine| {
        let home = home.clone();
        async move {
            let Some(bin) = find(e) else {
                return Row::missing(e, "Not installed");
            };
            match e {
                Engine::Claude => status_claude(&bin).await,
                Engine::Codex => status_codex(&bin).await,
                Engine::Gemini => status_google(&bin, &home).await,
                Engine::OpenCode => status_opencode(&bin).await,
                Engine::OpenRouter => Row::missing(e, "Paste a key to use it"),
            }
        }
    };
    let (a, b, c, d, k) = tokio::join!(
        one(Engine::Claude),
        one(Engine::Codex),
        one(Engine::Gemini),
        one(Engine::OpenCode),
        status_openrouter(key_of(data, Engine::OpenRouter.id())),
    );
    vec![a, b, c, d, k]
}

// ---- pasted keys and the menu's pick, kept on this computer ----

const KEYS: &str = "ai_keys";

/// A pasted key (keys.rs: the keychain, or a private file with GTM_KEYCHAIN=off).
pub fn key_of(data: &Path, id: &str) -> Option<String> {
    crate::keys::get(data, KEYS)?[id]
        .as_str()
        .map(str::to_owned)
        .filter(|k| !k.is_empty())
}

pub fn set_key(data: &Path, id: &str, key: &str) -> Result<(), String> {
    if !Engine::of(id).is_some_and(Engine::is_key) {
        return Err("Only an OpenRouter key goes here".into());
    }
    let k = key.trim();
    if k.chars().count() < 20 || k.chars().any(char::is_whitespace) {
        return Err("That doesn't look like a key".into());
    }
    let mut all = crate::keys::get(data, KEYS).unwrap_or_else(|| json!({}));
    all[id] = json!(k);
    crate::keys::set(data, KEYS, all)?;
    forget_key_row();
    Ok(())
}

pub fn remove_key(data: &Path, id: &str) {
    if let Some(mut all) = crate::keys::get(data, KEYS)
        && let Some(m) = all.as_object_mut()
        && m.remove(id).is_some()
        && let Err(e) = crate::keys::set(data, KEYS, all)
    {
        eprintln!("gtm desktop: {e}");
    }
    forget_key_row();
}

fn choice_file(data: &Path) -> PathBuf {
    data.join("ai-choice.json")
}

/// The model menu's pick: "auto" or "<engine>:<model>" (a model id may hold ':' itself).
pub fn read_choice(data: &Path) -> String {
    std::fs::read_to_string(choice_file(data))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["choice"].as_str().map(str::to_owned))
        .filter(|c| valid_choice(c))
        .unwrap_or_else(|| "auto".into())
}

fn valid_choice(c: &str) -> bool {
    c == "auto"
        || (c.len() <= 300
            && !c.chars().any(char::is_control)
            && c.split_once(':')
                .is_some_and(|(e, _)| Engine::of(e).is_some()))
}

pub fn save_choice(data: &Path, choice: &str) -> Result<(), String> {
    let c = choice.trim();
    let c = if c.is_empty() { "auto" } else { c };
    if !valid_choice(c) {
        return Err("Pick Auto or one of your AIs' models".into());
    }
    let _ = std::fs::create_dir_all(data);
    crate::keys::write_private(&choice_file(data), &json!({ "choice": c }).to_string())
}

// ---- Auto and a pick: what to try, best first ----

/// One model to try.
#[derive(Clone, Debug, PartialEq)]
pub struct Try {
    pub engine: Engine,
    pub engine_name: String,
    pub model: String,
    pub model_name: String,
}

impl Try {
    /// "Codex · GPT-6.3"; only "Claude Code" when it answers on its own default model.
    fn by(&self) -> String {
        if self.model_name.is_empty() {
            self.engine_name.clone()
        } else {
            format!("{} · {}", self.engine_name, self.model_name)
        }
    }
}

/// What answers a chat message: the model the person picked, else the one their own Claude Code answers with (no model
/// named, so its default for their plan), else Codex's best. Never a smaller one chosen from the message's words.
pub fn chat_plan(rows: &[Row], choice: &str) -> Vec<Try> {
    let picked = choice
        .split_once(':')
        .filter(|(_, m)| !m.is_empty())
        .map(|(e, _)| e);
    let mut n = 0;
    plan(rows, choice, "deep")
        .into_iter()
        .map(|mut t| {
            let theirs = n == 0 && picked == Some(t.engine.id());
            n += 1;
            if t.engine == Engine::Claude && !theirs {
                t.model.clear();
                t.model_name.clear();
            }
            t
        })
        .collect()
}

fn pick_for<'a>(r: &'a Row, kind: &str) -> Option<&'a Model> {
    r.models
        .iter()
        .find(|m| m.tier == kind)
        .or(if kind == "quick" {
            r.models.last()
        } else {
            r.models.first()
        })
}

/// The models to try for a job: a picked model alone first, then Auto's order for the kind (engines.js plan).
pub fn plan(rows: &[Row], choice: &str, kind: &str) -> Vec<Try> {
    let ready: Vec<&Row> = rows.iter().filter(|r| r.ready()).collect();
    let auto: Vec<Try> = Engine::ALL
        .iter()
        .filter_map(|e| {
            let r = ready.iter().find(|r| r.engine == *e)?;
            let m = pick_for(r, kind)?;
            Some(Try {
                engine: *e,
                engine_name: r.name.clone(),
                model: m.id.clone(),
                model_name: m.name.clone(),
            })
        })
        .collect();
    let Some((eid, mid)) = choice.split_once(':').filter(|_| choice != "auto") else {
        return auto;
    };
    // Fable is for the thinking and the writing; the app's own small lookups stay on the small model.
    if kind == "quick" && (eid, mid) == ("claude", "fable") {
        return auto;
    }
    let Some(r) = ready.iter().find(|r| r.engine.id() == eid) else {
        return auto;
    };
    // A tool picked without a model ("codex:") gets that tool's model for the job, like Auto would.
    let m = r
        .models
        .iter()
        .find(|m| m.id == mid)
        .or_else(|| mid.is_empty().then(|| pick_for(r, kind)).flatten());
    let picked = Try {
        engine: r.engine,
        engine_name: r.name.clone(),
        model: m.map(|m| m.id.clone()).unwrap_or_else(|| mid.to_owned()),
        model_name: m.map(|m| m.name.clone()).unwrap_or_else(|| {
            if mid.is_empty() {
                r.name.clone()
            } else {
                mid.to_owned()
            }
        }),
    };
    let mut out = vec![picked.clone()];
    out.extend(
        auto.into_iter()
            .filter(|a| !(a.engine == picked.engine && a.model == picked.model)),
    );
    out
}

/// Why an ask failed, in plain words; `signin` when signing in again would fix it.
fn failure(name: &str, out: &str, code: Option<i32>) -> (String, bool) {
    let s = out.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| s.contains(x));
    if has(&[
        "usage limit",
        "rate limit",
        "rate_limit",
        "quota",
        "too many requests",
        "limit reached",
        "out of credits",
        "insufficient",
        "429",
    ]) {
        // With its reset time when it says one (the chat's runs read it the same way: limit_in).
        return match limit_in(out) {
            Some((t, w)) if t.is_some() || w.is_some() => {
                (limit_message(name, t, w.as_deref()), false)
            }
            _ => (format!("{name} hit its limit"), false),
        };
    }
    if has(&[
        "not logged in",
        "log in",
        "login",
        "sign in",
        "unauthorized",
        "unauthorised",
        "401",
        "authenticat",
        "credentials",
    ]) {
        return (format!("{name} needs you to sign in again"), true);
    }
    if has(&["unknown model", "404"])
        || (s.contains("model")
            && has(&[
                "not found",
                "not available",
                "does not exist",
                "unsupported",
            ]))
    {
        return (format!("{name} doesn't offer that model"), false);
    }
    if has(&[
        "enotfound",
        "econnrefused",
        "network",
        "timed out",
        "fetch failed",
    ]) {
        return (format!("{name} couldn't reach the internet"), false);
    }
    let tail: String = out
        .trim()
        .lines()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" ");
    let code = code.map(|c| format!(" ({c})")).unwrap_or_default();
    (
        format!(
            "{name} stopped{code}: {}",
            tail.chars().take(200).collect::<String>()
        ),
        false,
    )
}

/// One request, flattened for a CLI.
#[derive(Default, Debug)]
pub struct Ask {
    pub system: String,
    pub prompt: String,
    pub images: Vec<(String, String)>, // (media type, base64)
    pub tools: bool,
    pub tool_names: Vec<String>,
    pub json: bool,
    pub fast: bool,
    /// The last thing the person said: what kind of job it is goes by its words.
    pub last_user: String,
}

fn text_of(content: &Value, images: &mut Vec<(String, String)>) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| match p["type"].as_str() {
                Some("text") => p["text"].as_str().map(str::to_owned),
                Some("image_url") => {
                    let url = p["image_url"]["url"]
                        .as_str()
                        .or(p["image_url"].as_str())
                        .unwrap_or_default();
                    if let Some(rest) = url.strip_prefix("data:")
                        && let Some((mt, data)) = rest.split_once(";base64,")
                    {
                        images.push((mt.to_owned(), data.to_owned()));
                        Some(format!("[picture {}]", images.len()))
                    } else {
                        Some(format!("[picture at {url}]"))
                    }
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// OpenAI chat messages (and tools) to one prompt.
pub fn flatten(body: &Value, fast: bool) -> Ask {
    let mut a = Ask {
        fast,
        json: body["response_format"]["type"] == "json_object",
        ..Default::default()
    };
    let msgs = body["messages"].as_array().cloned().unwrap_or_default();
    let mut system = vec![];
    let mut turns = vec![];
    for m in &msgs {
        let role = m["role"].as_str().unwrap_or("user");
        let text = text_of(&m["content"], &mut a.images);
        match role {
            "system" | "developer" => system.push(text),
            "assistant" => {
                let mut t = text;
                if let Some(calls) = m["tool_calls"].as_array().filter(|c| !c.is_empty()) {
                    let list: Vec<String> = calls
                        .iter()
                        .map(|c| {
                            format!(
                                "{} {} (call {})",
                                c["function"]["name"].as_str().unwrap_or_default(),
                                c["function"]["arguments"].as_str().unwrap_or("{}"),
                                c["id"].as_str().unwrap_or_default()
                            )
                        })
                        .collect();
                    t = format!("{t}\n[asked the app to run: {}]", list.join("; "))
                        .trim()
                        .to_owned();
                }
                turns.push(("Assistant", t));
            }
            "tool" => turns.push((
                "Tool result",
                format!(
                    "(call {}) {text}",
                    m["tool_call_id"].as_str().unwrap_or_default()
                ),
            )),
            _ => {
                a.last_user = text.clone();
                turns.push(("User", text));
            }
        }
    }
    a.prompt = if turns.len() == 1 && turns[0].0 == "User" {
        turns.remove(0).1
    } else {
        let mut p: Vec<String> = turns
            .iter()
            .map(|(who, t)| format!("{who}:\n{t}"))
            .collect();
        p.push("Write the assistant's next turn.".into());
        p.join("\n\n")
    };
    if let Some(tools) = body["tools"].as_array().filter(|t| !t.is_empty()) {
        a.tools = true;
        a.tool_names = tools
            .iter()
            .filter_map(|t| t["function"]["name"].as_str().map(str::to_owned))
            .collect();
        let list: Vec<Value> = tools.iter().map(|t| json!({ "name": t["function"]["name"], "description": t["function"]["description"], "parameters": t["function"]["parameters"] })).collect();
        system.push(format!(
            "You work inside an app, through its tools: they are the only way to see or change the company's data, and \
             the app runs them for you. Whenever an answer depends on the company's data or needs an action, call the \
             tools first: list the calls in tool_calls (name, and arguments_json: the arguments as a JSON string) and \
             leave text empty. Never make data up and never say a tool isn't available. The app sends the results in the \
             next turn. Only when you have what you need, answer the person in text with tool_calls empty. The tools:\n{}",
            serde_json::to_string(&list).unwrap_or_default()
        ));
    } else if a.json {
        system.push("Answer with one JSON object only: no other words, no code fences.".into());
    }
    a.system = system.join("\n\n");
    a
}

/// What came back: the text and any tool calls (OpenAI's shape).
#[derive(Debug, Default)]
pub struct Answer {
    pub text: String,
    pub tool_calls: Vec<Value>,
    pub by: String,
}

fn shaped(v: &Value) -> Answer {
    let calls = v["tool_calls"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, c)| {
                    let args = c["arguments_json"].as_str().map(str::to_owned).unwrap_or_else(|| c["arguments"].to_string());
                    json!({ "id": format!("call_{:016x}{i}", rand_u64()), "type": "function", "function": { "name": c["name"], "arguments": args } })
                })
                .collect()
        })
        .unwrap_or_default();
    Answer {
        text: v["text"].as_str().unwrap_or_default().to_owned(),
        tool_calls: calls,
        by: String::new(),
    }
}

fn strip_fences(t: &str) -> String {
    let t = t.trim();
    let t = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .unwrap_or(t);
    t.strip_suffix("```").unwrap_or(t).trim().to_owned()
}

/// The longest any run may take: the server's cap for background work (`gtm_areas::b::runs::WORK_CAP`).
const LONGEST: Duration = Duration::from_secs(4 * 60 * 60);

/// Run a CLI with `stdin`; `stop` sees each stdout line and can end the run early (the CLI is stopped). Stdout and
/// stderr are read at once, so neither can fill up and hold the CLI. Stopped when it says nothing for 180 s, and
/// after [`LONGEST`] in all (whoever asked keeps its own, shorter clock: it hangs up and the CLI is stopped).
async fn run(
    c: tokio::process::Command,
    stdin: &[u8],
    mut stop: impl FnMut(&str) -> bool,
) -> Result<(Option<i32>, String, String), String> {
    let o = Live {
        cap: LONGEST,
        ..Live::default()
    };
    let r = run_live(c, stdin, &o, |l| if stop(l) { Line::End } else { Line::Go }).await?;
    match r.ended {
        Ended::Silent => Err(format!(
            "said nothing for {} s, so it was stopped",
            o.silence.as_secs()
        )),
        Ended::Capped => Err(format!("took longer than {} minutes", o.cap.as_secs() / 60)),
        _ => Ok((r.code, r.out, r.err)),
    }
}

/// How a live run is watched.
pub struct Live {
    /// The most it may take in all.
    pub cap: Duration,
    /// The most it may say nothing (an announced retry adds its delay).
    pub silence: Duration,
    /// Stop asked (the Stop button): SIGINT, 5 s, SIGTERM, 5 s, SIGKILL to its whole process group.
    pub stop: Option<Arc<Stop>>,
}
impl Default for Live {
    fn default() -> Self {
        Live {
            cap: Duration::from_secs(15 * 60),
            silence: Duration::from_secs(180),
            stop: None,
        }
    }
}

/// A Stop for one run, asked before or during it.
#[derive(Default)]
pub struct Stop {
    asked: std::sync::atomic::AtomicBool,
    note: tokio::sync::Notify,
}
impl Stop {
    pub fn ask(&self) {
        self.asked.store(true, std::sync::atomic::Ordering::SeqCst);
        self.note.notify_waiters();
        self.note.notify_one();
    }
    pub fn asked(&self) -> bool {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }
    async fn wait(&self) {
        if self.asked() {
            return;
        }
        self.note.notified().await;
    }
}

/// What a line of output means for the watch.
pub enum Line {
    Go,
    /// End the run now (it gave what was needed).
    End,
    /// It announced a retry in this long: don't count that as silence.
    Wait(Duration),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Ended {
    Exited,
    Early,
    Stopped,
    Silent,
    Capped,
}

pub struct Ran {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
    pub ended: Ended,
}

/// Send a signal to a process group (unix); on Windows only the hard stop exists.
#[cfg(unix)]
fn signal_group(pid: u32, sig: &str) {
    let _ = std::process::Command::new("/bin/kill")
        .arg(format!("-{sig}"))
        .arg(format!("-{pid}"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Stop a CLI and everything it started: SIGINT (Claude Code ends its turn and keeps the session), 5 s, SIGTERM, 5 s,
/// SIGKILL.
async fn stop_group(pid: Option<u32>, child: &mut tokio::process::Child) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        for (sig, wait) in [("INT", 5), ("TERM", 5)] {
            signal_group(pid, sig);
            if tokio::time::timeout(Duration::from_secs(wait), child.wait())
                .await
                .is_ok()
            {
                signal_group(pid, "KILL");
                return;
            }
        }
        signal_group(pid, "KILL");
    }
    let _ = pid;
    let _ = child.kill().await;
}

/// Run a CLI in its own process group, watched: each stdout line goes to `on_line`; it is stopped (whole group) on
/// Stop, after `silence` with no output, or at `cap`.
pub async fn run_live(
    c: tokio::process::Command,
    stdin: &[u8],
    o: &Live,
    on_line: impl FnMut(&str) -> Line,
) -> Result<Ran, String> {
    watch(spawn_piped(c)?, stdin, o, on_line).await
}

/// Start a CLI in its own process group with its stdin, stdout and stderr piped (it waits for its stdin).
fn spawn_piped(mut c: tokio::process::Command) -> Result<tokio::process::Child, String> {
    c.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(unix)]
    c.process_group(0);
    let child = c.spawn().map_err(|e| e.to_string())?;
    if let (Some(pid), Ok(mut g)) = (child.id(), LIVE.lock()) {
        g.insert(pid);
    }
    Ok(child)
}

/// The CLIs started and not seen to end (one whose run was dropped stays here: what it started may still be going).
static LIVE: LazyLock<Mutex<std::collections::HashSet<u32>>> = LazyLock::new(Mutex::default);

fn ended(pid: Option<u32>) {
    if let (Some(pid), Ok(mut g)) = (pid, LIVE.lock()) {
        g.remove(&pid);
    }
}

/// Which of `pids` are still our own children leading their own group (a number the system has given to another program
/// since is never touched), and whether each still runs. `ps`: lines of pid, parent, group, state.
fn still_ours(pids: &[u32], me: u32, ps: &str) -> Vec<(u32, bool)> {
    ps.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let mut n = || w.next()?.parse::<u32>().ok();
            let (pid, parent, group) = (n()?, n()?, n()?);
            let runs = !w.next()?.starts_with('Z');
            (pids.contains(&pid) && parent == me && group == pid).then_some((pid, runs))
        })
        .collect()
}

/// Quit: every CLI still running ends, with everything it started. A chat's was already told to stop when its answer
/// was let go (it keeps its session); it gets half a second to do it.
pub fn stop_all() {
    #[cfg(unix)]
    {
        let ours = || {
            let pids: Vec<u32> = LIVE
                .lock()
                .map(|g| g.iter().copied().collect())
                .unwrap_or_default();
            if pids.is_empty() {
                return vec![];
            }
            let ps = std::process::Command::new("/bin/ps")
                .args(["-axo", "pid=,ppid=,pgid=,stat="])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            still_ours(&pids, std::process::id(), &ps)
        };
        let mut left = ours();
        for (pid, _) in left.iter().filter(|(_, runs)| *runs) {
            signal_group(*pid, "INT");
        }
        let end = Instant::now() + Duration::from_millis(500);
        while left.iter().any(|(_, runs)| *runs) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
            left = ours();
        }
        for (pid, _) in left {
            signal_group(pid, "KILL");
        }
    }
}

/// A CLI's stdout, line by line.
type OutLines = tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>;

/// Watch a started CLI (see [`run_live`]); `stdin` is written first unless its stdin was already taken.
async fn watch(
    child: tokio::process::Child,
    stdin: &[u8],
    o: &Live,
    on_line: impl FnMut(&str) -> Line,
) -> Result<Ran, String> {
    watch_from(child, None, vec![], stdin, o, on_line).await
}

/// `watch`, on stdout already being read (`read`, with the lines read so far, `said`, which go to `on_line` first).
async fn watch_from(
    mut child: tokio::process::Child,
    read: Option<OutLines>,
    said: Vec<String>,
    stdin: &[u8],
    o: &Live,
    mut on_line: impl FnMut(&str) -> Line,
) -> Result<Ran, String> {
    use tokio::io::AsyncBufReadExt;
    let pid = child.id();
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(stdin).await;
    }
    let so = read.or_else(|| {
        child
            .stdout
            .take()
            .map(|s| tokio::io::BufReader::new(s).lines())
    });
    let se = child.stderr.take();
    let errs = tokio::spawn(async move {
        let mut err = Vec::new();
        if let Some(mut s) = se {
            let _ = s.read_to_end(&mut err).await;
        }
        String::from_utf8_lossy(&err).into_owned()
    });
    let start = tokio::time::Instant::now();
    let cap_at = start + o.cap;
    let mut quiet_at = start + o.silence;
    let mut out = String::new();
    let mut ended = Ended::Exited;
    for l in &said {
        out.push_str(l);
        out.push('\n');
        let _ = on_line(l);
    }
    if let Some(mut lines) = so {
        loop {
            let stop = async {
                match &o.stop {
                    Some(s) => s.wait().await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                l = lines.next_line() => match l {
                    Ok(Some(l)) => {
                        quiet_at = tokio::time::Instant::now() + o.silence;
                        out.push_str(&l);
                        out.push('\n');
                        match on_line(&l) {
                            Line::Go => {}
                            Line::Wait(d) => quiet_at += d,
                            Line::End => { ended = Ended::Early; break; }
                        }
                    }
                    _ => break,
                },
                _ = stop => { ended = Ended::Stopped; break; }
                _ = tokio::time::sleep_until(quiet_at.min(cap_at)) => {
                    ended = if tokio::time::Instant::now() >= cap_at { Ended::Capped } else { Ended::Silent };
                    break;
                }
            }
        }
        if ended == Ended::Stopped {
            // Give it its graceful stop while still reading what it says last (the turn's end, the session).
            let reader = async {
                while let Ok(Some(l)) = lines.next_line().await {
                    out.push_str(&l);
                    out.push('\n');
                    let _ = on_line(&l);
                }
            };
            let stopper = stop_group(pid, &mut child);
            let _ = tokio::time::timeout(Duration::from_secs(12), async {
                tokio::join!(reader, stopper);
            })
            .await;
        } else if ended != Ended::Exited {
            if ended == Ended::Early {
                let _ = child.kill().await;
            } else {
                stop_group(pid, &mut child).await;
            }
        }
    }
    let st = tokio::time::timeout(Duration::from_secs(12), child.wait()).await;
    if st.is_err() {
        let _ = child.kill().await;
    }
    self::ended(pid);
    let code = match ended {
        Ended::Early => Some(0),
        _ => st.ok().and_then(Result::ok).and_then(|s| s.code()),
    };
    let err = tokio::time::timeout(Duration::from_secs(2), errs)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    Ok(Ran {
        code,
        out,
        err,
        ended,
    })
}

fn private_dir(base: &Path, name: &str) -> PathBuf {
    let d = base.join(name);
    let _ = std::fs::create_dir_all(&d);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    }
    d
}

async fn ask_claude(
    bin: &Path,
    work: &Path,
    a: &Ask,
    model: &str,
) -> Result<Answer, (String, bool)> {
    let model = match model {
        "" if a.fast => "haiku",
        "" => "sonnet",
        m => m,
    };
    let mut content = vec![json!({ "type": "text", "text": a.prompt })];
    for (mt, data) in &a.images {
        content.push(json!({ "type": "image", "source": { "type": "base64", "media_type": mt, "data": data } }));
    }
    let line = json!({ "type": "user", "message": { "role": "user", "content": content } })
        .to_string()
        + "\n";
    let mut c = claude_command(bin, &private_dir(work, "claude"));
    c.args([
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        CLAUDE_NO_PERSONAL_SETUP,
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--model",
        model,
    ]);
    if !a.system.is_empty() {
        c.args(["--system-prompt", &a.system]);
    }
    if a.tools {
        c.args(["--json-schema", SHAPE]);
    }
    // The model calls our tools as its own tool calls (it does so more reliably than writing them in the JSON shape).
    // Claude Code can't run them, so the calls are collected up to the point it would answer them, and it's stopped.
    let names = a.tool_names.clone();
    let mut calls: Vec<Value> = vec![];
    let (code, out, err) = run(c, line.as_bytes(), |l| {
        let Ok(e) = serde_json::from_str::<Value>(l) else {
            return false;
        };
        if e["type"] == "assistant" {
            for b in e["message"]["content"].as_array().into_iter().flatten() {
                if b["type"] == "tool_use"
                    && b["name"]
                        .as_str()
                        .is_some_and(|n| names.iter().any(|x| x == n))
                {
                    calls.push(b.clone());
                }
            }
        }
        e["type"] == "user" && !calls.is_empty()
    })
    .await
    .map_err(|e| (format!("Claude Code {e}"), false))?;
    if !calls.is_empty() {
        let list: Vec<Value> = calls
            .iter()
            .map(|b| {
                let i = &b["input"];
                let args = match i["arguments_json"].as_str() {
                    Some(s) if i.as_object().is_some_and(|o| o.len() == 1) => s.to_owned(),
                    _ => i.to_string(),
                };
                json!({ "name": b["name"], "arguments_json": args })
            })
            .collect();
        return Ok(shaped(&json!({ "text": "", "tool_calls": list })));
    }
    let result = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|e| e["type"] == "result");
    match result {
        Some(r) if r["is_error"] != true && code == Some(0) => {
            if a.tools {
                let v = if r["structured_output"].is_object() {
                    r["structured_output"].clone()
                } else {
                    serde_json::from_str(&strip_fences(r["result"].as_str().unwrap_or_default()))
                        .unwrap_or_default()
                };
                Ok(shaped(&v))
            } else {
                let t = r["result"].as_str().unwrap_or_default();
                Ok(Answer {
                    text: if a.json {
                        strip_fences(t)
                    } else {
                        t.to_owned()
                    },
                    ..Default::default()
                })
            }
        }
        r => Err(failure(
            "Claude Code",
            &format!(
                "{err}\n{}",
                r.map(|r| r["result"].to_string()).unwrap_or(out)
            ),
            code,
        )),
    }
}

async fn ask_codex(
    bin: &Path,
    work: &Path,
    a: &Ask,
    model: &str,
) -> Result<Answer, (String, bool)> {
    let dir = private_dir(work, "codex");
    let stamp = format!(
        "{}-{}",
        std::process::id(),
        Instant::now().elapsed().as_nanos() ^ rand_u64()
    );
    let out_file = dir.join(format!("last-{stamp}.txt"));
    let mut files = vec![out_file.clone()];
    let mut c = command(bin, &dir);
    c.args([
        "exec",
        "--json",
        "--skip-git-repo-check",
        "--ephemeral",
        "--ignore-user-config",
        "-s",
        "read-only",
        "-c",
        "approval_policy=\"never\"",
        "-o",
    ])
    .arg(&out_file);
    if !model.is_empty() {
        c.args(["-m", model]);
    }
    if a.tools {
        let f = dir.join(format!("shape-{stamp}.json"));
        let _ = std::fs::write(&f, SHAPE);
        c.arg("--output-schema").arg(&f);
        files.push(f);
    }
    for (i, (mt, data)) in a.images.iter().enumerate() {
        let ext = mt.rsplit('/').next().unwrap_or("png");
        let f = dir.join(format!("picture-{stamp}-{i}.{ext}"));
        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(data) {
            let _ = std::fs::write(&f, b);
            c.arg("-i").arg(&f);
            files.push(f);
        }
    }
    c.arg("-");
    let prompt = if a.system.is_empty() {
        a.prompt.clone()
    } else {
        format!("{}\n\n---\n\n{}", a.system, a.prompt)
    };
    let res = run(c, prompt.as_bytes(), |_| false).await;
    let text = std::fs::read_to_string(&out_file)
        .unwrap_or_default()
        .trim()
        .to_owned();
    for f in files {
        let _ = std::fs::remove_file(f);
    }
    let (code, out, err) = res.map_err(|e| (format!("Codex {e}"), false))?;
    if code != Some(0) || text.is_empty() {
        return Err(failure("Codex", &format!("{err}\n{out}"), code));
    }
    Ok(if a.tools {
        shaped(&serde_json::from_str(&strip_fences(&text)).unwrap_or_default())
    } else {
        Answer {
            text: if a.json { strip_fences(&text) } else { text },
            ..Default::default()
        }
    })
}

fn rand_u64() -> u128 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    u64::from_le_bytes(b) as u128
}

/// The system words and the prompt in one, for a CLI without a system prompt flag.
fn joined(a: &Ask) -> String {
    if a.system.is_empty() {
        a.prompt.clone()
    } else {
        format!("{}\n\n---\n\n{}", a.system, a.prompt)
    }
}

/// A CLI's plain-text answer: for tool calls, the JSON shape if it's there (else its words); JSON asks without fences.
fn from_text(text: &str, a: &Ask) -> Answer {
    if a.tools {
        let t = strip_fences(text);
        let v = serde_json::from_str::<Value>(&t).ok().or_else(|| {
            let (i, j) = (t.find('{')?, t.rfind('}')?);
            (i < j)
                .then(|| serde_json::from_str(&t[i..=j]).ok())
                .flatten()
        });
        if let Some(v) = v.filter(|v| v.get("text").is_some() || v.get("tool_calls").is_some()) {
            return shaped(&v);
        }
    }
    Answer {
        text: if a.json {
            strip_fences(text)
        } else {
            text.trim().to_owned()
        },
        ..Default::default()
    }
}

/// The Gemini CLI's own tools, all off (it may use none of them here).
const GEMINI_TOOLS: &[&str] = &[
    "run_shell_command",
    "write_file",
    "replace",
    "read_file",
    "read_many_files",
    "list_directory",
    "glob",
    "search_file_content",
    "web_fetch",
    "google_web_search",
    "save_memory",
    "write_todos",
];

/// Google's CLI (engines.js agy / geminiCli): its project settings in a private folder with no MCP servers and its
/// own tools off; Antigravity in its sandbox; the answer from its JSON output.
async fn ask_google(
    bin: &Path,
    work: &Path,
    a: &Ask,
    model: &str,
) -> Result<Answer, (String, bool)> {
    let agy = is_agy(bin);
    let name = if agy { "Antigravity CLI" } else { "Gemini CLI" };
    let dir = private_dir(work, if agy { "agy" } else { "gemini" });
    let _ = if agy {
        // Its workspace MCP file ("<workspace>/.agents/mcp_config.json, which applies only to that workspace").
        crate::keys::write_private(
            &private_dir(&dir, ".agents").join("mcp_config.json"),
            r#"{"mcpServers":{}}"#,
        )
    } else {
        crate::keys::write_private(
            &private_dir(&dir, ".gemini").join("settings.json"),
            &json!({ "mcpServers": {}, "tools": { "exclude": GEMINI_TOOLS }, "excludeTools": GEMINI_TOOLS })
                .to_string(),
        )
    };
    let mut prompt = joined(a);
    if a.tools && !agy {
        prompt = format!("{prompt}\n\n{SHAPE_IN_WORDS}");
    }
    let mut c = command(bin, &dir);
    c.args(["-p", &prompt]);
    if agy {
        if !model.is_empty() {
            c.args(["--model", model]);
        }
        c.args([
            "--output-format",
            "json",
            "--sandbox",
            "--disable-slash-commands",
        ]);
        if a.tools {
            c.args(["--json-schema", SHAPE]);
        }
    } else {
        if !model.is_empty() {
            c.args(["-m", model]);
        }
        c.args(["-o", "json", "--approval-mode", "default", "--skip-trust"]);
        if let Some(k) = std::env::var_os("GEMINI_API_KEY") {
            c.env("GEMINI_API_KEY", k);
        }
    }
    let (code, out, err) = run(c, b"", |_| false)
        .await
        .map_err(|e| (format!("{name} {e}"), false))?;
    let j: Option<Value> = out.find('{').and_then(|i| {
        serde_json::Deserializer::from_str(&out[i..])
            .into_iter::<Value>()
            .next()
            .and_then(Result::ok)
    });
    if let Some(j) = &j
        && j["status"] == "ERROR"
        && !j["error"].is_null()
    {
        let m = j["error"]["message"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| j["error"].to_string());
        return Err(failure(name, &format!("{err}\n{m}"), code));
    }
    let structured = j
        .as_ref()
        .map(|j| j["structured_output"].clone())
        .filter(Value::is_object);
    let text = match &j {
        Some(j) => ["response", "result", "text"]
            .iter()
            .find_map(|k| j[*k].as_str())
            .unwrap_or_default()
            .trim()
            .to_owned(),
        None if code == Some(0) => out.trim().to_owned(),
        None => String::new(),
    };
    if code != Some(0) || (text.is_empty() && structured.is_none()) {
        return Err(failure(name, &format!("{err}\n{out}"), code));
    }
    Ok(match structured {
        Some(v) if a.tools => shaped(&v),
        _ => from_text(&text, a),
    })
}

/// OpenCode (engines.js opencode): its config in a private folder, no MCP servers, every tool of its own off.
async fn ask_opencode(
    bin: &Path,
    work: &Path,
    a: &Ask,
    model: &str,
) -> Result<Answer, (String, bool)> {
    static ANSI: LazyLock<Regex> = LazyLock::new(|| re(r"\x1b\[[0-9;]*m"));
    let dir = private_dir(work, "opencode");
    let cfg = dir.join("opencode.json");
    let _ = crate::keys::write_private(
        &cfg,
        &json!({
            "$schema": "https://opencode.ai/config.json",
            "mcp": {},
            "tools": { "*": false },
            "permission": { "edit": "deny", "bash": "deny", "webfetch": "deny" },
        })
        .to_string(),
    );
    let mut prompt = joined(a);
    if a.tools {
        prompt = format!("{prompt}\n\n{SHAPE_IN_WORDS}");
    }
    // A message is its last argument: one starting with '-' would read as an option.
    if prompt.starts_with('-') {
        prompt.insert(0, ' ');
    }
    let mut c = command(bin, &dir);
    c.env("OPENCODE_CONFIG", &cfg).arg("run");
    if !model.is_empty() {
        c.args(["--model", model]);
    }
    c.arg(&prompt);
    let (code, out, err) = run(c, b"", |_| false)
        .await
        .map_err(|e| (format!("OpenCode {e}"), false))?;
    let text = ANSI.replace_all(&out, "").trim().to_owned();
    if code != Some(0) || text.is_empty() {
        return Err(failure("OpenCode", &format!("{err}\n{out}"), code));
    }
    Ok(from_text(&text, a))
}

/// A pasted OpenRouter key: the request goes to OpenRouter as it came (it speaks the same API, tools included), with
/// the picked model. The key goes only there.
/// An ask on the person's OpenRouter key: billed per token, so held through the spending guard like any paid request.
async fn ask_openrouter(key: &str, raw: &Value, model: &str) -> Result<Answer, (String, bool)> {
    let mut body = json!({ "model": model, "messages": raw["messages"] });
    for k in [
        "tools",
        "tool_choice",
        "response_format",
        "temperature",
        "max_tokens",
        "top_p",
        "stop",
    ] {
        if !raw[k].is_null() {
            body[k] = raw[k].clone();
        }
    }
    let client = gtm_providers::http_builder()
        .timeout(Duration::from_secs(15 * 60))
        .build()
        .map_err(|_| ("OpenRouter couldn't start".to_owned(), false))?;
    use gtm_ai::metered;
    // The most it may cost is enforced by the request itself.
    if body["max_tokens"].as_u64().is_none_or(|n| n == 0) {
        body["max_tokens"] = json!(metered::MAX_OUTPUT);
    }
    let ceiling = metered::ceiling_usd(
        model,
        metered::input_tokens(&body["messages"]) + metered::input_tokens(&body["tools"]),
        body["max_tokens"].as_u64().unwrap_or(metered::MAX_OUTPUT),
    );
    let mut held = metered::hold(
        &metered::company().unwrap_or_default(),
        &format!("ai:{model}"),
        ceiling,
        true,
        None,
    )
    .await
    .map_err(|m| (m, false))?;
    let r = client
        .post(format!("{OPENROUTER}/chat/completions"))
        .bearer_auth(key)
        .header("x-title", "GTM Engineers")
        .json(&body)
        .send()
        .await;
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            // Never sent: nothing was billed. A timeout may have been: its hold stays.
            if e.is_connect()
                && let Some(h) = held.take()
            {
                h.release().await;
            }
            return Err(("OpenRouter couldn't reach the internet".to_owned(), false));
        }
    };
    let status = r.status();
    let text = r.text().await.unwrap_or_default();
    if let Some(h) = held {
        if !status.is_success() {
            h.release().await;
        } else if let Some(usd) = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|j| metered::usage_usd(model, &j["usage"]))
        {
            h.settle(usd, Some("openrouter")).await;
        }
    }
    if !status.is_success() {
        let code = status.as_u16();
        let why = if code == 402 {
            "insufficient credits".to_owned()
        } else {
            text
        };
        return Err(failure(
            "OpenRouter",
            &format!("{code} {why}"),
            Some(code.into()),
        ));
    }
    let msg = serde_json::from_str::<Value>(&text)
        .ok()
        .map(|j| j["choices"][0]["message"].clone())
        .filter(Value::is_object)
        .ok_or_else(|| ("OpenRouter gave no answer".to_owned(), false))?;
    let content = msg["content"].as_str().unwrap_or_default();
    Ok(Answer {
        text: if raw["response_format"]["type"] == "json_object" {
            strip_fences(content)
        } else {
            content.to_owned()
        },
        tool_calls: msg["tool_calls"].as_array().cloned().unwrap_or_default(),
        by: String::new(),
    })
}

/// When the engines were last looked at, and what was found.
type Checked = (Instant, Vec<Row>);

/// The longest an ask waits for a second look at which AI is ready (a look takes about 1.3 s).
const LOOK_AGAIN: Duration = Duration::from_secs(6);

/// The bridge: the person's AIs (looked at again after 30 s), the menu's pick, and asks.
#[derive(Clone)]
pub struct Bridge {
    token: String,
    data: PathBuf,
    work: PathBuf,
    rows: Arc<Mutex<Option<Checked>>>,
    /// Background work's AI slots.
    gate: Arc<tokio::sync::Semaphore>,
    /// The chat's own slots: a chat answer never waits behind background work.
    chat_gate: Arc<tokio::sync::Semaphore>,
}

impl Bridge {
    /// `data`: the app's data folder (pasted keys, the menu's pick; the CLIs' private folders go in data/ai).
    pub fn new(token: String, data: PathBuf) -> Self {
        Bridge {
            token,
            work: data.join("ai"),
            data,
            rows: Arc::new(Mutex::new(None)),
            gate: Arc::new(tokio::sync::Semaphore::new(3)),
            chat_gate: Arc::new(tokio::sync::Semaphore::new(2)),
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub async fn rows(&self, force: bool) -> Vec<Row> {
        if !force
            && let Ok(g) = self.rows.lock()
            && let Some((at, v)) = g.as_ref()
            && at.elapsed() < Duration::from_secs(30)
        {
            return v.clone();
        }
        let v = rows(&self.data).await;
        if let Ok(mut g) = self.rows.lock() {
            *g = Some((Instant::now(), v.clone()));
        }
        v
    }

    /// The AI list for a run, without waiting on the checks: the last list (any age) at once, checked again in the
    /// background once it's over 30 s old. Only the app's first run waits. (Checking every engine takes ~1.3 s, mostly
    /// Antigravity's usage and model list, which a chat run never uses: it used to come before the first word whenever
    /// the list was older than 30 s.) A run that fails for sign-in or limit clears the list, so the next one checks.
    pub async fn rows_now(&self) -> Vec<Row> {
        let cached = self.rows.lock().ok().and_then(|g| g.clone());
        match cached {
            Some((at, v)) => {
                if at.elapsed() >= Duration::from_secs(30) {
                    let me = self.clone();
                    tokio::spawn(async move {
                        let _ = me.rows(true).await;
                    });
                }
                v
            }
            None => self.rows(false).await,
        }
    }

    /// The AI list for an ask. When the list says no AI is ready, it is looked at once more before the ask is given up:
    /// the person may have signed in since (in Terminal, on the AI's site). Whoever has an AI ready never waits.
    async fn rows_for_ask(&self) -> Vec<Row> {
        let me = self.clone();
        // Its own task: a look that takes too long still ends, and the next ask reads what it found.
        let look = async move { tokio::spawn(async move { me.rows(true).await }).await.ok() };
        self.look_again(LOOK_AGAIN, look).await
    }

    async fn look_again(
        &self,
        limit: Duration,
        look: impl Future<Output = Option<Vec<Row>>>,
    ) -> Vec<Row> {
        let kept = self.rows_now().await;
        if kept.iter().any(Row::ready) {
            return kept;
        }
        match tokio::time::timeout(limit, look).await {
            Ok(Some(fresh)) => fresh,
            _ => kept,
        }
    }

    /// Ask with the pick (or Auto's best for the kind of job); on a failure, the next (at most 3 tries). `raw` is the
    /// request as it came (an OpenRouter key gets it as it is). Ok: the answer (its `by` names who answered) and a
    /// note when another one couldn't first.
    pub async fn answer(
        &self,
        a: &Ask,
        raw: &Value,
        choice: &str,
        kind: &str,
    ) -> Result<(Answer, String), (String, bool)> {
        let rows = self.rows_for_ask().await;
        // GTM_DESKTOP_AI_ENGINE=claude|codex|…: only that one.
        let only = std::env::var("GTM_DESKTOP_AI_ENGINE").unwrap_or_default();
        let tries: Vec<Try> = plan(&rows, choice, kind)
            .into_iter()
            .filter(|t| only.is_empty() || t.engine.id() == only)
            .take(3)
            .collect();
        if tries.is_empty() {
            return Err((
                "No AI on this computer is ready: install or sign in to one (Claude Code, Codex, …)"
                    .into(),
                true,
            ));
        }
        let _permit = self.gate.acquire().await;
        let mut misses: Vec<(String, bool)> = vec![];
        for t in tries {
            let started = Instant::now();
            let bin = rows
                .iter()
                .find(|r| r.engine == t.engine)
                .and_then(|r| r.bin.clone());
            let w = &self.work;
            let r = match (t.engine, bin) {
                (Engine::OpenRouter, _) => match key_of(&self.data, t.engine.id()) {
                    Some(k) => ask_openrouter(&k, raw, &t.model).await,
                    None => Err(("OpenRouter has no key here: paste it again".into(), true)),
                },
                (_, None) => Err((format!("{} isn't installed", t.engine_name), false)),
                (Engine::Claude, Some(b)) => ask_claude(&b, w, a, &t.model).await,
                (Engine::Codex, Some(b)) => ask_codex(&b, w, a, &t.model).await,
                (Engine::Gemini, Some(b)) => ask_google(&b, w, a, &t.model).await,
                (Engine::OpenCode, Some(b)) => ask_opencode(&b, w, a, &t.model).await,
            };
            match r {
                Ok(mut ans) => {
                    ans.by = t.by();
                    eprintln!(
                        "ai: {} answered in {} ms",
                        ans.by,
                        started.elapsed().as_millis()
                    );
                    let note = if misses.is_empty() {
                        String::new()
                    } else {
                        let m: Vec<&str> = misses.iter().map(|m| m.0.as_str()).collect();
                        format!("{}, so {} answered.", m.join("; "), t.engine_name)
                    };
                    return Ok((ans, note));
                }
                Err(m) => {
                    eprintln!("ai: {}", m.0);
                    misses.push(m);
                }
            }
        }
        // Signed out everywhere: forget what was found so the next ask looks again.
        if let Ok(mut g) = self.rows.lock() {
            *g = None;
        }
        let signin = misses.iter().all(|m| m.1);
        Err((
            misses
                .into_iter()
                .map(|m| m.0)
                .collect::<Vec<_>>()
                .join("; "),
            signin,
        ))
    }
}

// ---- one chat message = one CLI run with our tools (MCP) ----

/// A chat message for the person's own Claude Code / Codex: it does its own tool loop over our tools (the app's MCP
/// endpoint for this run, reached with a token that is good for this run only). Its built-in tools are all off; asking
/// for anything else is denied (`approve`), and a tool of ours that sends or spends shows an Approve card instead.
#[derive(Clone)]
pub struct AgentRun {
    pub run: String,
    pub system: String,
    pub prompt: String,
    /// The prompt for a new session (the chat and, for a Continue, the stopped answer, seeded by the server): used when
    /// the engine picked can't resume `resume` (another engine's session), so switching engines keeps the context.
    pub fresh_prompt: String,
    /// The chat's session from earlier messages: (engine id, session id).
    pub resume: Option<(String, String)>,
    pub mcp_url: String,
    pub mcp_token: String,
    pub cap: Duration,
    pub choice: String,
}

/// Events out of a run, as the server stores them: {"event": kind, "data": …}; the end is {"done": …},
/// {"stopped": …} or {"error": {"message", "kind", "resets_at"?}}.
pub type Sink = tokio::sync::mpsc::UnboundedSender<Value>;

fn send_event(tx: &Sink, kind: &str, data: Value) {
    let _ = tx.send(json!({ "event": kind, "data": data }));
}

/// What one engine's run came to.
#[derive(Debug)]
enum Outcome {
    Done {
        text: String,
    },
    Stopped {
        text: String,
    },
    Failed {
        message: String,
        kind: &'static str,
        resets_at: Option<i64>,
    },
}

/// A plan-limit reset time in the person's words ("3:45 PM").
fn reset_words(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%-I:%M %p")
                .to_string()
        })
        .unwrap_or_default()
}

/// A plan limit in what a CLI said, with when it resets if it says: `(epoch, words)`. Claude Code's wordings:
/// "Claude AI usage limit reached|1767225600", "You've hit your limit · resets 3pm (America/New_York)",
/// "5-hour limit reached ∙ resets 5pm"; Codex: "You've hit your usage limit … try again at 3:05 PM".
pub fn limit_in(said: &str) -> Option<(Option<i64>, Option<String>)> {
    static EPOCH: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)limit reached\|(\d{9,11})"));
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)(?:resets?|try again)\s+(?:at\s+)?(\d{1,2}(?::\d{2})?\s*(?:am|pm)?)(\s*\([A-Za-z_/+-]+\))?",
        )
    });
    let s = said.to_lowercase();
    let limit = [
        "usage limit",
        "limit reached",
        "hit your limit",
        "hit your usage limit",
        "rate limit",
        "rate_limit",
        "quota",
        "too many requests",
    ]
    .iter()
    .any(|w| s.contains(w));
    if !limit {
        return None;
    }
    if let Some(c) = EPOCH.captures(said) {
        return Some((c[1].parse().ok(), None));
    }
    let words = WORDS.captures(said).map(|c| {
        format!(
            "{}{}",
            c[1].trim(),
            c.get(2).map_or("", |m| m.as_str()).trim_end()
        )
    });
    Some((None, words))
}

/// Claude Code saying something about the person's own Claude usage: `extra_usage` ("Third-party apps now
/// draw from your extra usage", out of credits) or `limit` (the plan's limit). The same wordings as the server's
/// `claude_usage::notice`; specific on purpose, so an answer that only mentions "usage" never shows the card.
pub fn usage_notice(said: &str) -> Option<&'static str> {
    const EXTRA: &[&str] = &[
        "draw from your extra usage",
        "draws from your extra usage",
        "drawing from your extra usage",
        "using your extra usage",
        "out of extra usage",
        "extra usage limit",
        "extra usage is off",
        "extra usage is not enabled",
        "turn on extra usage",
        "credit balance is too low",
        "out of usage credits",
    ];
    const LIMIT: &[&str] = &[
        "claude ai usage limit reached",
        "you've hit your limit",
        "5-hour limit reached",
        "weekly limit reached",
    ];
    let s = said.to_lowercase().replace('\u{2019}', "'");
    if EXTRA.iter().any(|w| s.contains(w)) {
        Some("extra_usage")
    } else if LIMIT.iter().any(|w| s.contains(w)) {
        Some("limit")
    } else {
        None
    }
}

/// The limit in the person's words: whose plan, and when it resets when the CLI said.
fn limit_message(name: &str, epoch: Option<i64>, words: Option<&str>) -> String {
    let plan = match name {
        "Claude Code" => "Your Claude plan limit is reached".to_owned(),
        "Codex" => "Your ChatGPT plan limit for Codex is reached".to_owned(),
        n => format!("{n} hit its plan limit"),
    };
    match (epoch.map(reset_words).filter(|w| !w.is_empty()), words) {
        (Some(t), _) => format!("{plan}; it resets at {t}"),
        (None, Some(w)) if !w.is_empty() => format!("{plan}; it resets at {w}"),
        _ => plan,
    }
}

/// Claude Code's api_retry error names → what happens next.
fn retry_kind(error: &str) -> &'static str {
    match error {
        "authentication_failed"
        | "oauth_org_not_allowed"
        | "account_on_hold"
        | "billing_error"
        | "cloud_credential_error" => "account",
        "rate_limit" => "limit",
        "invalid_request" | "model_not_found" | "max_output_tokens" => "invalid",
        _ => "transient",
    }
}

/// The tool calls a Claude Code output line starts, by name (without our server's prefix), each once. A call shows as a
/// step the moment the model starts it,
/// not only when its whole message with the call's input is written; the whole message then doesn't show it again.
pub fn tool_starts(e: &Value, stepped: &mut std::collections::HashSet<String>) -> Vec<String> {
    let name = |b: &Value| {
        b["name"]
            .as_str()
            .unwrap_or("")
            .trim_start_matches("mcp__gtm__")
            .to_owned()
    };
    let blocks: Vec<&Value> = match e["type"].as_str() {
        Some("stream_event")
            if e["event"]["type"] == "content_block_start"
                && e["event"]["content_block"]["type"] == "tool_use" =>
        {
            vec![&e["event"]["content_block"]]
        }
        Some("assistant") => e["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["type"] == "tool_use")
            .collect(),
        _ => vec![],
    };
    blocks
        .into_iter()
        .filter(|b| stepped.insert(b["id"].as_str().map_or_else(|| name(b), str::to_owned)))
        .map(name)
        .collect()
}

/// The only Claude Code built-in tools a chat run gets: its read-only web search and page reading (no shell, no files,
/// no notebooks, no sub-agents).
pub const WEB_TOOLS: &str = "WebSearch,WebFetch";

/// Claude Code without the person's own setup: no settings files (user, project, local:
/// their global CLAUDE.md, a CLAUDE.md in a folder above ours, their plugins, skills and hooks) and no auto-memory. The
/// app gives it the company profile, notes and past chats instead. Their sign-in is untouched (it isn't a setting).
pub const CLAUDE_NO_PERSONAL_SETUP: &str = "--setting-sources=";

/// Claude Code with the person's sign-in and basic environment, none of their own setup (see
/// [`CLAUDE_NO_PERSONAL_SETUP`]), in the app's own folder.
fn claude_command(bin: &Path, dir: &Path) -> tokio::process::Command {
    let mut c = command(bin, dir);
    c.env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1");
    c
}

/// Claude Code's arguments for a chat run, all known before the message (so it can be started ahead and kept warm):
/// built-in tools only web search and page reading; only our MCP server (given on stdin), its tools and the web tools
/// allowed; anything else that would ask permission goes to our `approve`, which says no. The instructions, model,
/// our MCP server and the message come on stdin ([`claude_settings`], [`claude_message`]). The instructions are sent fresh with every message,
/// also when resumed (`--system-prompt-snapshot off`: by default a resumed session reuses its first message's
/// instructions, so a new note, a changed profile or a forgotten note never reached it).
pub fn claude_args(resume: Option<&str>) -> Vec<String> {
    let allowed = format!("mcp__gtm,{WEB_TOOLS}");
    let mut a: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        CLAUDE_NO_PERSONAL_SETUP,
        "--system-prompt-snapshot",
        "off",
        "--tools",
        WEB_TOOLS,
        "--strict-mcp-config",
        "--allowedTools",
        allowed.as_str(),
        "--permission-prompt-tool",
        "mcp__gtm__approve",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    if let Some(id) = resume {
        a.push("--resume".into());
        a.push(id.into());
    }
    a
}

/// What a chat run says to Claude Code on stdin: its instructions, the model, our MCP server for this run (the token
/// only here, never on a command line or in a file), then the person's message. Stdin is closed after it, so it ends
/// with its answer.
#[cfg(test)]
pub fn claude_input(
    model: &str,
    system: &str,
    mcp_url: &str,
    mcp_token: &str,
    prompt: &str,
) -> String {
    claude_settings(model, system, mcp_url, mcp_token).0 + &claude_message(prompt)
}

/// The settings part of `claude_input` (instructions, model, our MCP server), and each request's id and kind: sent
/// first, and the message only once Claude Code has taken them ([`claude_ready`]).
fn claude_settings(
    model: &str,
    system: &str,
    mcp_url: &str,
    mcp_token: &str,
) -> (String, Vec<(String, &'static str)>) {
    let mut lines = vec![];
    let mut ids = vec![];
    let mut ask = |kind: &'static str, mut request: Value| {
        let id = format!("gtm-{}", ids.len() + 1);
        request["subtype"] = json!(kind);
        lines.push(json!({ "type": "control_request", "request_id": id, "request": request }));
        ids.push((id, kind));
    };
    ask("initialize", json!({ "systemPrompt": system }));
    if !model.is_empty() {
        ask("set_model", json!({ "model": model }));
    }
    ask(
        "mcp_set_servers",
        json!({ "servers": { "gtm": {
        "type": "http", "url": mcp_url, "headers": { "Authorization": format!("Bearer {mcp_token}") } } } }),
    );
    (lines.iter().map(|l| format!("{l}\n")).collect(), ids)
}

/// The person's message, the last thing on stdin.
fn claude_message(prompt: &str) -> String {
    format!(
        "{}\n",
        json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": prompt }] } })
    )
}

/// How long Claude Code may take to answer our settings before the message.
const READY_WAIT: Duration = Duration::from_secs(60);

/// What came of sending Claude Code its settings.
enum Ready {
    /// Every one taken; what it said meanwhile that wasn't an answer to them.
    Yes(Vec<String>),
    /// Refused, or no answer: why, and what kind of failure.
    No(String, &'static str),
    Stopped,
}

/// Send the settings and wait until Claude Code has answered each one: the instructions
/// (`initialize`, with the company's context and standing rules) and our MCP server must be taken, or the message is
/// never sent (an answer without them would look like an ordinary one). A refused model is only logged: Claude Code
/// answers on its default model.
async fn claude_ready(
    stdin: &mut tokio::process::ChildStdin,
    lines: &mut OutLines,
    settings: &str,
    ids: &[(String, &'static str)],
    stop: &Stop,
) -> Ready {
    if let Err(e) = stdin.write_all(settings.as_bytes()).await {
        return Ready::No(format!("couldn't be reached ({e})"), "transient");
    }
    let _ = stdin.flush().await;
    let mut want: Vec<(String, &'static str)> = ids.to_vec();
    let mut said = vec![];
    let until = tokio::time::Instant::now() + READY_WAIT;
    while !want.is_empty() {
        let line = tokio::select! {
            l = lines.next_line() => l,
            _ = stop.wait() => return Ready::Stopped,
            _ = tokio::time::sleep_until(until) => {
                return Ready::No(format!("didn't take this chat's settings in {} s", READY_WAIT.as_secs()), "transient");
            }
        };
        let Ok(Some(l)) = line else {
            let early = said.join("\n");
            return Ready::No(early, "ended");
        };
        let e = serde_json::from_str::<Value>(&l).unwrap_or(Value::Null);
        let resp = &e["response"];
        let i = (e["type"] == "control_response")
            .then(|| resp["request_id"].as_str())
            .flatten()
            .and_then(|id| want.iter().position(|(w, _)| w == id));
        let Some(i) = i else {
            said.push(l);
            continue;
        };
        let (_, kind) = want.remove(i);
        let errs = &resp["response"]["errors"];
        let refused = resp["subtype"] == "error" || errs.as_object().is_some_and(|m| !m.is_empty());
        if !refused {
            continue;
        }
        let why = resp["error"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| errs.to_string());
        if kind == "set_model" {
            eprintln!("ai: Claude Code refused the model: {resp}");
            continue;
        }
        let what = if kind == "initialize" {
            "this chat's instructions"
        } else {
            "the app's tools"
        };
        return Ready::No(
            format!("refused {what} ({})", js_slice(&why, 300)),
            "invalid",
        );
    }
    Ready::Yes(said)
}

fn js_slice(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// ---- one Claude Code kept warm ----
//
// Starting Claude Code takes about 0.4 s before it can ask the model. A chat's Claude Code is started ahead and waits
// on its stdin: one for the next new chat (no session) and one for the chat just answered (resuming its session, so the
// next message there doesn't wait). Everything that differs per message (instructions, model, our MCP server and its
// token, the message) goes on stdin, so a warm one is the same as a fresh one. Each is used once; a new one is started
// after a run. Dead or idle (10 min) ones are dropped; all are let go on Quit and after the Mac sleeps. A warm one whose
// app is gone ends by itself (its stdin closes). GTM_WARM=off: none kept.

#[derive(Clone, Debug, PartialEq, Eq)]
struct WarmKey {
    bin: PathBuf,
    dir: PathBuf,
    resume: Option<String>,
    /// The account it's signed in to (`Row::account`): one started under another account is never used.
    account: String,
}

struct Warm {
    key: WarmKey,
    child: tokio::process::Child,
    born: Instant,
}

/// The most kept warm, and for how long one may wait.
const WARM_MAX: usize = 2;
const WARM_IDLE: Duration = Duration::from_secs(10 * 60);

static WARM: LazyLock<Mutex<Vec<Warm>>> = LazyLock::new(Mutex::default);
/// The new-chat one to keep (set by the first Claude Code chat run or the start-up warm-up).
static WARM_NEW_CHAT: LazyLock<Mutex<Option<WarmKey>>> = LazyLock::new(Mutex::default);

fn warm_on() -> bool {
    std::env::var("GTM_WARM").map_or(true, |v| v != "off")
}

/// Stop a warm one and anything it started.
fn end_warm(mut w: Warm) {
    ended(w.child.id());
    #[cfg(unix)]
    if let Some(pid) = w.child.id() {
        signal_group(pid, "KILL");
    }
    let _ = w.child.start_kill();
}

/// The warm Claude Code for this run, if one is alive and fresh.
fn take_warm(key: &WarmKey) -> Option<tokio::process::Child> {
    let mut g = WARM.lock().ok()?;
    let i = g.iter().position(|w| &w.key == key)?;
    let mut w = g.swap_remove(i);
    drop(g);
    if w.born.elapsed() < WARM_IDLE && matches!(w.child.try_wait(), Ok(None)) {
        Some(w.child)
    } else {
        end_warm(w);
        None
    }
}

/// Start one ahead for `key` (replacing an older one for it); the oldest chat one makes room.
fn prewarm(key: WarmKey) {
    if !warm_on() {
        return;
    }
    let mut c = claude_command(&key.bin, &key.dir);
    c.args(claude_args(key.resume.as_deref()));
    let child = match spawn_piped(c) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ai: couldn't start Claude Code ahead: {e}");
            return;
        }
    };
    let Ok(mut g) = WARM.lock() else { return };
    let mut gone: Vec<Warm> = vec![];
    if let Some(i) = g.iter().position(|w| w.key == key) {
        gone.push(g.swap_remove(i));
    }
    while g.len() >= WARM_MAX {
        // The oldest chat (resuming) one first; the new-chat one last.
        let i = g
            .iter()
            .enumerate()
            .min_by_key(|(_, w)| (w.key.resume.is_none(), w.born))
            .map(|(i, _)| i)
            .unwrap_or(0);
        gone.push(g.swap_remove(i));
    }
    g.push(Warm {
        key,
        child,
        born: Instant::now(),
    });
    drop(g);
    gone.into_iter().for_each(end_warm);
}

/// After a sign-in (a new or another account): every warm one goes, and the new-chat one is started again only by the
/// next chat run, under the account that run uses.
pub fn forget_warm() {
    if let Ok(mut k) = WARM_NEW_CHAT.lock() {
        *k = None;
    }
    release_warm();
}

/// Let every warm one go (Quit, sleep).
pub fn release_warm() {
    let all: Vec<Warm> = WARM
        .lock()
        .map(|mut g| g.drain(..).collect())
        .unwrap_or_default();
    all.into_iter().for_each(end_warm);
}

/// Keep the new-chat one: started for `key` (the bin and folder a chat run used) and watched from then on: started
/// again when it is used, dies or is too old; everything let go after the Mac slept (the clock jumped) and the
/// new-chat one started again.
fn keep_new_chat_warm(key: WarmKey) {
    static WATCHING: std::sync::Once = std::sync::Once::new();
    if !warm_on() {
        return;
    }
    if let Ok(mut k) = WARM_NEW_CHAT.lock() {
        *k = Some(key);
    }
    refresh_warm();
    WATCHING.call_once(|| {
        tokio::spawn(async {
            let tick = Duration::from_secs(20);
            let mut wall = std::time::SystemTime::now();
            let mut mono = Instant::now();
            loop {
                tokio::time::sleep(tick).await;
                // Asleep: the wall clock moved on while the process clock didn't.
                let w = wall.elapsed().unwrap_or_default();
                if w > mono.elapsed() + Duration::from_secs(30) {
                    eprintln!("ai: the Mac slept; warm Claude Code let go and started again");
                    release_warm();
                }
                wall = std::time::SystemTime::now();
                mono = Instant::now();
                refresh_warm();
            }
        });
    });
}

/// Drop dead and old warm ones; start the new-chat one when it's missing.
fn refresh_warm() {
    let stale: Vec<Warm> = WARM
        .lock()
        .map(|mut g| {
            let (keep, stale): (Vec<Warm>, Vec<Warm>) =
                g.drain(..).partition(|w| w.born.elapsed() < WARM_IDLE);
            *g = keep;
            g.retain_mut(|w| matches!(w.child.try_wait(), Ok(None)));
            stale
        })
        .unwrap_or_default();
    stale.into_iter().for_each(end_warm);
    let want = WARM_NEW_CHAT.lock().ok().and_then(|k| k.clone());
    if let Some(k) = want {
        let have = WARM.lock().is_ok_and(|g| g.iter().any(|w| w.key == k));
        if !have {
            prewarm(k);
        }
    }
}

impl Bridge {
    /// At start-up: when Claude Code is the chat's AI, start one ahead so even the first message doesn't wait.
    pub async fn warm_up(&self) {
        if !warm_on() {
            return;
        }
        let rows = self.rows_now().await;
        let first = plan(&rows, &read_choice(&self.data), "everyday")
            .into_iter()
            .find(|t| matches!(t.engine, Engine::Claude | Engine::Codex));
        if let Some(t) = first
            && t.engine == Engine::Claude
            && let Some(row) = rows.iter().find(|r| r.engine == Engine::Claude)
            && let Some(bin) = row.bin.clone()
        {
            keep_new_chat_warm(WarmKey {
                bin,
                dir: private_dir(&self.work, "claude"),
                resume: None,
                account: row.account.clone(),
            });
        }
    }
}

/// Stop a Claude Code that never got the message, and everything it started.
async fn end_child(child: &mut tokio::process::Child) {
    ended(child.id());
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        signal_group(pid, "KILL");
    }
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
}

#[allow(clippy::too_many_arguments)]
async fn claude_run(
    bin: &Path,
    account: &str,
    work: &Path,
    r: &AgentRun,
    model: &str,
    stop: Arc<Stop>,
    tx: &Sink,
) -> Outcome {
    use tokio::io::AsyncBufReadExt;
    let dir = private_dir(work, "claude");
    let resume = r
        .resume
        .as_ref()
        .filter(|(e, _)| e == "claude")
        .map(|(_, id)| id.as_str());
    let key = WarmKey {
        bin: bin.to_owned(),
        dir: dir.clone(),
        resume: resume.map(str::to_owned),
        account: account.to_owned(),
    };
    let (settings, ids) = claude_settings(model, &r.system, &r.mcp_url, &r.mcp_token);
    let cold = || {
        let mut c = claude_command(bin, &dir);
        c.args(claude_args(resume));
        spawn_piped(c)
    };
    // A warm one if there is one (its stdin still open: it hasn't died since), else one started now. The settings go
    // first and the message only once each one was taken (`claude_ready`).
    let mut warm = take_warm(&key);
    let was_warm = warm.is_some();
    let (child, lines, said) = loop {
        let from_warm = warm.is_some();
        let mut c = match warm.take() {
            Some(c) => c,
            None => match cold() {
                Ok(c) => c,
                Err(e) => {
                    return Outcome::Failed {
                        message: format!("Claude Code couldn't start: {e}"),
                        kind: "transient",
                        resets_at: None,
                    };
                }
            },
        };
        let (Some(mut stdin), Some(out)) = (c.stdin.take(), c.stdout.take()) else {
            end_child(&mut c).await;
            if from_warm {
                continue;
            }
            return Outcome::Failed {
                message: "Claude Code couldn't start: no pipes".into(),
                kind: "transient",
                resets_at: None,
            };
        };
        let mut lines = tokio::io::BufReader::new(out).lines();
        match claude_ready(&mut stdin, &mut lines, &settings, &ids, &stop).await {
            Ready::Yes(said) => {
                // The message, then stdin closes (so it ends with its answer).
                let sent = stdin.write_all(claude_message(&r.prompt).as_bytes()).await;
                drop(stdin);
                if sent.is_err() {
                    end_child(&mut c).await;
                    return Outcome::Failed {
                        message: "Claude Code ended before it got your message".into(),
                        kind: "transient",
                        resets_at: None,
                    };
                }
                break (c, lines, said);
            }
            Ready::Stopped => {
                end_child(&mut c).await;
                return Outcome::Stopped {
                    text: String::new(),
                };
            }
            // A warm one that died meanwhile: one started now instead.
            Ready::No(_, "ended" | "transient") if from_warm => {
                end_child(&mut c).await;
                continue;
            }
            Ready::No(why, kind) => {
                end_child(&mut c).await;
                // Ended before answering: what it said (stdout, stderr) tells why (signed out, a plan limit).
                let (message, kind) = if kind == "ended" {
                    let mut err = String::new();
                    if let Some(mut e) = c.stderr.take() {
                        let _ = tokio::time::timeout(
                            Duration::from_secs(2),
                            e.read_to_string(&mut err),
                        )
                        .await;
                    }
                    let said = format!("{err}\n{why}");
                    if let Some(u) = usage_notice(&said) {
                        send_event(tx, "notice", json!({ "usage": u }));
                    }
                    if let Some((resets, words)) = limit_in(&said) {
                        (
                            limit_message("Claude Code", resets, words.as_deref()),
                            "limit",
                        )
                    } else {
                        let (m, signin) = failure("Claude Code", &said, None);
                        (
                            format!("{m} Your message wasn't sent."),
                            if signin { "account" } else { "transient" },
                        )
                    }
                } else {
                    (
                        format!("Claude Code {why}, so your message wasn't sent. Try again."),
                        kind,
                    )
                };
                // No warm one is started off this run (no session to carry on); the new-chat one is kept.
                keep_new_chat_warm(WarmKey {
                    resume: None,
                    ..key
                });
                return Outcome::Failed {
                    message,
                    kind,
                    resets_at: None,
                };
            }
        }
    };
    eprintln!(
        "ai: Claude Code chat run ({})",
        if was_warm { "warm" } else { "started now" }
    );
    let o = Live {
        cap: r.cap,
        silence: Duration::from_secs(180),
        stop: Some(stop),
    };
    let mut text = String::new();
    // Where each of its messages began in `text`.
    let mut begins: Vec<usize> = vec![];
    let mut result: Option<Value> = None;
    let mut retry_err: Option<(String, Option<i64>)> = None;
    let mut session: Option<String> = None;
    // Tool calls already shown as a step (at their block's start), so the whole message doesn't show them again.
    let mut stepped: std::collections::HashSet<String> = std::collections::HashSet::new();
    // The person's own Claude account said something about its usage (extra usage, credits, its limit): said once, so
    // the chat shows its plain card under the answer. Tool results (what a page or tool said) don't count.
    let mut noticed = false;
    let ran = watch_from(child, Some(lines), said, b"", &o, |l| {
        let parsed = serde_json::from_str::<Value>(l).ok();
        if !noticed
            && parsed.as_ref().is_none_or(|e| e["type"] != "user")
            && let Some(u) = usage_notice(l)
        {
            noticed = true;
            send_event(tx, "notice", json!({ "usage": u }));
        }
        let Some(e) = parsed else { return Line::Go };
        for name in tool_starts(&e, &mut stepped) {
            send_event(tx, "tool", json!({ "name": name, "state": "start" }));
        }
        match (e["type"].as_str().unwrap_or(""), e["subtype"].as_str().unwrap_or("")) {
            ("system", "init") => {
                if let Some(id) = e["session_id"].as_str() {
                    session = Some(id.to_owned());
                    send_event(tx, "session", json!({ "engine": "claude", "id": id }));
                }
            }
            ("system", "api_retry") => {
                let ms = e["retry_delay_ms"].as_u64().unwrap_or(0);
                let err = e["error"].as_str().unwrap_or("unknown").to_owned();
                let resets = e.pointer("/usage_limit/resets_at").and_then(Value::as_i64);
                send_event(tx, "retry", json!({ "in_s": ms.div_ceil(1000), "attempt": e["attempt"], "max": e["max_retries"], "why": err }));
                retry_err = Some((err, resets));
                return Line::Wait(Duration::from_millis(ms) + Duration::from_secs(30));
            }
            ("stream_event", _) => {
                let ev = &e["event"];

                // A new message after a tool call: its words start a new paragraph on screen (the line said
                // before the tools isn't run into the answer).
                if ev["type"] == "message_start" && !text.is_empty() && !text.ends_with("\n\n") {
                    text.push_str("\n\n");
                    send_event(tx, "text", json!({ "t": "\n\n" }));
                }
                if ev["type"] == "message_start" {
                    begins.push(text.len());
                }
                if ev["type"] == "content_block_delta" && ev["delta"]["type"] == "text_delta"
                    && let Some(t) = ev["delta"]["text"].as_str()
                {
                    text.push_str(t);
                    send_event(tx, "text", json!({ "t": t }));
                }
            }
            ("user", _) => {
                for b in e["message"]["content"].as_array().into_iter().flatten() {
                    if b["type"] == "tool_result" {
                        send_event(tx, "tool", json!({ "state": "done", "error": b["is_error"] == true }));
                    }
                }
            }
            ("result", _) => {
                if let Some(id) = e["session_id"].as_str() {
                    session = Some(id.to_owned());
                    send_event(tx, "session", json!({ "engine": "claude", "id": id }));
                }
                result = Some(e);
            }
            _ => {}
        }
        Line::Go
    })
    .await;
    // Ready for the next message: this chat's session, and a new chat's.
    if let Some(id) = session.filter(|_| result.is_some()) {
        prewarm(WarmKey {
            resume: Some(id),
            ..key.clone()
        });
    }
    keep_new_chat_warm(WarmKey {
        resume: None,
        ..key
    });
    let ran = match ran {
        Ok(r) => r,
        Err(e) => {
            return Outcome::Failed {
                message: format!("Claude Code couldn't start: {e}"),
                kind: "transient",
                resets_at: None,
            };
        }
    };
    // Said on stderr, or split across the answer's pieces: read once more at the end.
    if !noticed && let Some(u) = usage_notice(&format!("{}\n{text}", ran.err)) {
        send_event(tx, "notice", json!({ "usage": u }));
    }
    let before = passages(&text, &begins);
    match claude_outcome(&ran, result.as_ref(), retry_err, text) {
        Outcome::Done { text } => Outcome::Done {
            text: whole_answer(&before, &text),
        },
        o => o,
    }
}

/// What it wrote before its last message, one piece per message.
fn passages(text: &str, begins: &[usize]) -> Vec<String> {
    begins
        .windows(2)
        .map(|w| text[w[0]..w[1]].trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// The whole answer. Claude Code's result is only its last message: when it writes the answer and then uses a tool
/// ("Saved it."), the answer itself is in an earlier one. A short line before a tool ("I'm checking…") is a note, as
/// the chat shows it (ask.ts `isNote`), and stays out.
fn whole_answer(before: &[String], last: &str) -> String {
    before
        .iter()
        .map(String::as_str)
        .filter(|p| (p.chars().count() > 280 || p.contains('\n')) && !last.contains(*p))
        .chain(std::iter::once(last))
        .filter(|p| !p.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Claude Code's end: `is_error` is checked even when the subtype says success.
fn claude_outcome(
    ran: &Ran,
    result: Option<&Value>,
    retry_err: Option<(String, Option<i64>)>,
    streamed: String,
) -> Outcome {
    match ran.ended {
        Ended::Stopped => {
            let t = result
                .and_then(|r| r["result"].as_str())
                .filter(|t| !t.is_empty())
                .map_or(streamed, str::to_owned);
            return Outcome::Stopped { text: t };
        }
        Ended::Silent => {
            return Outcome::Failed {
                message: "Claude Code said nothing for 3 minutes, so it was stopped".into(),
                kind: "transient",
                resets_at: None,
            };
        }
        Ended::Capped => {
            return Outcome::Failed {
                message: "Claude Code took longer than this answer may take, so it was stopped"
                    .into(),
                kind: "invalid",
                resets_at: None,
            };
        }
        _ => {}
    }
    if let Some(r) = result
        && r["is_error"] != true
        && r["subtype"] == "success"
    {
        return Outcome::Done {
            text: r["result"].as_str().unwrap_or_default().to_owned(),
        };
    }
    let said = result
        .map(|r| {
            r["result"]
                .as_str()
                .map_or_else(|| r.to_string(), str::to_owned)
        })
        .unwrap_or_default();
    if let Some((err, resets)) = retry_err {
        let kind = retry_kind(&err);
        // The reset time: the retry notice's, else the one in what it said at the end.
        let (resets, words) = match (resets, limit_in(&said)) {
            (Some(t), _) => (Some(t), None),
            (None, Some((t, w))) => (t, w),
            (None, None) => (None, None),
        };
        let message = match kind {
            "limit" => limit_message("Claude Code", resets, words.as_deref()),
            "account" => "Claude Code needs you to sign in again".into(),
            _ => failure("Claude Code", &format!("{}\n{said}", ran.err), ran.code).0,
        };
        return Outcome::Failed {
            message,
            kind,
            resets_at: resets,
        };
    }
    if let Some((resets, words)) = limit_in(&format!("{}\n{said}", ran.err)) {
        return Outcome::Failed {
            message: limit_message("Claude Code", resets, words.as_deref()),
            kind: "limit",
            resets_at: resets,
        };
    }
    let (message, signin) = failure("Claude Code", &format!("{}\n{said}", ran.err), ran.code);
    let kind = if signin {
        "account"
    } else if message.contains("limit") {
        "limit"
    } else if result.is_none() || message.contains("couldn't reach") {
        "transient"
    } else {
        "invalid"
    };
    Outcome::Failed {
        message,
        kind,
        resets_at: None,
    }
}

/// Codex's own tools a chat run turns off (checked with the real codex 0.166: with these off and the person's own
/// config not loaded, it has no shell, can't read files, can't write (read-only sandbox), sees none of their MCP servers
/// or plugins, and keeps its web search and our tools).
pub const CODEX_OFF: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "shell_snapshot",
    "apps",
    "plugins",
    "remote_plugin",
    "browser_use",
    "browser_use_external",
    "in_app_browser",
    "computer_use",
    "image_generation",
    "view_image",
    "multi_agent",
    "multi_agent_v2",
    "hooks",
    "skill_mcp_dependency_install",
    "tool_suggest",
    "sleep_tool",
    // Codex's own memory of past chats: the app gives it the notes and past chats.
    "memories",
];

/// What Codex reads each turn: the current instructions and context (notes, recall, company) every time, also when the
/// session is resumed, so a new note, a recalled fact or a forgotten one reaches it; then the person's words.
pub fn codex_prompt(system: &str, prompt: &str, resumed: bool) -> String {
    match (system.is_empty(), resumed) {
        (true, _) => prompt.to_owned(),
        (false, false) => format!("{system}\n\n---\n\n{prompt}"),
        (false, true) => format!(
            "Your instructions and what you know now (they replace any given earlier in this conversation; anything \
             not in them, such as a note the person asked to forget, no longer holds):\n\n{system}\n\n---\n\n{prompt}"
        ),
    }
}

/// Codex said the session it was asked to resume doesn't exist.
pub fn codex_session_gone(said: &str) -> bool {
    let s = said.to_lowercase();
    s.contains("no rollout found") || s.contains("thread/resume failed")
}

/// Codex's arguments for a chat run: read-only sandbox, never asks, the person's own config (their MCP servers,
/// plugins, rules) not loaded, its shell / file / agent tools off (CODEX_OFF), its own web search on, and only our MCP
/// server (token from the environment). Our tools are called without Codex's own approval (it would be "never" =
/// refused): the ones that send or spend show our Approve card instead.
pub fn codex_args(mcp_url: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "exec",
        "--json",
        "--skip-git-repo-check",
        "--ignore-user-config",
        "--ignore-rules",
        "-s",
        "read-only",
        "-c",
        "approval_policy=\"never\"",
        // Its own web search (read-only), like Claude Code's WebSearch / WebFetch.
        "-c",
        "web_search=\"live\"",
        // No AGENTS.md from a folder above ours (the person's own project instructions).
        "-c",
        "project_doc_max_bytes=0",
        "-c",
        "mcp_servers.gtm.bearer_token_env_var=\"GTM_MCP_TOKEN\"",
        "-c",
        "mcp_servers.gtm.default_tools_approval_mode=\"approve\"",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    for f in CODEX_OFF {
        a.push("-c".into());
        a.push(format!("features.{f}=false"));
    }
    a.push("-c".into());
    a.push(format!("mcp_servers.gtm.url={}", Value::from(mcp_url)));
    a
}

async fn codex_run(
    bin: &Path,
    work: &Path,
    r: &AgentRun,
    model: &str,
    stop: Arc<Stop>,
    tx: &Sink,
) -> Outcome {
    let dir = private_dir(work, "codex");
    let mut c = command(bin, &dir);
    c.env("GTM_MCP_TOKEN", &r.mcp_token);
    c.args(codex_args(&r.mcp_url));
    if !model.is_empty() {
        c.args(["-m", model]);
    }
    let resume = r
        .resume
        .as_ref()
        .filter(|(e, _)| e == "codex")
        .map(|(_, id)| id.clone());
    if let Some(id) = &resume {
        c.args(["resume", id]);
    }
    let prompt = codex_prompt(&r.system, &r.prompt, resume.is_some());
    c.arg("-");
    let o = Live {
        cap: r.cap,
        silence: Duration::from_secs(180),
        stop: Some(stop),
    };
    let mut last = String::new();
    let mut failed: Option<String> = None;
    let mut completed = false;
    let ran = run_live(c, prompt.as_bytes(), &o, |l| {
        let Ok(e) = serde_json::from_str::<Value>(l) else {
            return Line::Go;
        };
        let item = &e["item"];
        match e["type"].as_str().unwrap_or("") {
            "thread.started" => {
                if let Some(id) = e["thread_id"].as_str() {
                    send_event(tx, "session", json!({ "engine": "codex", "id": id }));
                }
            }
            "item.started" if item["type"] == "mcp_tool_call" => {
                send_event(
                    tx,
                    "tool",
                    json!({ "name": item["tool"], "state": "start" }),
                );
            }
            "item.completed" if item["type"] == "mcp_tool_call" => {
                send_event(
                    tx,
                    "tool",
                    json!({ "state": "done", "error": item["status"] == "failed" }),
                );
            }
            "item.completed" if item["type"] == "agent_message" => {
                // What was shown while it worked stays when it ends: every message, not only the last.
                let t = item["text"].as_str().unwrap_or("");
                if !last.is_empty() {
                    send_event(tx, "text", json!({ "t": "\n\n" }));
                    last.push_str("\n\n");
                }
                send_event(tx, "text", json!({ "t": t }));
                last.push_str(t);
            }
            "turn.completed" => completed = true,
            "turn.failed" => {
                failed = Some(
                    e.pointer("/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or("it stopped")
                        .to_owned(),
                )
            }
            "error" => failed = Some(e["message"].as_str().unwrap_or("it stopped").to_owned()),
            _ => {}
        }
        Line::Go
    })
    .await;
    let ran = match ran {
        Ok(r) => r,
        Err(e) => {
            return Outcome::Failed {
                message: format!("Codex couldn't start: {e}"),
                kind: "transient",
                resets_at: None,
            };
        }
    };
    match ran.ended {
        Ended::Stopped => return Outcome::Stopped { text: last },
        Ended::Silent => {
            return Outcome::Failed {
                message: "Codex said nothing for 3 minutes, so it was stopped".into(),
                kind: "transient",
                resets_at: None,
            };
        }
        Ended::Capped => {
            return Outcome::Failed {
                message: "Codex took longer than this answer may take, so it was stopped".into(),
                kind: "invalid",
                resets_at: None,
            };
        }
        _ => {}
    }
    if completed && failed.is_none() && ran.code == Some(0) {
        return Outcome::Done { text: last };
    }
    let said = format!("{}\n{}\n{}", failed.unwrap_or_default(), ran.err, ran.out);
    // The session to resume is gone (another Mac, cleared): the app starts a new one seeded from its own record.
    // Real codex 0.166: "thread/resume failed: no rollout found for thread id …".
    if resume.is_some() && codex_session_gone(&said) {
        return Outcome::Failed {
            message: "Codex couldn't find that conversation".into(),
            kind: "invalid",
            resets_at: None,
        };
    }
    if let Some((resets, words)) = limit_in(&said) {
        return Outcome::Failed {
            message: limit_message("Codex", resets, words.as_deref()),
            kind: "limit",
            resets_at: resets,
        };
    }
    let (message, signin) = failure("Codex", &said, ran.code);
    let kind = if signin {
        "account"
    } else if message.contains("limit") {
        "limit"
    } else if message.contains("couldn't reach") || !completed {
        "transient"
    } else {
        "invalid"
    };
    Outcome::Failed {
        message,
        kind,
        resets_at: None,
    }
}

/// Stops for the runs going now, by run id (the Stop button reaches them here).
static AGENT_RUNS: LazyLock<Mutex<std::collections::HashMap<String, Arc<Stop>>>> =
    LazyLock::new(Mutex::default);

/// Stop a run (true when it was going here).
pub fn stop_run(run: &str) -> bool {
    let s = AGENT_RUNS.lock().ok().and_then(|m| m.get(run).cloned());
    if let Some(s) = &s {
        s.ask();
    }
    s.is_some()
}

impl Bridge {
    /// One chat message: Claude Code or Codex (the pick first, Auto's order after), on the chat's own slots. Another
    /// engine is tried only when the first couldn't start (signed out, its limit) before saying anything. Ends with
    /// {"done"}, {"stopped"} or {"error"}; {"error": {"kind": "fallback"}} when neither CLI is ready (the server then
    /// answers the older way, one step at a time).
    pub async fn agent(&self, r: AgentRun, tx: Sink) {
        let stop = Arc::new(Stop::default());
        if let Ok(mut m) = AGENT_RUNS.lock() {
            m.insert(r.run.clone(), stop.clone());
        }
        let out = self.agent_inner(&r, stop, &tx).await;
        if let Ok(mut m) = AGENT_RUNS.lock() {
            m.remove(&r.run);
        }
        let _ = tx.send(out);
    }

    async fn agent_inner(&self, r: &AgentRun, stop: Arc<Stop>, tx: &Sink) -> Value {
        let rows = self.rows_for_ask().await;
        let only = std::env::var("GTM_DESKTOP_AI_ENGINE").unwrap_or_default();
        let tries: Vec<Try> = chat_plan(&rows, &r.choice)
            .into_iter()
            .filter(|t| matches!(t.engine, Engine::Claude | Engine::Codex))
            .filter(|t| only.is_empty() || t.engine.id() == only)
            .take(2)
            .collect();
        if tries.is_empty() {
            return json!({ "error": { "message": "No Claude Code or Codex ready", "kind": "fallback" } });
        }
        send_event(tx, "status", json!({ "state": "waiting" }));
        let _slot = self.chat_gate.acquire().await;
        let mut misses: Vec<String> = vec![];
        let mut last_fail = json!(null);
        for t in tries {
            let Some(bin) = rows
                .iter()
                .find(|x| x.engine == t.engine)
                .and_then(|x| x.bin.clone())
            else {
                continue;
            };
            send_event(tx, "status", json!({ "state": "running", "by": t.by() }));
            let started = Instant::now();
            let r = &for_engine(r, t.engine.id());
            let out = match t.engine {
                Engine::Claude => {
                    let account = rows
                        .iter()
                        .find(|x| x.engine == Engine::Claude)
                        .map(|x| x.account.clone())
                        .unwrap_or_default();
                    claude_run(&bin, &account, &self.work, r, &t.model, stop.clone(), tx).await
                }
                _ => codex_run(&bin, &self.work, r, &t.model, stop.clone(), tx).await,
            };
            let by = t.by();
            match out {
                Outcome::Done { text } => {
                    eprintln!(
                        "ai: {by} answered a chat run in {} ms",
                        started.elapsed().as_millis()
                    );
                    let note = if misses.is_empty() {
                        String::new()
                    } else {
                        format!("{}, so {} answered.", misses.join("; "), t.engine_name)
                    };
                    return json!({ "done": { "text": text, "by": by, "note": note } });
                }
                Outcome::Stopped { text } => {
                    return json!({ "stopped": { "text": text, "by": by } });
                }
                Outcome::Failed {
                    message,
                    kind,
                    resets_at,
                } => {
                    eprintln!("ai: {message}");
                    last_fail = json!({ "error": { "message": message, "kind": kind, "resets_at": resets_at } });
                    // Only a CLI that couldn't answer at all hands over to the next; so does a picked model this
                    // account can't use.
                    let refused = model_refused(&message);
                    if !(refused || matches!(kind, "account" | "limit")) || stop.asked() {
                        return last_fail;
                    }
                    misses.push(if refused {
                        format!("Your Claude plan doesn't have {}", t.model_name)
                    } else {
                        message
                    });
                }
            }
        }
        if let Ok(mut g) = self.rows.lock() {
            *g = None;
        }
        last_fail
    }
}

/// The run as `engine` gets it: another engine's session can't be resumed there, so it starts a new session from the
/// server's seed (the conversation, the stopped answer) instead of "carry on" with nothing behind it.
pub fn for_engine(r: &AgentRun, engine: &str) -> AgentRun {
    match &r.resume {
        Some((e, _)) if e != engine => AgentRun {
            resume: None,
            prompt: if r.fresh_prompt.is_empty() {
                r.prompt.clone()
            } else {
                r.fresh_prompt.clone()
            },
            ..r.clone()
        },
        _ => r.clone(),
    }
}

/// POST /v1/runs: a chat run, answered as a stream of `data:` lines (a comment every 15 s keeps it open).
async fn agent_run(State(b): State<Bridge>, Json(body): Json<Value>) -> axum::response::Response {
    let s = |k: &str| body[k].as_str().unwrap_or("").to_owned();
    let resume = body["resume"]["engine"]
        .as_str()
        .zip(body["resume"]["id"].as_str())
        .map(|(e, i)| (e.to_owned(), i.to_owned()));
    let cap = body["cap_secs"]
        .as_u64()
        .unwrap_or(60 * 60)
        .clamp(30, LONGEST.as_secs());
    let r = AgentRun {
        run: s("run"),
        system: s("system"),
        prompt: s("prompt"),
        fresh_prompt: s("fresh_prompt"),
        resume,
        mcp_url: s("mcp_url"),
        mcp_token: s("mcp_token"),
        cap: Duration::from_secs(cap),
        choice: read_choice(&b.data),
    };
    if r.run.is_empty() || r.mcp_url.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "run and mcp_url are needed" } })),
        )
            .into_response();
    }
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let run_id = r.run.clone();
    let watch = tx.clone();
    tokio::spawn(async move {
        b.agent(r, tx).await;
    });
    // The server went away (it stopped the run, or quit): stop the CLI too.
    tokio::spawn(async move {
        watch.closed().await;
        stop_run(&run_id);
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        tokio::select! {
            v = rx.recv() => v.map(|v| (Ok::<_, std::convert::Infallible>(format!("data: {v}\n\n")), rx)),
            _ = tokio::time::sleep(Duration::from_secs(15)) => Some((Ok(": still here\n\n".to_owned()), rx)),
        }
    });
    (
        [
            ("content-type", "text/event-stream"),
            ("cache-control", "no-store"),
        ],
        axum::body::Body::from_stream(stream),
    )
        .into_response()
}

/// POST /v1/runs/{id}/stop: the Stop button.
async fn agent_stop(axum::extract::Path(id): axum::extract::Path<String>) -> Json<Value> {
    Json(json!({ "stopped": stop_run(&id) }))
}

async fn completions(
    State(b): State<Bridge>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> axum::response::Response {
    // Who the app asks for: an ask on a paid key is counted for that company and job.
    let said = |k: &str| {
        headers
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let (company, job) = (
        said(gtm_ai::metered::COMPANY_HEADER),
        said(gtm_ai::metered::JOB_HEADER),
    );
    let fast = body["model"].as_str().is_some_and(|m| m.ends_with("fast"));
    let a = flatten(&body, fast);
    // The kind of job: AI_MODEL_FAST's asks are quick; the rest go by the person's words.
    let kind = if fast {
        "quick"
    } else {
        job_kind(&a.last_user)
    };
    let choice = read_choice(&b.data);
    let answer = gtm_ai::metered::for_company(company, b.answer(&a, &body, &choice, kind));
    let answer = match job {
        Some(j) => gtm_engine::ledger::for_job(&j, answer).await,
        None => answer.await,
    };
    match answer {
        Ok((ans, note)) => {
            let calls = !ans.tool_calls.is_empty();
            let mut msg = json!({ "role": "assistant", "content": ans.text });
            if calls {
                msg["tool_calls"] = json!(ans.tool_calls);
            }
            let finish = if calls { "tool_calls" } else { "stop" };
            if body["stream"] == true {
                let chunk = json!({ "object": "chat.completion.chunk", "model": ans.by, "choices": [{ "index": 0, "delta": { "content": msg["content"] }, "finish_reason": finish }] });
                let sse = format!("data: {chunk}\n\ndata: [DONE]\n\n");
                return ([("content-type", "text/event-stream")], sse).into_response();
            }
            Json(json!({ "id": format!("desktop-{}", rand_u64()), "object": "chat.completion", "model": ans.by, "note": note, "choices": [{ "index": 0, "message": msg, "finish_reason": finish }] })).into_response()
        }
        // 401 when signing in would fix it, so the app puts the work on hold instead of failing it.
        Err((m, signin)) => {
            let code = if signin {
                StatusCode::UNAUTHORIZED
            } else {
                StatusCode::BAD_REQUEST
            };
            (code, Json(json!({ "error": { "message": m } }))).into_response()
        }
    }
}

async fn models(State(b): State<Bridge>) -> Json<Value> {
    let rows = b.rows(false).await;
    let list: Vec<Value> = rows
        .iter()
        .filter(|r| r.ready())
        .flat_map(|r| {
            r.models
                .iter()
                .map(|m| json!({ "id": format!("{}:{}", r.engine.id(), m.id), "object": "model", "name": format!("{} · {}", r.name, m.name) }))
        })
        .collect();
    // The model everyday work would be billed for per token (a pasted key); null when a signed-in AI answers.
    let only = std::env::var("GTM_DESKTOP_AI_ENGINE").unwrap_or_default();
    let billed = plan(&rows, &read_choice(&b.data), "everyday")
        .into_iter()
        .find(|t| only.is_empty() || t.engine.id() == only)
        .filter(|t| t.engine == Engine::OpenRouter)
        .map(|t| t.model);
    Json(json!({ "object": "list", "data": list, "billed_model": billed }))
}

/// Every route (and any path not routed) needs this launch's key: another program on this computer can't use the
/// person's AI or read which AIs and models they have.
async fn key_required(
    State(b): State<Bridge>,
    headers: HeaderMap,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let want = format!("Bearer {}", b.token);
    let got = headers
        .get("authorization")
        .map(|v| v.as_bytes())
        .unwrap_or_default();
    // Same time whatever the first wrong byte (the key never leaks out byte by byte).
    let same = got.len() == want.len()
        && got
            .iter()
            .zip(want.as_bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !same {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": { "message": "Not this app's key" } })),
        )
            .into_response();
    }
    next.run(req).await
}

pub fn router(b: Bridge) -> Router {
    Router::new()
        .route("/v1/chat/completions", post(completions))
        .route("/v1/models", get(models))
        .route("/v1/runs", post(agent_run))
        .route("/v1/runs/{id}/stop", post(agent_stop))
        .fallback(|| async { StatusCode::NOT_FOUND })
        .layer(axum::middleware::from_fn_with_state(
            b.clone(),
            key_required,
        ))
        .with_state(b)
}

/// A terminal running the CLI with no arguments, where it signs the person in with its own flow (Antigravity: "Launch
/// the CLI without arguments to sign in"; OpenCode's /connect), as Electron's platform.js openTerminal.
fn open_terminal(bin: &Path) -> Result<(), String> {
    let spawned = if cfg!(target_os = "macos") {
        // The path goes in as an argument, quoted by AppleScript itself, never into the script.
        std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "tell application \"Terminal\" to do script (quoted form of (item 1 of argv))",
                "-e",
                "tell application \"Terminal\" to activate",
                "-e",
                "end run",
            ])
            .arg(bin)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
    } else if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/c", "start", "", "cmd", "/k"])
            .arg(bin)
            .spawn()
    } else {
        std::process::Command::new("x-terminal-emulator")
            .arg("-e")
            .arg(bin)
            .spawn()
    };
    // Reaped when the terminal hand-off ends, so it doesn't linger.
    spawned
        .map(|mut c| {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
        })
        .map_err(|e| e.to_string())
}

/// The maker's own sign-in, as `sign_in`, waiting until it's done (the app's Sign in button waits, then looks again).
/// True when the CLI says it finished. Google's CLI and OpenCode sign in in a terminal: true once it's open.
pub async fn sign_in_wait(e: Engine) -> Result<bool, String> {
    if e.is_key() {
        return Err("Paste the key in Settings › Your AI".into());
    }
    let bin = find(e).ok_or_else(|| format!("{} isn't installed on this computer", e.name()))?;
    sign_in_wait_with(e, &bin).await
}

/// `sign_in_wait` with that CLI.
async fn sign_in_wait_with(e: Engine, bin: &Path) -> Result<bool, String> {
    let args: &[&str] = match e {
        Engine::Claude => &["auth", "login"],
        Engine::Codex => &["login"],
        _ => return open_terminal(bin).map(|_| true),
    };
    let mut c = command(bin, &std::env::temp_dir());
    c.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    match tokio::time::timeout(Duration::from_secs(600), child.wait()).await {
        Ok(Ok(st)) => {
            // Signed in (maybe to another account): no warm Claude Code started under the old one is used.
            if st.success() && e == Engine::Claude {
                forget_warm();
            }
            Ok(st.success())
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => {
            let _ = child.kill().await;
            Ok(false)
        }
    }
}

/// The maker's own sign-in, in the browser (the CLI's own flow and local callback); stopped after 10 minutes.
pub fn sign_in(e: Engine) -> Result<(), String> {
    if e.is_key() {
        return Err("Paste the key in Settings › Your AI".into());
    }
    let bin = find(e).ok_or_else(|| format!("{} isn't installed on this computer", e.name()))?;
    let args: &[&str] = match e {
        Engine::Claude => &["auth", "login"],
        Engine::Codex => &["login"],
        _ => return open_terminal(&bin),
    };
    let mut c = command(&bin, &std::env::temp_dir()).into_std();
    let mut child = c
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(600) {
            if let Ok(Some(st)) = child.try_wait() {
                if st.success() && e == Engine::Claude {
                    forget_warm();
                }
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let _ = child.kill();
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod run_tests {
    //! The CLI watch with a fake CLI (a shell script; no AI, no paid calls): Stop ends the whole process group and keeps
    //! what it said, silence ends it, and Claude Code's end is read right (is_error even on success, plan limit, sign-in).
    use super::*;

    fn sh(script: &str) -> tokio::process::Command {
        let mut c = tokio::process::Command::new("/bin/sh");
        c.arg("-c").arg(script);
        c
    }

    /// Quit only ends the CLIs this app started: a number the system has since given to another program is left alone.
    #[test]
    fn quit_ends_only_our_own_clis() {
        let ps = "  10 1 10 S\n  11 99 11 S+\n  12 1 7 S\n  13 1 13 Z\n  14 1 14 S\nnot a line\n";
        assert_eq!(
            still_ours(&[10, 11, 12, 13], 1, ps),
            [(10, true), (13, false)]
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stop_ends_the_whole_group_and_keeps_the_text() {
        let dir = std::env::temp_dir().join(format!("gtm-stop-{:x}", rand_u64()));
        std::fs::create_dir_all(&dir).unwrap();
        let pidf = dir.join("child.pid");
        // A CLI that starts a helper of its own (like a tool's server), says something, ignores SIGINT, then hangs.
        let script = format!(
            "trap '' INT; sleep 300 & echo $! > {}; echo 'Half an answer'; wait",
            pidf.display()
        );
        let stop = Arc::new(Stop::default());
        let live = Live {
            cap: Duration::from_secs(60),
            silence: Duration::from_secs(60),
            stop: Some(stop.clone()),
        };
        let mut said = String::new();
        let s2 = stop.clone();
        let t0 = std::time::Instant::now();
        let ran = run_live(sh(&script), b"", &live, |l| {
            said.push_str(l);
            s2.ask();
            Line::Go
        })
        .await
        .unwrap();
        assert_eq!(ran.ended, Ended::Stopped);
        assert!(
            said.contains("Half an answer"),
            "what it said before Stop is kept"
        );
        // SIGINT ignored, so SIGTERM ended it after ~5 s (not the 300 s sleep).
        assert!(t0.elapsed() < Duration::from_secs(12));
        let child: u32 = std::fs::read_to_string(&pidf)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let alive = std::process::Command::new("/bin/kill")
            .arg("-0")
            .arg(child.to_string())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "the helper it started is gone too");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn silence_ends_a_run_and_a_retry_notice_is_not_silence() {
        let live = Live {
            cap: Duration::from_secs(30),
            silence: Duration::from_secs(1),
            stop: None,
        };
        let ran = run_live(sh("echo hi; sleep 30"), b"", &live, |_| Line::Go)
            .await
            .unwrap();
        assert_eq!(ran.ended, Ended::Silent);
        // "Retrying in 2 s" stretches the quiet it may keep.
        let ran = run_live(sh("echo retry; sleep 2; echo done"), b"", &live, |l| {
            if l == "retry" {
                Line::Wait(Duration::from_secs(3))
            } else {
                Line::Go
            }
        })
        .await
        .unwrap();
        assert_eq!(ran.ended, Ended::Exited);
        assert!(ran.out.contains("done"));
    }

    /// an answer that starts with a tool shows its step when the model starts the
    /// call (the stream's block start), not seconds later when the whole call is written; once, not again with the
    /// whole message.
    #[test]
    fn a_tool_step_shows_when_the_call_starts() {
        let mut seen = std::collections::HashSet::new();
        let start = json!({ "type": "stream_event", "event": { "type": "content_block_start", "index": 0,
            "content_block": { "type": "tool_use", "id": "toolu_1", "name": "mcp__gtm__search_data", "input": {} } } });
        assert_eq!(tool_starts(&start, &mut seen), vec!["search_data"]);
        let text = json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": "Hi" } } });
        assert!(tool_starts(&text, &mut seen).is_empty());
        let whole = json!({ "type": "assistant", "message": { "content": [
            { "type": "tool_use", "id": "toolu_1", "name": "mcp__gtm__search_data", "input": { "q": 1 } },
            { "type": "tool_use", "id": "toolu_2", "name": "WebSearch", "input": {} } ] } });
        assert_eq!(
            tool_starts(&whole, &mut seen),
            vec!["WebSearch"],
            "a call already shown isn't shown again; one not streamed shows with its message"
        );
    }

    pub(super) fn ran_for_test(ended: Ended) -> Ran {
        ran(ended)
    }

    fn ran(ended: Ended) -> Ran {
        Ran {
            code: Some(0),
            out: String::new(),
            err: String::new(),
            ended,
        }
    }

    #[test]
    fn an_answer_written_before_a_tool_is_kept_and_a_note_is_not() {
        let long = "The plan. ".repeat(40);
        let text = format!("I'm checking your posts.\n\n{long}\n\nSaved it.");
        let second = text.find("The plan").unwrap();
        let third = text.find("Saved").unwrap();
        let p = passages(&text, &[0, second, third]);
        assert_eq!(
            whole_answer(&p, "Saved it."),
            format!("{}\n\nSaved it.", long.trim())
        );
        assert_eq!(whole_answer(&p[..1], "Done."), "Done.");
    }

    #[test]
    fn claude_endings_are_read_right() {
        let ok = claude_outcome(
            &ran(Ended::Exited),
            Some(
                &json!({ "type": "result", "subtype": "success", "is_error": false, "result": "Hello" }),
            ),
            None,
            String::new(),
        );
        assert!(matches!(ok, Outcome::Done { ref text } if text == "Hello"));
        // An error dressed as success is still an error.
        let bad = claude_outcome(
            &ran(Ended::Exited),
            Some(
                &json!({ "type": "result", "subtype": "success", "is_error": true, "result": "Invalid API key · Please run /login" }),
            ),
            None,
            String::new(),
        );
        assert!(
            matches!(
                bad,
                Outcome::Failed {
                    kind: "account",
                    ..
                }
            ),
            "{bad:?}"
        );
        let limit = claude_outcome(
            &ran(Ended::Exited),
            Some(&json!({ "subtype": "error_during_execution", "is_error": true })),
            Some(("rate_limit".into(), Some(1_900_000_000))),
            String::new(),
        );
        assert!(
            matches!(limit, Outcome::Failed { kind: "limit", resets_at: Some(1_900_000_000), ref message } if message.contains("resets at"))
        );
        let signin = claude_outcome(
            &ran(Ended::Exited),
            None,
            Some(("authentication_failed".into(), None)),
            String::new(),
        );
        assert!(
            matches!(signin, Outcome::Failed { kind: "account", ref message, .. } if message.contains("sign in"))
        );
        let stopped = claude_outcome(&ran(Ended::Stopped), None, None, "So far".into());
        assert!(matches!(stopped, Outcome::Stopped { ref text } if text == "So far"));
        assert_eq!(retry_kind("server_error"), "transient");
        assert_eq!(retry_kind("billing_error"), "account");
    }

    /// Codex: read-only, its web search on, and our tools callable (with approval_policy "never", an MCP tool that
    /// needs Codex's approval is refused: the real Codex said "blocked by the app's approval setting").
    #[test]
    fn codex_can_call_our_tools() {
        let a = codex_args("http://127.0.0.1:1/api/b/chat-mcp");
        let has = |x: &str| a.iter().any(|y| y == x);
        assert!(has("read-only") && has("web_search=\"live\""));
        assert!(
            has("mcp_servers.gtm.default_tools_approval_mode=\"approve\""),
            "{a:?}"
        );
        assert!(
            super::cli_args_test::unsafe_codex_args(&a).is_empty(),
            "{a:?}"
        );

        // The person's own MCP servers and plugins never load; shell and file tools are off.
        assert!(has("--ignore-user-config"));
        for f in [
            "shell_tool",
            "unified_exec",
            "apps",
            "plugins",
            "computer_use",
            "browser_use",
        ] {
            assert!(has(&format!("features.{f}=false")), "{f}");
        }
    }

    #[test]
    fn codex_session_gone_is_recognised() {
        assert!(codex_session_gone(
            "Error: thread/resume: thread/resume failed: no rollout found for thread id 0199 (code -32600)"
        ));
        assert!(!codex_session_gone("You've hit your usage limit"));
    }

    /// A Claude session can't be resumed on Codex (a pick, or a fallback after a Claude limit), so
    /// Codex gets the server's seed (the stopped task and partial answer), not "carry on" with nothing behind it; the
    /// engine that owns the session still resumes it.
    #[test]
    fn switching_engines_starts_from_the_seed() {
        let r = AgentRun {
            run: "r".into(),
            system: "s".into(),
            prompt: "Carry on from where you stopped and finish your answer.".into(),
            fresh_prompt:
                "The person's request: plan the Boston event. What you had written so far: Week 1"
                    .into(),
            resume: Some(("claude".into(), "sess-1".into())),
            mcp_url: "u".into(),
            mcp_token: "t".into(),
            cap: Duration::from_secs(30),
            choice: "auto".into(),
        };
        let on_codex = for_engine(&r, "codex");
        assert!(on_codex.resume.is_none());
        assert!(
            on_codex.prompt.contains("plan the Boston event"),
            "{}",
            on_codex.prompt
        );
        let on_claude = for_engine(&r, "claude");
        assert_eq!(on_claude.resume, r.resume);
        assert_eq!(on_claude.prompt, r.prompt);
        let prompt = codex_prompt(
            &on_codex.system,
            &on_codex.prompt,
            on_codex.resume.is_some(),
        );
        assert!(prompt.contains("Week 1"), "{prompt}");
    }

    /// A resumed Codex turn still gets the current notes and recall (the system text), not only the person's words.
    #[test]
    fn resumed_codex_turns_get_current_context() {
        let p = codex_prompt(
            "Standing notes: pause Ireland until March",
            "Plan next week",
            true,
        );
        assert!(
            p.contains("pause Ireland") && p.ends_with("Plan next week"),
            "{p}"
        );
        let p = codex_prompt("ctx", "hi", false);
        assert!(p.starts_with("ctx") && p.ends_with("hi"));
    }

    #[test]
    fn claude_runs_only_our_tools() {
        let a = claude_args(Some("sess-1"));
        let has = |x: &str| a.iter().any(|y| y == x);
        assert!(
            has("--strict-mcp-config") && has("--include-partial-messages") && has("stream-json")
        );
        // The person's own setup never loads; the instructions are sent fresh on every message, also resumed.
        assert!(has("--setting-sources="), "{a:?}");
        let snap = a
            .iter()
            .position(|x| x == "--system-prompt-snapshot")
            .unwrap();
        assert_eq!(a[snap + 1], "off");
        // Nothing per message on the command line (so one can be started ahead): no instructions, model or token.
        assert!(
            !has("--system-prompt") && !has("--model") && !has("--mcp-config"),
            "{a:?}"
        );
        let tools = a.iter().position(|x| x == "--tools").unwrap();
        let mut built_in: Vec<&str> = a[tools + 1].split(',').collect();
        built_in.sort_unstable();
        assert_eq!(
            built_in,
            ["WebFetch", "WebSearch"],
            "only web search and page reading (no shell, no files)"
        );
        let allowed = a.iter().position(|x| x == "--allowedTools").unwrap();
        let allowed: Vec<&str> = a[allowed + 1].split(',').collect();
        assert!(
            allowed
                .iter()
                .all(|t| t.starts_with("mcp__gtm") || ["WebSearch", "WebFetch"].contains(t)),
            "{allowed:?}"
        );
        assert!(
            super::cli_args_test::unsafe_claude_args(&a).is_empty(),
            "{a:?}"
        );
        let resume = a.iter().position(|x| x == "--resume").unwrap();
        assert_eq!(a[resume + 1], "sess-1");
    }

    /// Answer time, before (one CLI start per step: the old JSON-pick loop) and after (one CLI start per message, its
    /// own tool loop), with a fake CLI whose start costs 400 ms and each tool 50 ms: a 3-tool answer.
    #[tokio::test]
    async fn one_start_per_message_is_faster() {
        let live = Live::default();
        let t0 = std::time::Instant::now();
        for _ in 0..4 {
            run_live(sh("sleep 0.4; echo step"), b"", &live, |_| Line::Go)
                .await
                .unwrap();
        }
        let before = t0.elapsed();
        let t1 = std::time::Instant::now();
        run_live(
            sh("sleep 0.4; for i in 1 2 3; do sleep 0.05; echo tool; done; echo answer"),
            b"",
            &live,
            |_| Line::Go,
        )
        .await
        .unwrap();
        let after = t1.elapsed();
        eprintln!("answer time with a fake CLI: before {before:?}, after {after:?}");
        assert!(after * 2 < before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A home folder kept in git: nothing we start in our own folder is told it's in that project (git would go
    /// through every folder in it, and macOS ask about each).
    #[tokio::test]
    async fn a_home_folder_in_git_is_left_alone() {
        let home = std::env::temp_dir().join(format!("gtm-git-home-{}", std::process::id()));
        let ours = home.join("Library/Application Support/app/claude");
        std::fs::create_dir_all(&ours).expect("folder");
        let _ = command(Path::new("/bin/ls"), &ours);
        assert!(
            !ours.join(".git").exists(),
            "an ordinary home: nothing added"
        );
        let git = |dir: &Path, a: &[&str]| {
            let o = std::process::Command::new("/usr/bin/git")
                .current_dir(dir)
                .args(a)
                .output();
            o.ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        };
        if !Path::new("/usr/bin/git").is_file() || git(&home, &["init", "-q"]).is_none() {
            eprintln!("skipped: no git");
            return;
        }
        let top = ["rev-parse", "--show-toplevel"];
        let real = |p: &Path| {
            std::fs::canonicalize(p)
                .expect("path")
                .display()
                .to_string()
        };
        assert_eq!(git(&ours, &top), Some(real(&home)), "it is in the project");
        let _ = command(Path::new("/bin/ls"), &ours);
        assert_eq!(git(&ours, &top), Some(real(&ours)));
        assert_eq!(git(&ours, &["status", "--porcelain"]).as_deref(), Some(""));
        let _ = std::fs::remove_dir_all(&home);
    }

    /// macOS asks the person about each folder a tool looks in, in our name. Ours can't look: refused at once.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn a_tool_we_start_cannot_look_in_personal_folders() {
        let home = std::env::temp_dir().join(format!("gtm-home-{}", std::process::id()));
        for d in PERSONAL.iter().chain(&["Library/Application Support/x"]) {
            std::fs::create_dir_all(home.join(d)).expect("folder");
            std::fs::write(home.join(d).join("a.txt"), "hi").expect("file");
        }
        let home = std::fs::canonicalize(home).expect("home");
        let cat = |d: &str| {
            let mut c = away_from_folders_in(&home, Path::new("/bin/cat"));
            c.arg(home.join(d).join("a.txt"));
            async move { c.output().await.expect("runs").status.success() }
        };
        for d in PERSONAL {
            assert!(!cat(d).await, "{d} could be read");
        }
        assert!(cat("Library/Application Support/x").await, "the rest works");
        // A Mac where the rule can't be applied is noticed.
        let mut broken = tokio::process::Command::new(SANDBOX);
        broken.args(["-p", "(version 1)(no such rule)", "/usr/bin/true"]);
        assert!(!starts(broken) && !starts(tokio::process::Command::new("/no/such/tool")));
        // A CLI kept in Documents, or settings linked there, still starts.
        let own = home.join("Documents/claude");
        assert_eq!(
            away_from_folders_in(&home, &own).as_std().get_program(),
            own.as_os_str()
        );
        std::os::unix::fs::symlink("Documents/dotfiles", home.join(".claude")).expect("link");
        let bin = Path::new("/bin/cat");
        assert_eq!(
            away_from_folders_in(&home, bin).as_std().get_program(),
            bin.as_os_str()
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn flattens_a_tool_conversation() {
        let body = json!({
            "model": "auto",
            "messages": [
                { "role": "system", "content": "You build tables." },
                { "role": "user", "content": "Find 2 tables" },
                { "role": "assistant", "content": "", "tool_calls": [{ "id": "c1", "type": "function", "function": { "name": "tables_list", "arguments": "{\"limit\":2}" } }] },
                { "role": "tool", "tool_call_id": "c1", "content": "[\"A\",\"B\"]" }
            ],
            "tools": [{ "type": "function", "function": { "name": "tables_list", "description": "List tables", "parameters": { "type": "object" } } }]
        });
        let a = flatten(&body, false);
        assert!(a.tools && !a.fast);
        assert!(a.system.starts_with("You build tables.") && a.system.contains("tables_list"));
        assert!(a.prompt.contains("User:\nFind 2 tables"));
        assert!(a.prompt.contains("tables_list {\"limit\":2} (call c1)"));
        assert!(a.prompt.contains("Tool result:\n(call c1) [\"A\",\"B\"]"));
        let ans = shaped(
            &json!({ "text": "", "tool_calls": [{ "name": "tables_list", "arguments_json": "{\"limit\":2}" }] }),
        );
        assert_eq!(ans.tool_calls[0]["function"]["arguments"], "{\"limit\":2}");
    }

    #[test]
    fn one_message_pictures_and_json() {
        let body = json!({ "messages": [{ "role": "user", "content": [{ "type": "text", "text": "What's in it?" }, { "type": "image_url", "image_url": { "url": "data:image/png;base64,AAAA" } }] }], "response_format": { "type": "json_object" } });
        let a = flatten(&body, true);
        assert_eq!(a.prompt, "What's in it?\n[picture 1]");
        assert_eq!(a.images, vec![("image/png".to_owned(), "AAAA".to_owned())]);
        assert!(a.json && a.system.contains("JSON object only"));
        assert_eq!(strip_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
    }

    /// A plan limit says when it resets (the a test run stub prints Claude Code's real line), and what to do is the
    /// screen's; without a reset time it says no time.
    #[test]
    fn plan_limit_says_when_it_resets() {
        let stub = "Claude AI usage limit reached|1767225600";
        let out = claude_outcome(
            &super::run_tests::ran_for_test(Ended::Exited),
            Some(
                &json!({ "type": "result", "subtype": "success", "is_error": true, "result": stub }),
            ),
            None,
            String::new(),
        );
        let want = format!(
            "Your Claude plan limit is reached; it resets at {}",
            reset_words(1_767_225_600)
        );
        assert!(
            matches!(out, Outcome::Failed { kind: "limit", resets_at: Some(1_767_225_600), ref message } if *message == want),
            "{out:?}"
        );
        assert_eq!(
            limit_in("You've hit your limit · resets 3pm (America/New_York)"),
            Some((None, Some("3pm (America/New_York)".into())))
        );
        assert_eq!(
            limit_in("5-hour limit reached ∙ resets 5pm"),
            Some((None, Some("5pm".into())))
        );
        let words = claude_outcome(
            &super::run_tests::ran_for_test(Ended::Exited),
            Some(
                &json!({ "subtype": "success", "is_error": true, "result": "5-hour limit reached ∙ resets 5pm" }),
            ),
            None,
            String::new(),
        );
        assert!(
            matches!(words, Outcome::Failed { kind: "limit", ref message, .. } if message == "Your Claude plan limit is reached; it resets at 5pm"),
            "{words:?}"
        );
        assert_eq!(
            failure(
                "Codex",
                "You've hit your usage limit. Try again at 3:05 PM.",
                Some(1)
            )
            .0,
            "Your ChatGPT plan limit for Codex is reached; it resets at 3:05 PM"
        );
        assert_eq!(limit_in("Not logged in · Please run /login"), None);
    }

    #[test]
    fn failures_in_words() {
        assert_eq!(
            failure("Codex", "Error: You've hit your usage limit", Some(1)).0,
            "Codex hit its limit"
        );
        assert!(failure("Claude Code", "Not logged in · Please run /login", Some(1)).1);
    }

    // ---- engines.js parity: lists, tiers, kinds, Auto and a pick, kept keys and picks (fixtures; no network) ----

    const CODEX_MODELS: &str = r#"{"models":[
      {"slug":"gpt-6.2-sol","display_name":"GPT-6.2-Sol","description":"Fast, go-to model for coding and everyday work.","visibility":"list","priority":3},
      {"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","description":"Our most capable and intuitive model.","visibility":"list","priority":1},
      {"slug":"gpt-reserve","display_name":"GPT-Reserve","description":"Fast and affordable agentic coding model.","visibility":"hide","priority":4},
      {"slug":"gpt-6.2-astra","display_name":"GPT-6.2-Astra","description":"Previous generation model for complex coding and professional work.","visibility":"list","priority":2},
      {"slug":"gpt-6-luna","display_name":"GPT-6-Luna","description":"Fast and affordable model for easier tasks.","visibility":"list","priority":9},
      {"slug":"codex-auto-review","display_name":"Codex Auto Review","description":"Automatic approval review model.","visibility":"list","priority":13}
    ]}"#;

    #[test]
    fn codex_lists_its_own_models() {
        let m = codex_models(CODEX_MODELS);
        let got: Vec<(&str, &str)> = m.iter().map(|m| (m.id.as_str(), m.tier)).collect();
        assert_eq!(
            got,
            vec![
                ("gpt-6.3-astra", "deep"),
                ("gpt-6.2-astra", "deep"),
                ("gpt-6.2-sol", "everyday"),
                ("gpt-6-luna", "quick"),
            ]
        );
        assert_eq!(m[0].name, "GPT-6.3-Astra");
        assert!(codex_models("error: unknown command").is_empty());
    }

    #[test]
    fn google_and_opencode_lists() {
        let a = agy_models(
            "Available models:\n  gemini-3.5-pro-high (default)\n  gemini-3.5-flash-low\n  gemini-3.5-flash\n  gemini-3.5-pro-high\n",
        );
        let got: Vec<(&str, &str, &str)> = a
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str(), m.tier))
            .collect();
        assert_eq!(
            got,
            vec![
                ("gemini-3.5-pro-high", "Gemini 3.5 pro high", "deep"),
                ("gemini-3.5-flash-low", "Gemini 3.5 flash low", "quick"),
                ("gemini-3.5-flash", "Gemini 3.5 flash", "quick"),
            ]
        );
        let o = opencode_models(
            "anthropic/claude-sonnet-5-5\nNot a model line\ndeepseek/deepseek-chat\nopenrouter/qwen/qwen3-max\nanthropic/claude-sonnet-5-5\n",
        );
        let ids: Vec<&str> = o.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["anthropic/claude-sonnet-5-5", "deepseek/deepseek-chat"]
        );
    }

    #[test]
    fn openrouter_offers_the_newest_of_each_family() {
        let data = vec![
            json!({ "id": "anthropic/claude-opus-5", "created": 1 }),
            json!({ "id": "anthropic/claude-opus-5.5", "created": 5 }),
            json!({ "id": "openai/gpt-6.2", "created": 3 }),
            json!({ "id": "openai/gpt-6.2-mini", "created": 9 }),
            json!({ "id": "google/gemini-3.5-flash", "created": 2 }),
            json!({ "id": "someone/else", "created": 9 }),
        ];
        let m = openrouter_pick(&data);
        let got: Vec<(&str, &str, &str)> = m
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str(), m.tier))
            .collect();
        assert_eq!(
            got,
            vec![
                ("anthropic/claude-opus-5.5", "claude-opus-5.5", "deep"),
                ("openai/gpt-6.2", "gpt-6.2", "everyday"),
                ("google/gemini-3.5-flash", "gemini-3.5-flash", "quick"),
            ]
        );
    }

    #[test]
    fn kinds_of_jobs() {
        assert_eq!(job_kind("Write a blog post about our launch"), "deep");
        assert_eq!(job_kind("What is a lookalike audience?"), "quick");
        assert_eq!(job_kind("What is our best channel?"), "everyday");
        assert_eq!(job_kind("how many contacts are in my list"), "quick");
        assert_eq!(job_kind("Tell me about the account Acme"), "everyday");
        assert_eq!(job_kind(&"x".repeat(501)), "deep");
    }

    fn row(e: Engine, ready: bool, models: Vec<Model>) -> Row {
        Row {
            engine: e,
            name: e.name().into(),
            installed: true,
            signed_in: ready,
            line: String::new(),
            version: String::new(),
            models,
            bin: None,
            account: String::new(),
        }
    }

    fn mine() -> Vec<Row> {
        vec![
            row(
                Engine::Claude,
                true,
                vec![
                    model("opus", "Claude Opus", "deep"),
                    model("sonnet", "Claude Sonnet", "everyday"),
                    model("haiku", "Claude Haiku", "quick"),
                ],
            ),
            row(Engine::Codex, true, codex_models(CODEX_MODELS)),
            row(Engine::Gemini, false, vec![model("", "Gemini", "everyday")]),
            row(
                Engine::OpenRouter,
                true,
                vec![model("openai/gpt-6.2", "gpt-6.2", "everyday")],
            ),
        ]
    }

    fn ids(t: &[Try]) -> Vec<String> {
        t.iter()
            .map(|t| format!("{}:{}", t.engine.id(), t.model))
            .collect()
    }

    #[test]
    fn auto_and_a_pick() {
        let r = mine();
        assert_eq!(
            ids(&plan(&r, "auto", "deep")),
            vec![
                "claude:opus",
                "codex:gpt-6.3-astra",
                "openrouter:openai/gpt-6.2"
            ]
        );
        assert_eq!(
            ids(&plan(&r, "auto", "quick")),
            vec![
                "claude:haiku",
                "codex:gpt-6-luna",
                "openrouter:openai/gpt-6.2"
            ]
        );
        // A pick goes first, then Auto's order without it.
        let p = plan(&r, "codex:gpt-6.2-sol", "everyday");
        assert_eq!(
            ids(&p),
            vec![
                "codex:gpt-6.2-sol",
                "claude:sonnet",
                "openrouter:openai/gpt-6.2"
            ]
        );
        assert_eq!(p[0].model_name, "GPT-6.2-Sol");
        // A tool without a model: its model for the job.
        assert_eq!(ids(&plan(&r, "codex:", "quick"))[0], "codex:gpt-6-luna");
        // A pick that isn't ready (signed out): Auto.
        assert_eq!(ids(&plan(&r, "gemini:", "deep"))[0], "claude:opus");
        // A model id with ':' in it stays whole.
        assert_eq!(
            ids(&plan(&r, "openrouter:openai/gpt-6.2:free", "deep"))[0],
            "openrouter:openai/gpt-6.2:free"
        );
    }

    /// A chat is answered by what their own Claude Code answers with.
    #[test]
    fn fable_is_there_to_pick_and_never_picked_by_auto() {
        let ids = |v: &str| {
            claude_models(v)
                .into_iter()
                .map(|m| m.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("2.1.358"), ["opus", "fable", "sonnet", "haiku"]);
        assert_eq!(ids("2.1.257").len(), 4);
        for old in ["2.1.256", "2.0.999", "1.9.300", ""] {
            assert_eq!(ids(old), ["opus", "sonnet", "haiku"], "{old}");
        }
        let r = vec![row(Engine::Claude, true, claude_models("2.1.358"))];
        assert_eq!(plan(&r, "auto", "deep")[0].model, "opus");
        assert_eq!(chat_plan(&r, "auto")[0].model, "");
        // Picked: the chat and the writing use it, with their own default next; small lookups don't.
        let p = chat_plan(&r, "claude:fable");
        assert_eq!(
            (p[0].model.as_str(), p[0].by().as_str()),
            ("fable", "Claude Code · Claude Fable")
        );
        assert_eq!(p[1].model, "", "their own default when it can't be used");
        assert_eq!(plan(&r, "claude:fable", "deep")[0].model, "fable");
        assert_eq!(plan(&r, "claude:fable", "everyday")[0].model, "fable");
        assert_eq!(plan(&r, "claude:fable", "quick")[0].model, "haiku");
        assert!(model_refused(
            "There's an issue with the selected model (x). It may not exist or you may not have access to it."
        ));
        assert!(!model_refused("The model is busy"));
    }

    #[test]
    fn a_chat_never_gets_a_smaller_model_than_their_claude_code() {
        let r = mine();
        let p = chat_plan(&r, "auto");
        assert_eq!(
            (p[0].model.as_str(), p[0].by().as_str()),
            ("", "Claude Code")
        );
        assert_eq!(p[1].model, "gpt-6.3-astra");
        assert_eq!(chat_plan(&r, "claude:")[0].model, "");
        let p = chat_plan(&r, "claude:haiku");
        assert_eq!(
            (p[0].model.as_str(), p[0].by().as_str()),
            ("haiku", "Claude Code · Claude Haiku")
        );
        // Picked Codex, Claude next: on its own default.
        let p = chat_plan(&r, "codex:gpt-6.2-sol");
        assert_eq!(
            (p[0].model.as_str(), p[1].model.as_str()),
            ("gpt-6.2-sol", "")
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gtm-ai-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    #[test]
    fn the_pick_is_kept_on_this_computer() {
        let d = scratch("choice");
        assert_eq!(read_choice(&d), "auto");
        save_choice(&d, "codex:gpt-6.2-sol").expect("saved");
        assert_eq!(read_choice(&d), "codex:gpt-6.2-sol");
        assert!(save_choice(&d, "evil:thing").is_err());
        assert!(save_choice(&d, "claude:a\nb").is_err());
        assert_eq!(read_choice(&d), "codex:gpt-6.2-sol");
        save_choice(&d, "").expect("auto");
        assert_eq!(read_choice(&d), "auto");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Tests never use the keychain (keys.rs): the key goes to the private keys file, comes back, and goes away.
    #[test]
    fn a_pasted_key_is_kept_here() {
        let d = scratch("keys");
        let key = concat!("sk", "-or-v1-0123456789abcdef0123");
        assert!(set_key(&d, "codex", key).is_err());
        assert!(set_key(&d, "openrouter", "short").is_err());
        assert!(set_key(&d, "openrouter", "sk-or with spaces in it 0123456").is_err());
        set_key(&d, "openrouter", &format!("  {key}\n")).expect("kept");
        assert_eq!(key_of(&d, "openrouter").as_deref(), Some(key));
        // Not in the pick's file, and never in a row the page gets.
        save_choice(&d, "openrouter:openai/gpt-6.2").expect("saved");
        assert!(
            !std::fs::read_to_string(d.join("ai-choice.json"))
                .expect("choice")
                .contains(key)
        );
        assert!(
            !row(Engine::OpenRouter, true, vec![])
                .json()
                .to_string()
                .contains(key)
        );
        remove_key(&d, "openrouter");
        assert_eq!(key_of(&d, "openrouter"), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A fake CLI: answers `case` lines by its arguments and writes the arguments it got next to itself.
    #[cfg(unix)]
    fn fake(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let f = dir.join(name);
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\npwd >> \"{}\"\n{body}\n",
            dir.join(format!("{name}.args")).display(),
            dir.join(format!("{name}.args")).display()
        );
        std::fs::write(&f, script).expect("fake");
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        f
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn finds_out_what_each_cli_has() {
        let d = scratch("status");
        let models = CODEX_MODELS.replace('\n', " ");
        let codex = fake(
            &d,
            "codex",
            &format!(
                "case \"$1 $2\" in\n\"--version \") echo 'codex-cli 0.166.0';;\n\"login status\") echo 'Logged in using ChatGPT';;\n\"debug models\") echo '{models}';;\nesac"
            ),
        );
        let r = status_codex(&codex).await;
        assert!(r.installed && r.signed_in && r.version == "0.166.0");
        assert_eq!(r.line, "On your ChatGPT plan");
        assert_eq!(r.models[0].id, "gpt-6.3-astra");
        let agy = fake(
            &d,
            "agy",
            "case \"$1\" in\n--version) echo '1.5.32';;\nusage) echo 'Error: Please sign in to view account usage.' >&2; exit 1;;\nesac",
        );
        let r = status_google(&agy, &d).await;
        assert!(r.installed && !r.signed_in);
        assert_eq!(
            (r.name.as_str(), r.line.as_str()),
            ("Antigravity CLI", "Sign in to use it")
        );
        let agy = fake(
            &d,
            "agy",
            "case \"$1\" in\n--version) echo '1.5.32';;\nusage) echo '{\"quota\":1}';;\nmodels) echo 'gemini-3.5-pro-high\ngemini-3.5-flash';;\nesac",
        );
        let r = status_google(&agy, &d).await;
        assert!(r.signed_in && r.models.len() == 2 && r.models[1].tier == "quick");
        let oc = fake(
            &d,
            "opencode",
            "case \"$1\" in\n--version) echo '1.2.3';;\nmodels) echo 'deepseek/deepseek-chat';;\nesac",
        );
        let r = status_opencode(&oc).await;
        assert!(r.signed_in && r.models[0].id == "deepseek/deepseek-chat" && r.version == "1.2.3");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The menu's pick reaches what the server writes with: the bridge reads the kept pick, runs that engine with that
    /// model (OpenCode here, a fake), and when it can't answer the next one does and the answer says who answered.
    #[cfg(unix)]
    #[tokio::test]
    async fn the_server_writes_with_the_pick() {
        let d = scratch("bridge");
        let bins = d.join("bin");
        std::fs::create_dir_all(&bins).expect("bins");
        let oc = fake(&bins, "opencode", "echo 'Hello from OpenCode'");
        let agy = fake(
            &bins,
            "agy",
            "echo 'Error: Please sign in to continue.' >&2; exit 1",
        );
        let b = Bridge::new("t0ken".into(), d.clone());
        let mut rows = vec![
            row(
                Engine::Gemini,
                true,
                vec![model("gemini-3.5-pro", "Gemini 3.5 pro", "deep")],
            ),
            row(
                Engine::OpenCode,
                true,
                vec![model(
                    "deepseek/deepseek-chat",
                    "deepseek/deepseek-chat",
                    "everyday",
                )],
            ),
        ];
        rows[0].bin = Some(agy);
        rows[1].bin = Some(oc);
        *b.rows.lock().expect("lock") = Some((Instant::now(), rows));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let port = l.local_addr().expect("addr").port();
        tokio::spawn(axum::serve(l, router(b)).into_future());
        // The model list, the asks and any other path need the key (security plan, item 7).
        let http = reqwest::Client::new();
        for (path, key) in [
            ("/v1/models", None),
            ("/v1/models", Some("wrong")),
            ("/v1/other", None),
        ] {
            let mut r = http.get(format!("http://127.0.0.1:{port}{path}"));
            if let Some(k) = key {
                r = r.bearer_auth(k);
            }
            assert_eq!(
                r.send().await.expect("send").status(),
                401,
                "{path} {key:?}"
            );
        }
        let r = http
            .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .json(&json!({ "model": "auto", "messages": [] }))
            .send()
            .await
            .expect("send");
        assert_eq!(r.status(), 401);
        let r = http
            .get(format!("http://127.0.0.1:{port}/v1/models"))
            .bearer_auth("t0ken")
            .send()
            .await
            .expect("send");
        assert_eq!(r.status(), 200);
        let ask = |body: Value| async move {
            reqwest::Client::new()
                .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
                .bearer_auth("t0ken")
                .json(&body)
                .send()
                .await
                .expect("send")
                .json::<Value>()
                .await
                .expect("json")
        };
        save_choice(&d, "opencode:deepseek/deepseek-chat").expect("pick");
        let r = ask(
            json!({ "model": "auto", "messages": [{ "role": "user", "content": "Say hello" }] }),
        )
        .await;
        assert_eq!(r["model"], "OpenCode · deepseek/deepseek-chat");
        assert_eq!(r["choices"][0]["message"]["content"], "Hello from OpenCode");
        let args = std::fs::read_to_string(bins.join("opencode.args")).expect("args");
        assert!(
            args.starts_with("run\n--model\ndeepseek/deepseek-chat\nSay hello\n"),
            "{args}"
        );
        // Its own tools are off, in its private folder.
        let cfg: Value = serde_json::from_str(
            &std::fs::read_to_string(d.join("ai/opencode/opencode.json")).expect("config"),
        )
        .expect("parses");
        assert_eq!(cfg["tools"]["*"], false);
        assert!(args.trim_end().ends_with("/ai/opencode"), "{args}");
        // Auto: a deep job goes to Antigravity first; it's signed out, so OpenCode answers and the answer says so.
        save_choice(&d, "auto").expect("auto");
        let r = ask(json!({ "model": "auto", "messages": [{ "role": "user", "content": "Write a plan for Q1" }] })).await;
        assert_eq!(r["model"], "OpenCode · deepseek/deepseek-chat");
        assert_eq!(
            r["note"],
            "Antigravity CLI needs you to sign in again, so OpenCode answered."
        );
        let args = std::fs::read_to_string(bins.join("agy.args")).expect("agy args");
        assert!(args.starts_with("-p\nWrite a plan for Q1\n--model\ngemini-3.5-pro\n--output-format\njson\n--sandbox\n"), "{args}");
        assert!(d.join("ai/agy/.agents/mcp_config.json").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A chat run starts on the list it has, however old, instead of checking every engine first (~1.3 s on a Mac with
    /// Antigravity): an old list is checked again in the background.
    #[tokio::test]
    async fn a_run_never_waits_for_the_ai_list() {
        let d = std::env::temp_dir().join(format!("gtm-rows-{}", rand_u64()));
        let b = Bridge::new("t0ken".into(), d.clone());
        let old = Instant::now()
            .checked_sub(Duration::from_secs(120))
            .expect("an instant two minutes ago");
        let kept = vec![Row::missing(Engine::Claude, "kept")];
        *b.rows.lock().expect("rows") = Some((old, kept.clone()));
        let t = Instant::now();
        let got = b.rows_now().await;
        assert!(t.elapsed() < Duration::from_millis(50), "{:?}", t.elapsed());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].json(), kept[0].json());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Signed in since the last look: the ask looks once more before it says no AI is ready. One that hangs is not
    /// waited for, and with an AI ready nothing is looked at again.
    #[tokio::test]
    async fn an_ask_looks_again_before_saying_no_ai_is_ready() {
        let d = std::env::temp_dir().join(format!("gtm-again-{}", rand_u64()));
        let b = Bridge::new("t0ken".into(), d.clone());
        let out = Row::missing(Engine::Claude, "signed out");
        let ready = cli_row(Engine::Claude, Path::new("claude"), "2".into(), true, "");
        let keep = |r: &Row| {
            let at = Instant::now()
                .checked_sub(Duration::from_secs(20))
                .expect("20 seconds ago");
            *b.rows.lock().expect("rows") = Some((at, vec![r.clone()]));
        };
        let long = Duration::from_secs(5);

        // However fresh the last look: the sign-in may have come right after it.
        *b.rows.lock().expect("rows") = Some((Instant::now(), vec![out.clone()]));
        let got = b
            .look_again(long, async { Some(vec![ready.clone()]) })
            .await;
        assert!(got[0].ready(), "signed in a moment ago");

        keep(&out);
        let got = b
            .look_again(long, async { Some(vec![ready.clone()]) })
            .await;
        assert!(got[0].ready(), "signed in since");

        let t = Instant::now();
        let got = b
            .look_again(Duration::from_millis(50), std::future::pending())
            .await;
        assert!(!got[0].ready() && t.elapsed() < Duration::from_secs(2));

        keep(&ready);
        let got = b
            .look_again(long, async { panic!("looked again with an AI ready") })
            .await;
        assert!(got[0].ready());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What this computer has (detection only: versions, sign-in status, model lists; no asks):
    /// `cargo test real_list -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn real_list() {
        let d = scratch("real-list");
        for r in rows(&d).await {
            eprintln!("{}", r.json());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The server's own AI client against this bridge and the person's real CLI (their plan, a few short asks):
    /// `cargo test --release real_cli -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn real_cli() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let port = l.local_addr().expect("addr").port();
        let work = std::env::temp_dir().join(format!("gtm-ai-check-{}", std::process::id()));
        let b = Bridge::new("t0ken".into(), work.clone());
        eprintln!(
            "ready: {:?}",
            b.rows(true)
                .await
                .iter()
                .filter(|r| r.ready())
                .map(|r| r.name.clone())
                .collect::<Vec<_>>()
        );
        tokio::spawn(async move { axum::serve(l, router(b)).await });
        let env = [
            ("AI_BASE_URL", format!("http://127.0.0.1:{port}/v1")),
            ("AI_API_KEY", "t0ken".into()),
            ("AI_MODEL", "auto".into()),
            ("AI_MODEL_FAST", "auto-fast".into()),
        ];
        let client = gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k| {
            env.iter().find(|e| e.0 == k).map(|e| e.1.clone())
        }))
        .expect("client");
        let o = gtm_ai::ChatOptions::default();
        let t = Instant::now();
        let text = client
            .complete(
                "Reply with exactly: ready",
                Some("You answer tersely."),
                false,
                &o,
            )
            .await
            .expect("plain");
        eprintln!("plain ({} ms): {text}", t.elapsed().as_millis());
        assert!(text.to_lowercase().contains("ready"));
        let t = Instant::now();
        let j = client
            .complete(
                "Give the capital of France as {\"city\": ...}",
                None,
                true,
                &gtm_ai::ChatOptions {
                    json: true,
                    ..Default::default()
                },
            )
            .await
            .expect("json");
        eprintln!("json, fast ({} ms): {j}", t.elapsed().as_millis());
        assert_eq!(
            serde_json::from_str::<Value>(&j).expect("parses")["city"],
            "Paris"
        );
        let tools = vec![
            json!({ "type": "function", "function": { "name": "tables_list", "description": "List the company's tables", "parameters": { "type": "object", "properties": { "limit": { "type": "integer" } } } } }),
        ];
        let msgs = vec![
            json!({ "role": "system", "content": "You help with the company's tables." }),
            json!({ "role": "user", "content": "Show me my first 2 tables." }),
        ];
        let t = Instant::now();
        let r = client
            .chat(
                &msgs,
                &gtm_ai::ChatOptions {
                    tools: Some(tools.clone()),
                    ..Default::default()
                },
            )
            .await
            .expect("tools");
        eprintln!(
            "tool call ({} ms): {:?}",
            t.elapsed().as_millis(),
            r.tool_calls
        );
        assert_eq!(r.tool_calls[0]["function"]["name"], "tables_list");
        let args: Value = serde_json::from_str(
            r.tool_calls[0]["function"]["arguments"]
                .as_str()
                .unwrap_or("{}"),
        )
        .expect("args");
        assert_eq!(args["limit"], 2);
        // The result goes back; now it answers in words.
        let mut msgs2 = msgs.clone();
        msgs2.push(json!({ "role": "assistant", "content": "", "tool_calls": r.tool_calls }));
        msgs2.push(json!({ "role": "tool", "tool_call_id": r.tool_calls[0]["id"], "content": "[{\"name\":\"Fintech CFOs\"},{\"name\":\"Agencies NYC\"}]" }));
        let t = Instant::now();
        let r2 = client
            .chat(
                &msgs2,
                &gtm_ai::ChatOptions {
                    tools: Some(tools),
                    ..Default::default()
                },
            )
            .await
            .expect("after the tool");
        eprintln!(
            "answer after the tool ({} ms): {}",
            t.elapsed().as_millis(),
            r2.text
        );
        assert!(r2.tool_calls.is_empty() && r2.text.contains("Fintech CFOs"));
        let _ = std::fs::remove_dir_all(work);
    }
}

#[cfg(test)]
#[path = "ai_cli_args_test.rs"]
mod cli_args_test;

#[cfg(test)]
#[path = "ai_regressions_test.rs"]
mod ai_regressions_test;

#[cfg(test)]
#[path = "ai_privacy_test.rs"]
mod ai_privacy_test;

#[cfg(test)]
#[path = "ai_warm_test.rs"]
mod ai_warm_test;

#[cfg(test)]
#[path = "ai_usage_test.rs"]
mod ai_usage_test;

/// Tests that use the warm Claude Code pool (one shared list) run one at a time.
#[cfg(test)]
pub(crate) static WARM_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
