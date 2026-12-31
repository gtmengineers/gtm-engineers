//! The customer's own Claude Code or Codex, run on one video job's folder.
//!
//! Both get the same recipe text. What each may do is fixed here, not left to the recipe:
//! - Claude Code: restricted mode, file tools confined to the job folder, and one shell command allowed: the recipe's
//!   own `sh recipe/step.sh …`. Anything else it tries is refused without asking.
//! - Codex: its own sandbox, writing only inside the job folder and the shared tools folder; the internet is open only
//!   while the tools are still to be fetched (the pinned list, checked by fingerprint).
//!
//! The CLI gets the person's basic environment only (none of the app's settings or keys), plus, while it listens to a
//! recording, the company's own speech key as `HEAR_WITH` / `HEAR_PASS` (names without KEY, SECRET or TOKEN, which
//! Codex strips from its commands' environment). We never read or store its sign-in.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Engine {
    Claude,
    Codex,
}
impl Engine {
    pub fn id(self) -> &'static str {
        match self {
            Engine::Claude => "claude",
            Engine::Codex => "codex",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Claude => "Claude Code",
            Engine::Codex => "Codex",
        }
    }
    pub fn from_id(s: &str) -> Option<Self> {
        match s {
            "claude" => Some(Engine::Claude),
            "codex" => Some(Engine::Codex),
            _ => None,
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
    }
    let names: Vec<String> = if cfg!(windows) {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_owned()]
    };
    dirs.iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .collect()
}
pub fn find(e: Engine) -> Option<PathBuf> {
    candidates(e.id()).into_iter().find(|p| p.is_file())
}

/// Some people keep their home folder in git (dotfiles). The CLIs ask git about the folder they start in, and git then
/// went through the whole home folder: macOS asked about Music, Downloads, Desktop and Documents in our name. There, our
/// folder is an empty project of its own, so git stops at it. Only there: on a Mac without git, a project anywhere
/// makes the CLIs call git, and macOS offers to install it.
pub fn own_project(dir: &Path) {
    let git = dir.join(".git");
    let Ok(at) = std::fs::canonicalize(dir) else {
        return;
    };
    if git.exists() || !at.ancestors().skip(1).any(|d| d.join(".git").exists()) {
        return;
    }
    let made = ["objects", "refs"]
        .iter()
        .try_for_each(|d| std::fs::create_dir_all(git.join(d)))
        .and_then(|()| std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n"));
    if let Err(e) = made {
        eprintln!("gtm desktop: own project folder: {e}");
    }
}

/// The person's basics only: the app's settings and secrets never reach the CLI.
fn command(bin: &Path, cwd: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(bin);
    c.env_clear().current_dir(cwd).kill_on_drop(true);
    own_project(cwd);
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
    if !cfg!(windows) {
        let p = std::env::var("PATH").unwrap_or_default();
        c.env(
            "PATH",
            format!("{p}:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin").trim_start_matches(':'),
        );
    }
    c
}

async fn quick(bin: &Path, args: &[&str]) -> (bool, String) {
    let out = tokio::time::timeout(
        Duration::from_secs(15),
        command(bin, &std::env::temp_dir())
            .args(args)
            .stdin(std::process::Stdio::null())
            .output(),
    )
    .await;
    match out {
        Ok(Ok(o)) => (
            o.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        ),
        _ => (false, String::new()),
    }
}

/// Installed and signed in, as the CLI itself reports it (no credentials are read).
pub async fn ready(e: Engine) -> Option<PathBuf> {
    let bin = find(e)?;
    let ok = match e {
        Engine::Claude => {
            let (_, out) = quick(&bin, &["auth", "status", "--json"]).await;
            let l = out.to_lowercase();
            serde_json::from_str::<Value>(out.trim()).ok().map_or_else(
                || l.contains("logged in") && !l.contains("not logged in"),
                |j| j["loggedIn"] == true || j["logged_in"] == true || j["authenticated"] == true,
            )
        }
        Engine::Codex => {
            let (ok, out) = quick(&bin, &["login", "status"]).await;
            let l = out.to_lowercase();
            ok && l.contains("logged in") && !l.contains("not logged in")
        }
    };
    ok.then_some(bin)
}

/// What one run used, as the CLI reports it.
#[derive(Debug, Default, Clone)]
pub struct Used {
    pub input: u64,
    pub output: u64,
    pub usd: Option<f64>,
    pub secs: f64,
}
impl Used {
    pub fn json(&self) -> Value {
        json!({ "input": self.input, "output": self.output, "usd": self.usd, "secs": self.secs.round() })
    }
}

pub const PROMPT: &str = "Read RECIPE.md in this folder and do exactly what it says, step by step. Use only the commands it names. When you have finished, answer with the single word DONE.";

/// The shell command the recipe is made of. Claude Code may run this and nothing else.
pub const STEP_RULE: &str = "Bash(sh recipe/step.sh:*)";

/// The arguments for one run (kept apart so the checks can read them).
pub fn args(e: Engine, work: &Path, tools: &Path, net: bool, last: &Path) -> Vec<String> {
    let s = |x: &str| x.to_owned();
    match e {
        Engine::Claude => vec![
            s("-p"),
            s("--output-format"),
            s("stream-json"),
            s("--verbose"),
            s("--restricted"),
            s("--tools"),
            s("Bash,Read,Write,Edit,Glob,Grep"),
            s("--allowedTools"),
            s(STEP_RULE),
            s("Read"),
            s("Write"),
            s("Edit"),
            s("Glob"),
            s("Grep"),
            s("--permission-mode"),
            s("dontAsk"),
            s("--strict-mcp-config"),
            s("--no-session-persistence"),
            s("--model"),
            s("sonnet"),
        ],
        Engine::Codex => vec![
            s("exec"),
            s("--json"),
            s("--skip-git-repo-check"),
            s("--ephemeral"),
            s("--ignore-user-config"),
            s("-s"),
            s("workspace-write"),
            s("-c"),
            s("approval_policy=\"never\""),
            s("-c"),
            format!("sandbox_workspace_write.network_access={net}"),
            s("-C"),
            work.display().to_string(),
            s("--add-dir"),
            tools.display().to_string(),
            s("-o"),
            last.display().to_string(),
            s("-"),
        ],
    }
}

/// Run the recipe in `work`. `net`: the internet is needed (tools still to be fetched, or a speech service). `env`:
/// what this run alone is given (the company's own speech key); the recipe's commands inherit it. A plain line on
/// failure.
pub async fn run(
    e: Engine,
    bin: &Path,
    work: &Path,
    tools: &Path,
    net: bool,
    env: &[(&str, String)],
    limit: Duration,
) -> Result<Used, String> {
    let started = std::time::Instant::now();
    let last = work.join("tmp").join("last-answer.txt");
    let _ = std::fs::create_dir_all(work.join("tmp"));
    let _ = std::fs::create_dir_all(tools);
    let mut c = command(bin, work);
    for (k, v) in env {
        c.env(k, v);
    }
    c.args(args(e, work, tools, net, &last))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = c
        .spawn()
        .map_err(|x| format!("{} couldn't be started ({x})", e.name()))?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(PROMPT.as_bytes()).await;
    }
    let (so, se) = (child.stdout.take(), child.stderr.take());
    let errs = tokio::spawn(async move {
        let mut b = Vec::new();
        if let Some(mut s) = se {
            let _ = s.read_to_end(&mut b).await;
        }
        String::from_utf8_lossy(&b).into_owned()
    });
    let log = work.join("tmp").join("cli.log");
    let work_fut = async {
        let mut used = Used::default();
        let mut result: Option<Value> = None;
        let mut tail = String::new();
        if let Some(s) = so {
            let mut lines = tokio::io::BufReader::new(s).lines();
            let mut f = tokio::fs::File::create(&log).await.ok();
            while let Ok(Some(l)) = lines.next_line().await {
                if let Some(f) = f.as_mut() {
                    let _ = f.write_all(l.as_bytes()).await;
                    let _ = f.write_all(b"\n").await;
                }
                tail = l.chars().take(400).collect();
                let Ok(ev) = serde_json::from_str::<Value>(&l) else {
                    continue;
                };
                match e {
                    Engine::Claude if ev["type"] == "result" => {
                        used.input = ev["usage"]["input_tokens"].as_u64().unwrap_or(0)
                            + ev["usage"]["cache_read_input_tokens"].as_u64().unwrap_or(0)
                            + ev["usage"]["cache_creation_input_tokens"]
                                .as_u64()
                                .unwrap_or(0);
                        used.output = ev["usage"]["output_tokens"].as_u64().unwrap_or(0);
                        used.usd = ev["total_cost_usd"].as_f64();
                        result = Some(ev);
                    }
                    Engine::Codex if ev["type"] == "turn.completed" => {
                        used.input += ev["usage"]["input_tokens"].as_u64().unwrap_or(0);
                        used.output += ev["usage"]["output_tokens"].as_u64().unwrap_or(0);
                        result = Some(ev);
                    }
                    Engine::Codex if ev["type"] == "turn.failed" || ev["type"] == "error" => {
                        result = Some(
                            json!({ "is_error": true, "result": ev["error"]["message"].as_str().or(ev["message"].as_str()).unwrap_or("") }),
                        );
                    }
                    _ => {}
                }
            }
        }
        let code = child.wait().await.ok().and_then(|s| s.code());
        (code, used, result, tail, errs.await.unwrap_or_default())
    };
    let Ok((code, mut used, result, tail, err)) = tokio::time::timeout(limit, work_fut).await
    else {
        return Err(format!(
            "{} took longer than {} minutes · Try again",
            e.name(),
            limit.as_secs() / 60
        ));
    };
    used.secs = started.elapsed().as_secs_f64();
    let failed = result.as_ref().is_none_or(|r| r["is_error"] == true);
    if code != Some(0) || failed {
        let said = result
            .as_ref()
            .and_then(|r| r["result"].as_str())
            .unwrap_or("");
        return Err(failure(e, &format!("{err}\n{said}\n{tail}")));
    }
    Ok(used)
}

/// Why a run failed, in the customer's words (never the CLI's own output).
pub fn failure(e: Engine, out: &str) -> String {
    let l = out.to_lowercase();
    let n = e.name();
    if l.contains("not logged in")
        || l.contains("/login")
        || l.contains("401")
        || l.contains("authentication")
    {
        format!("{n} is signed out · Sign in again in Settings › Your AI")
    } else if l.contains("limit")
        && (l.contains("usage") || l.contains("rate") || l.contains("reached"))
    {
        format!("{n} has reached your plan's limit for now · Try again later")
    } else if l.contains("unknown option") || l.contains("unexpected argument") {
        format!("{n} on this computer is too old for videos · Update it, then try again")
    } else {
        format!("{n} stopped before the video was done · Try again")
    }
}
