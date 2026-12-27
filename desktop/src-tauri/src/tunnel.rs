//! The public address (stage 7.3f; Electron's tunnel.js): a Cloudflare Tunnel from this computer, on the person's own
//! Cloudflare account and domain. Unlike Electron, it reaches only the public port (`gtm_server::serve_public`): the
//! website tag, landing pages and their forms, and webhooks. The app itself stays on this computer (it has no sign-in
//! here). While it's on, the app's address (APP_URL) is the public one, so the tag, page links and webhooks use it;
//! a sign-in coming back through it is sent to the local address.
//!
//! Only the app's own copy of cloudflared runs (data/bin, downloaded when the person asks and checked against its
//! SHA-256), never one found on PATH, and only after the system says it is Cloudflare's signed program (Mac: Apple's
//! Developer ID, Cloudflare's team 68WVV388M8; Windows: a valid Authenticode signature by Cloudflare, Inc.). It gets
//! its token and the basics in its environment, never the app's database password or sealing keys, and runs with
//! `--post-quantum` (the tunnel to Cloudflare only uses post-quantum key agreement). It runs as a child kept alive
//! with a growing wait between restarts, and stops when the app quits. Settings: desktop.json "tunnel": { hostname, on }, the public port
//! as "public_port"; the token is in the keychain (`keys.rs`) and never shown again.

use serde_json::{Value, json};
use sha2::Digest;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const RELEASES: &str = "https://api.github.com/repos/cloudflare/cloudflared/releases/latest";

/// go.example.com from whatever was pasted (https://, a path, a port, a trailing dot); None when it isn't a host name.
pub fn clean_host(raw: &str) -> Option<String> {
    let mut h = raw.trim().to_lowercase();
    if let Some(i) = h.find("://") {
        h = h[i + 3..].to_owned();
    }
    let h = h.split(['/', '?', '#']).next().unwrap_or("").to_owned();
    let h = match h.rsplit_once(':') {
        Some((a, b)) if b.bytes().all(|c| c.is_ascii_digit()) => a.to_owned(),
        _ => h,
    };
    let h = h.trim_end_matches('.').to_owned();
    let labels: Vec<&str> = h.split('.').collect();
    let ok = (4..=253).contains(&h.len())
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        && labels
            .last()
            .is_some_and(|t| t.len() >= 2 && t.bytes().all(|c| c.is_ascii_lowercase()));
    ok.then_some(h)
}

/// The tunnel token from what was pasted: the token itself, or the whole install command Cloudflare shows.
pub fn clean_token(raw: &str) -> Option<String> {
    raw.split_whitespace()
        .rev()
        .find(|x| {
            x.len() >= 60
                && x.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"+/=_-".contains(&c))
        })
        .map(str::to_owned)
}

fn exe() -> &'static str {
    if cfg!(windows) {
        "cloudflared.exe"
    } else {
        "cloudflared"
    }
}

fn own_dir(data: &Path) -> PathBuf {
    data.join("bin")
}

/// Cloudflare's Apple team (the Developer ID on its Mac releases).
const CLOUDFLARE_TEAM: &str = "68WVV388M8";

/// A command for cloudflared with an empty environment plus the basics it needs: never the app's settings or secrets
/// (DATABASE_URL, the sealing keys, the AI bridge's key all sit in this process's environment).
fn bare(bin: &Path) -> std::process::Command {
    let mut c = std::process::Command::new(bin);
    c.env_clear();
    let keep: &[&str] = if cfg!(windows) {
        &[
            "SystemRoot",
            "SystemDrive",
            "windir",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "ProgramData",
        ]
    } else {
        &["HOME", "TMPDIR", "LANG"]
    };
    for k in keep {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    c
}

/// Is this file Cloudflare's own signed cloudflared? Asked of the system, before the file is ever run.
#[cfg(target_os = "macos")]
fn signed_by_cloudflare(bin: &Path) -> bool {
    let req = format!(
        "=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and \
         certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{CLOUDFLARE_TEAM}\""
    );
    std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "-R"])
        .arg(req)
        .arg(bin)
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn signed_by_cloudflare(bin: &Path) -> bool {
    let _ = CLOUDFLARE_TEAM;
    // The path goes in through the environment, never into the command text.
    let ps = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:GTM_CHECK_FILE; \
                  [string]$s.Status + '|' + $s.SignerCertificate.GetNameInfo('SimpleName', $false)";
    let out = bare(&ps)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("GTM_CHECK_FILE", bin)
        .stdin(std::process::Stdio::null())
        .output();
    out.is_ok_and(|o| {
        o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "Valid|Cloudflare, Inc."
    })
}

/// Other systems have no signature to ask about: the SHA-256 check at download is all there is.
#[cfg(not(any(target_os = "macos", windows)))]
fn signed_by_cloudflare(_bin: &Path) -> bool {
    let _ = CLOUDFLARE_TEAM;
    true
}

/// The version line of a checked cloudflared (None when it isn't Cloudflare's signed program or doesn't run). The
/// answer is kept for the file as it is (path, size, time), so the 5-second status look doesn't check it each time.
fn version(bin: &Path) -> Option<String> {
    type Seen = Option<(PathBuf, u64, std::time::SystemTime, String)>;
    static SEEN: Mutex<Seen> = Mutex::new(None);
    let meta = std::fs::metadata(bin).ok()?;
    let (len, at) = (meta.len(), meta.modified().ok()?);
    if let Ok(g) = SEEN.lock()
        && let Some((p, l, t, v)) = g.as_ref()
        && p == bin
        && *l == len
        && *t == at
    {
        return Some(v.clone());
    }
    if !signed_by_cloudflare(bin) {
        return None;
    }
    let o = bare(bin).arg("--version").output().ok()?;
    let line = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
    .lines()
    .next()
    .unwrap_or("")
    .trim()
    .to_owned();
    let line = line
        .to_lowercase()
        .contains("cloudflared")
        .then_some(line)?;
    if let Ok(mut g) = SEEN.lock() {
        *g = Some((bin.to_owned(), len, at, line.clone()));
    }
    Some(line)
}

/// The app's own cloudflared, when it is Cloudflare's signed program: (path, version line). Never one on PATH or
/// elsewhere on the computer (a program put there by anyone else would get the tunnel token).
pub fn find(data: &Path) -> Option<(PathBuf, String)> {
    let p = own_dir(data).join(exe());
    p.is_file().then(|| version(&p).map(|v| (p, v))).flatten()
}

fn asset_name() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("cloudflared-darwin-arm64.tgz"),
        ("macos", _) => Ok("cloudflared-darwin-amd64.tgz"),
        ("windows", "x86") => Ok("cloudflared-windows-386.exe"),
        ("windows", _) => Ok("cloudflared-windows-amd64.exe"),
        ("linux", "aarch64") => Ok("cloudflared-linux-arm64"),
        ("linux", _) => Ok("cloudflared-linux-amd64"),
        _ => Err("cloudflared has no download for this computer".into()),
    }
}

/// The SHA-256 a release file should have: its digest, else the list in the release notes.
pub fn expected_sha(release: &Value, asset: &Value) -> Option<String> {
    if let Some(d) = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64)
    {
        return Some(d.to_lowercase());
    }
    let name = asset["name"].as_str()?;
    let body = release["body"].as_str()?;
    body.lines().find_map(|l| {
        let (n, h) = l.split_once(':')?;
        let h = h.trim();
        (n.trim().ends_with(name) && h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
            .then(|| h.to_lowercase())
    })
}

/// Download the official release into data/bin (only when the person asks).
pub async fn install(data: &Path) -> Result<String, String> {
    let name = asset_name()?;
    let http = gtm_providers::http_builder()
        .user_agent("gtm-engineers-desktop")
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;
    let rel: Value = http
        .get(RELEASES)
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let asset = rel["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == name))
        .cloned()
        .ok_or(format!("The latest release has no {name}"))?;
    let url = asset["browser_download_url"].as_str().unwrap_or_default();
    if !url.starts_with("https://github.com/cloudflare/cloudflared/releases/download/") {
        return Err("The release points somewhere unexpected".into());
    }
    let want = expected_sha(&rel, &asset).ok_or("The release has no checksum for that file")?;
    let r = http.get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("The download failed ({})", r.status()));
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    let got: String = sha2::Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != want {
        return Err("The download didn't match its checksum".into());
    }
    let dir = own_dir(data);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let work = dir.join(format!("dl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let fin = dir.join(exe());
    let res = (|| {
        let got = if name.ends_with(".tgz") {
            let tgz = work.join(name);
            std::fs::write(&tgz, &bytes).map_err(|e| e.to_string())?;
            let ok = std::process::Command::new("tar")
                .arg("-xzf")
                .arg(&tgz)
                .arg("-C")
                .arg(&work)
                .status()
                .is_ok_and(|s| s.success());
            if !ok {
                return Err("Couldn't unpack the download".to_owned());
            }
            work.join("cloudflared")
        } else {
            let f = work.join(exe());
            std::fs::write(&f, &bytes).map_err(|e| e.to_string())?;
            f
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&got, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        std::fs::rename(&got, &fin).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&work);
    res?;
    version(&fin).ok_or_else(|| {
        let _ = std::fs::remove_file(&fin);
        "The downloaded cloudflared isn't signed by Cloudflare, so it wasn't kept".to_owned()
    })
}

/// The saved settings: (hostname, on).
pub fn settings(cfg: &Value) -> (Option<String>, bool) {
    let t = &cfg["tunnel"];
    (t["hostname"].as_str().and_then(clean_host), t["on"] == true)
}

/// https://<hostname> when it's set up and turned on (a token is in the keychain), else None.
pub fn public_url(cfg: &Value, data: &Path) -> Option<String> {
    let (host, on) = settings(cfg);
    let token = crate::keys::get(data, "tunnel_token").is_some();
    (on && token)
        .then_some(host)
        .flatten()
        .map(|h| format!("https://{h}"))
}

#[derive(Default)]
struct State {
    child: Option<std::process::Child>,
    wanted: bool,
    state: &'static str,
    connections: i32,
    error: String,
}

/// The running tunnel.
#[derive(Clone)]
pub struct Tunnel {
    data: PathBuf,
    s: Arc<Mutex<State>>,
}

fn pid_file(data: &Path) -> PathBuf {
    own_dir(data).join("cloudflared.pid")
}

/// A cloudflared this app started before a crash still holds the tunnel: stop it first.
fn stop_leftover(data: &Path) {
    let f = pid_file(data);
    let Some(pid) = std::fs::read_to_string(&f)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    else {
        return;
    };
    let _ = std::fs::remove_file(&f);
    if cfg!(unix) {
        let comm = std::process::Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "comm="])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        if comm.contains("cloudflared") {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
    }
}

impl Tunnel {
    pub fn new(data: PathBuf) -> Self {
        Tunnel {
            data,
            s: Arc::new(Mutex::new(State {
                state: "off",
                ..Default::default()
            })),
        }
    }

    /// Start it and keep it going (on its own thread). Nothing happens without a token or cloudflared.
    pub fn start(&self) {
        let Some(token) = crate::keys::get(&self.data, "tunnel_token")
            .and_then(|v| v.as_str().map(str::to_owned))
        else {
            self.set("off", "Add the address and the token first");
            return;
        };
        let Some((bin, _)) = find(&self.data) else {
            self.set("missing", "");
            return;
        };
        stop_leftover(&self.data);
        if let Ok(mut s) = self.s.lock() {
            s.wanted = true;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let mut wait = Duration::from_secs(1);
            loop {
                if !me.s.lock().is_ok_and(|s| s.wanted) {
                    break;
                }
                me.set("starting", "");
                let started = Instant::now();
                // Checked again right before each start, not from the cache (the file could have been swapped since).
                if !signed_by_cloudflare(&bin) {
                    me.set(
                        "missing",
                        "cloudflared isn't Cloudflare's signed program: install it again",
                    );
                    if let Ok(mut s) = me.s.lock() {
                        s.wanted = false;
                    }
                    break;
                }
                // The token goes in the environment (cloudflared reads TUNNEL_TOKEN), so it isn't in the process list;
                // nothing else of the app's goes with it. --post-quantum: post-quantum key agreement only, to Cloudflare.
                let child = bare(&bin)
                    .args(["tunnel", "--no-autoupdate", "--post-quantum", "run"])
                    .env("TUNNEL_TOKEN", &token)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped())
                    .spawn();
                let mut child = match child {
                    Ok(c) => c,
                    Err(e) => {
                        me.set("retrying", &e.to_string());
                        std::thread::sleep(wait);
                        wait = (wait * 2).min(Duration::from_secs(60));
                        continue;
                    }
                };
                let _ = std::fs::create_dir_all(own_dir(&me.data));
                let _ = std::fs::write(pid_file(&me.data), child.id().to_string());
                let err = child.stderr.take();
                if let Ok(mut s) = me.s.lock() {
                    s.child = Some(child);
                    s.connections = 0;
                }
                // cloudflared logs to stderr: follow it for the connection count and the last error.
                if let Some(e) = err {
                    for line in std::io::BufReader::new(e).lines().map_while(Result::ok) {
                        me.on_output(&line);
                    }
                }
                let code =
                    me.s.lock()
                        .ok()
                        .and_then(|mut s| s.child.take())
                        .and_then(|mut c| c.wait().ok())
                        .and_then(|st| st.code());
                let _ = std::fs::remove_file(pid_file(&me.data));
                if !me.s.lock().is_ok_and(|s| s.wanted) {
                    me.set("off", "");
                    break;
                }
                // Kept alive: wait longer after each quick failure (1 s up to a minute); a run that held a minute starts over.
                if started.elapsed() > Duration::from_secs(60) {
                    wait = Duration::from_secs(1);
                }
                let last = me.s.lock().map(|s| s.error.clone()).unwrap_or_default();
                me.set(
                    "retrying",
                    &if last.is_empty() {
                        format!(
                            "cloudflared stopped ({})",
                            code.map_or("signal".into(), |c| c.to_string())
                        )
                    } else {
                        last
                    },
                );
                std::thread::sleep(wait);
                wait = (wait * 2).min(Duration::from_secs(60));
            }
        });
    }

    fn set(&self, state: &'static str, error: &str) {
        if let Ok(mut s) = self.s.lock() {
            s.state = state;
            if !error.is_empty() || state == "connected" || state == "off" {
                s.error = error.to_owned();
            }
        }
    }

    fn on_output(&self, line: &str) {
        let Ok(mut s) = self.s.lock() else { return };
        if line.contains("Registered tunnel connection") {
            s.connections += 1;
            s.state = "connected";
            s.error.clear();
        } else if line.contains("Unregistered tunnel connection")
            || line.contains("Connection terminated")
        {
            s.connections = (s.connections - 1).max(0);
            if s.connections == 0 {
                s.state = "starting";
            }
        } else if let Some(i) = line.find(" ERR ") {
            // Never the token, whatever cloudflared prints.
            let msg: String = line[i + 5..]
                .split_whitespace()
                .filter(|w| !w.to_lowercase().contains("token"))
                .collect::<Vec<_>>()
                .join(" ");
            s.error = msg.chars().take(200).collect();
        }
    }

    /// Stop it (at quit, or when turned off).
    pub fn stop(&self) {
        if let Ok(mut s) = self.s.lock() {
            s.wanted = false;
            if let Some(c) = s.child.as_mut() {
                let _ = c.kill();
            }
        }
        let _ = std::fs::remove_file(pid_file(&self.data));
    }

    /// For the menu and the settings window. Never the token.
    pub fn status(&self, cfg: &Value, public_port: u16) -> Value {
        let (host, on) = settings(cfg);
        let s = self.s.lock();
        let (state, connections, error) = s
            .as_ref()
            .map(|s| (s.state, s.connections, s.error.clone()))
            .unwrap_or(("off", 0, String::new()));
        let found = find(&self.data);
        json!({
            "hostname": host, "on": on, "hasToken": crate::keys::get(&self.data, "tunnel_token").is_some(),
            "address": public_url(cfg, &self.data), "installed": found.is_some(), "version": found.map(|f| f.1),
            "state": state, "connected": state == "connected" && connections > 0, "error": error,
            "service": format!("http://localhost:{public_port}"), "keychain": crate::keys::place(&self.data),
        })
    }

    pub fn line(&self, cfg: &Value) -> String {
        let (host, on) = settings(cfg);
        let state = self.s.lock().map(|s| s.state).unwrap_or("off");
        match (host, on, state) {
            (Some(h), true, "connected") => format!("Public address: {h}"),
            (Some(_), true, "missing") => "Public address: cloudflared missing".into(),
            (Some(_), true, "starting") => "Public address: connecting…".into(),
            (Some(_), true, "retrying") => "Public address: not connected".into(),
            _ => "Public address: off".into(),
        }
    }
}

// ---- the settings window (dist/tunnel.html) ----

pub struct Ctx {
    pub tunnel: Tunnel,
    pub port: u16,
    pub data: PathBuf,
}

fn ctx(app: &tauri::AppHandle) -> Result<tauri::State<'_, Ctx>, String> {
    use tauri::Manager;
    app.try_state::<Ctx>()
        .ok_or_else(|| "The app is still starting".to_owned())
}

/// Open (or bring forward) the window.
pub fn open_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("tunnel") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let _ = tauri::WebviewWindowBuilder::new(
        app,
        "tunnel",
        tauri::WebviewUrl::App("tunnel.html".into()),
    )
    .title("Public address")
    .inner_size(560.0, 470.0)
    .resizable(false)
    // Its own page only (port 0: never an app page either); links open in the browser.
    .on_navigation(|u| crate::nav_strict(u, 0))
    .on_new_window(|u, _| {
        crate::open_in_browser(u.as_str());
        tauri::webview::NewWindowResponse::Deny
    })
    .build();
}

#[tauri::command]
pub fn tunnel_status(app: tauri::AppHandle, webview: tauri::Webview) -> Result<Value, String> {
    crate::bridge::guard_main(&app, &webview)?;
    let c = ctx(&app)?;
    Ok(c.tunnel.status(&crate::tray::config(&app), c.port))
}

/// Save the address and (when given) a new token. The app restarts when the public address changes.
#[tauri::command]
pub fn tunnel_save(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    hostname: String,
    token: String,
) -> Result<Value, String> {
    crate::bridge::guard_main(&app, &webview)?;
    let c = ctx(&app)?;
    let host = clean_host(&hostname).ok_or("Add the public address, like gtm.yourdomain.com")?;
    let tok = if token.trim().is_empty() {
        None
    } else {
        Some(
            clean_token(&token)
                .ok_or("That isn't a tunnel token. Copy it from the tunnel's install command.")?,
        )
    };
    if tok.is_none() && crate::keys::get(&c.data, "tunnel_token").is_none() {
        return Err("Paste the tunnel token".into());
    }
    let mut cfg = crate::tray::config(&app);
    let before = public_url(&cfg, &c.data);
    if !cfg["tunnel"].is_object() {
        cfg["tunnel"] = json!({});
    }
    cfg["tunnel"]["hostname"] = json!(host);
    crate::tray::write_config(&app, &cfg);
    let token_changed = tok.is_some();
    if let Some(t) = tok {
        crate::keys::set(&c.data, "tunnel_token", json!(t))?;
    }
    if (before != public_url(&cfg, &c.data) || token_changed) && settings(&cfg).1 {
        app.request_restart();
    }
    Ok(c.tunnel.status(&cfg, c.port))
}

/// Turn it on or off; the app restarts (its address changes).
#[tauri::command]
pub fn tunnel_set_on(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    on: bool,
) -> Result<(), String> {
    crate::bridge::guard_main(&app, &webview)?;
    let c = ctx(&app)?;
    let mut cfg = crate::tray::config(&app);
    if on && (settings(&cfg).0.is_none() || crate::keys::get(&c.data, "tunnel_token").is_none()) {
        return Err("Add the address and the token first".into());
    }
    if !cfg["tunnel"].is_object() {
        cfg["tunnel"] = json!({});
    }
    cfg["tunnel"]["on"] = json!(on);
    crate::tray::write_config(&app, &cfg);
    app.request_restart();
    Ok(())
}

#[tauri::command]
pub async fn tunnel_install(
    app: tauri::AppHandle,
    webview: tauri::Webview,
) -> Result<String, String> {
    crate::bridge::guard_main(&app, &webview)?;
    let data = ctx(&app)?.data.clone();
    install(&data).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_tokens_like_electron() {
        assert_eq!(
            clean_host("https://GTM.Acme.com/x?y").as_deref(),
            Some("gtm.acme.com")
        );
        assert_eq!(clean_host("gtm.acme.com:443.").as_deref(), None);
        assert_eq!(clean_host("gtm.acme.com.").as_deref(), Some("gtm.acme.com"));
        assert_eq!(
            clean_host("gtm.acme.com:8443").as_deref(),
            Some("gtm.acme.com")
        );
        assert_eq!(clean_host("localhost"), None);
        assert_eq!(clean_host("-a.acme.com"), None);
        let t = "eyJhIjoiMTIzNDU2Nzg5MGFiY2RlZiIsInQiOiJhYmNkZWYtMTIzNCIsInMiOiJzZWNyZXRzZWNyZXRzZWNyZXQifQ==";
        assert_eq!(
            clean_token(&format!("sudo cloudflared service install {t}")).as_deref(),
            Some(t)
        );
        assert_eq!(clean_token("not a token"), None);
    }

    #[test]
    fn checksum_from_digest_or_notes() {
        let a = json!({ "name": "cloudflared-darwin-arm64.tgz", "digest": format!("sha256:{}", "A".repeat(64)) });
        assert_eq!(expected_sha(&json!({}), &a), Some("a".repeat(64)));
        let a = json!({ "name": "cloudflared-darwin-arm64.tgz" });
        let r = json!({ "body": format!("SHA256 Checksums:\n```\ncloudflared-darwin-amd64.tgz: {}\ncloudflared-darwin-arm64.tgz: {}\n```", "1".repeat(64), "b".repeat(64)) });
        assert_eq!(expected_sha(&r, &a), Some("b".repeat(64)));
    }

    #[test]
    fn only_the_apps_own_signed_copy() {
        let dir = std::env::temp_dir().join(format!("gtm-cf-test-{}", std::process::id()));
        let bin = own_dir(&dir).join(exe());
        let _ = std::fs::create_dir_all(own_dir(&dir));
        // Nothing in data/bin: not found, whatever is on PATH or in Homebrew.
        assert!(find(&dir).is_none());
        // A program that isn't Cloudflare's (here the system's own `ls`) is never run as cloudflared.
        if cfg!(target_os = "macos") {
            std::fs::copy("/bin/ls", &bin).expect("copy");
            assert!(!signed_by_cloudflare(&bin));
            assert!(find(&dir).is_none());
        }
        // GTM_TEST_CLOUDFLARED=<a downloaded release>: Cloudflare's own program passes and runs.
        if let Some(real) = std::env::var_os("GTM_TEST_CLOUDFLARED") {
            let _ = std::fs::remove_file(&bin);
            std::fs::copy(real, &bin).expect("copy");
            let (_, v) = find(&dir).expect("Cloudflare's signed cloudflared is found");
            assert!(v.contains("cloudflared"), "{v}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloudflared_gets_no_app_secrets() {
        let c = bare(Path::new("cloudflared"));
        let names: Vec<String> = c
            .get_envs()
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect();
        for k in &names {
            assert!(
                [
                    "HOME",
                    "TMPDIR",
                    "LANG",
                    "SystemRoot",
                    "SystemDrive",
                    "windir",
                    "TEMP",
                    "TMP",
                    "USERPROFILE",
                    "APPDATA",
                    "LOCALAPPDATA",
                    "ProgramData"
                ]
                .contains(&k.as_str()),
                "{k} reaches cloudflared"
            );
        }
    }

    #[test]
    fn errors_never_carry_the_token() {
        let t = Tunnel::new(std::env::temp_dir());
        t.on_output("2026-12-20T10:00:00Z ERR Couldn't start tunnel error=\"Unauthorized: Invalid tunnel secret\" token=eyJhIjoi");
        let e = t.s.lock().map(|s| s.error.clone()).unwrap_or_default();
        assert!(e.contains("Unauthorized") && !e.contains("eyJ"), "{e}");
        t.on_output("2026-12-20T10:00:01Z INF Registered tunnel connection connIndex=0");
        assert!(
            t.s.lock()
                .is_ok_and(|s| s.state == "connected" && s.connections == 1)
        );
    }
}
