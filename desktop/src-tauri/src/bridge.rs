//! `window.gtmDesktop` in the app's window: the calls the web screens make in the desktop app (Electron's preload.js,
//! same shape), so Settings › Your AI, Backups and Public address show their desktop form and never the server's.
//!
//! - The object is put in by an initialization script, only in the main frame and only on the app's own address
//!   (http://127.0.0.1:<port>), never on the customer pages it also serves (landing pages, shared pages, /api/…).
//! - Each call is a Tauri command. The main window may call them only from the app's own address (a capability added
//!   at start for that exact origin) and each command checks the window is on an app page, not a customer page.
//! - The AI: `ai.rs` runs the person's Claude Code, Codex, Antigravity CLI, OpenCode or OpenRouter key. The chat's asks
//!   go through the server (`asksOnServer`), which writes through `ai.rs`'s bridge with the app's tools; the model
//!   menu's pick reaches that bridge through `ai.setChoice` (kept on this computer); `ai.ask` uses the same code.
//! - We never read, print or store anyone's AI sign-in: status comes from the CLI's own commands. A pasted key is kept
//!   on this computer (the keychain) and never comes back to the page, only its last four characters.

use crate::ai::{self, Engine};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime, Webview};

/// The app's own address and the person's AI bridge (None when GTM_DESKTOP_AI=off).
pub struct Ctx {
    pub base: String,
    /// The app's data folder (pasted AI keys, the model menu's pick).
    pub data: PathBuf,
    pub ai: Option<ai::Bridge>,
    /// The backup picked for a restore, kept here so the page never passes a path.
    pub picked: Mutex<Option<PathBuf>>,
    /// The AI list, cached for 30 s (each look runs a few small commands).
    pub list: Mutex<Option<(Instant, Value)>>,
}

/// Paths on the app's address that show customers' or shared content, not the app.
const NOT_APP: &[&str] = &[
    "/a/",
    "/lp/",
    "/lp-site/",
    "/lp-host",
    "/api/",
    "/share",
    "/p/",
];

fn is_app_page(base: &str, url: &tauri::Url) -> bool {
    let origin = format!(
        "{}://{}{}",
        url.scheme(),
        url.host_str().unwrap_or_default(),
        url.port().map(|p| format!(":{p}")).unwrap_or_default()
    );
    origin == base && !NOT_APP.iter().any(|p| url.path().starts_with(p))
}

/// The commands the main window may call (and the Public address ones it shares with that window).
pub const COMMANDS: &[&str] = &[
    "desk_notify",
    "desk_start_at_login",
    "desk_server_use",
    "desk_backup_status",
    "desk_backup_pick_folder",
    "desk_backup_set_auto",
    "desk_backup_now",
    "desk_backup_show_code",
    "desk_backup_restore",
    "desk_backup_list",
    "desk_backup_export",
    "desk_diagnostics",
    "desk_crash_reports",
    "desk_alive",
    "desk_ai_list",
    "desk_ai_login",
    "desk_ai_install",
    "desk_ai_set_key",
    "desk_ai_remove_key",
    "desk_ai_set_choice",
    "desk_ai_ask",
    "desk_set_lang",
];
/// The menu bar panel's own (quick.rs): only that window may call them.
pub const QUICK: &[&str] = &["desk_quick_report", "desk_open_main", "desk_quick_hide"];
const TUNNEL: &[&str] = &[
    "tunnel_status",
    "tunnel_save",
    "tunnel_set_on",
    "tunnel_install",
];

/// Lets the main window call the bridge, only from the app's own address.
pub fn allow(app: &AppHandle, base: &str) -> tauri::Result<()> {
    let mut c = tauri::ipc::CapabilityBuilder::new("app-bridge")
        .remote(format!("{base}/*"))
        .window("main")
        // The merged title bar's drag strip: moving the window, nothing else from the window API.
        .permission("core:window:allow-start-dragging");
    for cmd in COMMANDS.iter().chain(TUNNEL) {
        c = c.permission(format!("allow-{}", cmd.replace('_', "-")));
    }
    app.add_capability(c)?;
    // The menu bar panel (quick.rs): its three commands, from the app's own address, nothing else.
    let mut q = tauri::ipc::CapabilityBuilder::new("quick-bridge")
        .remote(format!("{base}/*"))
        .window(crate::quick::LABEL);
    for cmd in QUICK {
        q = q.permission(format!("allow-{}", cmd.replace('_', "-")));
    }
    app.add_capability(q)?;
    // The start page (dist/index.html: the problem and recover screens, recover.rs): its one command, from the app's
    // own bundled page only (no remote address).
    app.add_capability(
        tauri::ipc::CapabilityBuilder::new("start-screen")
            .window("main")
            .permission("allow-desk-recover"),
    )
}

/// The script that makes `window.gtmDesktop`, for this app's address.
pub fn script(base: &str) -> String {
    let launch = LAUNCH.get().cloned().unwrap_or_default();
    SCRIPT
        .replace("__BASE__", &Value::from(base).to_string())
        .replace("__LAUNCH__", &Value::from(launch).to_string())
}

/// This launch's token (main.rs): the window's pages send it with every change (cookie `gtm_launch`, guard.rs), so
/// another program or a browser tab on this computer can't make changes through the app's address.
static LAUNCH: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn set_launch(token: &str) {
    let _ = LAUNCH.set(token.to_owned());
}

const SCRIPT: &str = r#"(() => {
  const BASE = __BASE__;
  const LAUNCH = __LAUNCH__;
  // This launch's token, for the app's own address only (never another site): the server takes changes only with it.
  if (location.origin === BASE && LAUNCH) document.cookie = "gtm_launch=" + LAUNCH + "; path=/; SameSite=Strict";
  // The main window's pages say they're alive (recover.rs shows Reload instead of a stuck window).
  if (window.top === window && location.origin === BASE && location.pathname !== "/agent/quick" && window.__TAURI_INTERNALS__ && !window.__gtmAlive) {
    window.__gtmAlive = true;
    const beat = () => { try { window.__TAURI_INTERNALS__.invoke("desk_alive").catch(() => {}); } catch (_) { /* not ready */ } };
    beat();
    window.setInterval(beat, 15000);
  }
  const NOT_APP = ["/a/", "/lp/", "/lp-site/", "/lp-host", "/api/", "/share", "/p/"];
  // The Mac's merged title bar: a 28 px strip on top for the window buttons, which drags the window.
  const QUICK = location.pathname === "/agent/quick";
  if (window.top === window && location.origin === BASE && !QUICK && /Mac/.test(navigator.platform) && !document.getElementById("gtm-titlebar")) {
    const put = () => {
      if (document.getElementById("gtm-titlebar")) return;
      const st = document.createElement("style");
      // Once, on the outer box (the frame is one inside another), and not in full screen, where there are no buttons.
      st.textContent = "html:not(.gtm-full) .gtm-agent{padding-top:28px!important}html:not(.gtm-full) .gtm-agent>.gtm-agent{padding-top:4px!important}html.gtm-full #gtm-titlebar{display:none}";
      const bar = document.createElement("div");
      bar.id = "gtm-titlebar";
      bar.setAttribute("data-tauri-drag-region", "");
      bar.style.cssText = "position:fixed;top:0;left:0;right:0;height:28px;z-index:2147483646";
      document.head.appendChild(st);
      document.body.appendChild(bar);
    };
    if (document.body) put(); else document.addEventListener("DOMContentLoaded", put);
  }
  if (window.top !== window || location.origin !== BASE || NOT_APP.some((p) => location.pathname.startsWith(p)) || window.gtmDesktop) return;
  const call = (cmd, args) => {
    const t = window.__TAURI_INTERNALS__;
    if (!t) return Promise.reject(new Error("The app isn't ready yet. Try again in a moment."));
    return t.invoke(cmd, args || {}).catch((e) => { throw new Error(typeof e === "string" ? e : (e && e.message) || String(e)); });
  };
  const tunnelStatus = () => call("tunnel_status").then((s) => ({ ...s, local: true, port: Number(String(s.service || "").split(":").pop()) || null }));
  const ai = {
    list: (force) => call("desk_ai_list", { force: !!force }),
    login: (id) => call("desk_ai_login", { id: String(id) }),
    install: (id) => call("desk_ai_install", { id: String(id) }),
    setKey: (id, key) => call("desk_ai_set_key", { id: String(id), key: String(key || "") }),
    removeKey: (id) => call("desk_ai_remove_key", { id: String(id) }),
    /** The model menu's pick ("auto" | "<engine>:<model>"): what the app's server writes with on this computer. */
    setChoice: (choice) => call("desk_ai_set_choice", { choice: String(choice || "auto") }),
    ask: async (prompt, opts, onEvent) => {
      const out = await call("desk_ai_ask", { prompt: String(prompt || ""), choice: String((opts && opts.choice) || "auto"), kind: String((opts && opts.kind) || "") });
      if (onEvent) { try { onEvent({ type: "result", result: out.text, by: out.by }); } catch (_) { /* the page's own */ } }
      return out;
    },
  };
  const d = {
    isDesktop: true,
    /** The server writes with this computer's AI and the app's tools: the chat asks there, not from the page. */
    asksOnServer: true,
    useServer: (url, code) => call("desk_server_use", { url: String(url || ""), code: String(code || "") }),
    useThisMac: () => Promise.resolve({ ok: true }),
    notify: (title, body) => call("desk_notify", { title: String(title || ""), body: String(body || "") }),
    /** Start at login: `on` true/false sets it, nothing just reads it. Answers { on }. */
    startAtLogin: (on) => call("desk_start_at_login", { on: typeof on === "boolean" ? on : null }),
    /** The app's language ("de", "fr" …): the Mac menus follow it. */
    setLang: (lang) => call("desk_set_lang", { lang: String(lang || "en") }),
    backup: {
      status: () => call("desk_backup_status"),
      pickFolder: () => call("desk_backup_pick_folder"),
      setAuto: (on) => call("desk_backup_set_auto", { on: !!on }),
      now: () => call("desk_backup_now"),
      showCode: () => call("desk_backup_show_code"),
      restore: (code, name) => call("desk_backup_restore", { code: code ? String(code) : null, name: name ? String(name) : null }),
      /** The backups in the folder, newest first: { name, made, bytes, reason }. */
      list: () => call("desk_backup_list"),
      /** Copy one to a folder the person picks. */
      exportTo: (name) => call("desk_backup_export", { name: String(name || "") }),
    },
    /** Help: a zip of recent logs (secrets scrubbed), shown in Finder; nothing is uploaded. */
    diagnostics: () => call("desk_diagnostics"),
    /** Crash reports: { available, on }; `on` true/false sets it (from the next start). */
    crashReports: (on) => call("desk_crash_reports", { on: typeof on === "boolean" ? on : null }),
    ai,
    /** The menu bar panel (/agent/quick, quick.rs): its count for the icon, opening the main window, closing itself. */
    quick: {
      report: (open, urgent) => call("desk_quick_report", { open: Math.max(0, Math.floor(Number(open) || 0)), urgent: Array.isArray(urgent) ? urgent.slice(0, 5).map((u) => ({ id: String((u && u.id) || ""), title: String((u && u.title) || ""), body: String((u && u.body) || "") })) : [] }),
      openMain: (o) => call("desk_open_main", { agent: String((o && o.agent) || "chief"), panel: o && o.panel ? String(o.panel) : null, params: (o && o.params) || null, ask: o && o.ask ? String(o.ask) : null, attach: !!(o && o.attach) }),
      hide: () => call("desk_quick_hide"),
    },
    tunnel: {
      status: tunnelStatus,
      save: async (b) => { const s = await call("tunnel_save", { hostname: String((b && b.hostname) || ""), token: String((b && b.token) || "") }); return { ...s, local: true, port: Number(String(s.service || "").split(":").pop()) || null }; },
      turnOn: async () => { const s = await tunnelStatus(); await call("tunnel_set_on", { on: true }); return { ...s, on: true, restarting: true }; },
      turnOff: async () => { const s = await tunnelStatus(); await call("tunnel_set_on", { on: false }); return { ...s, on: false, restarting: true }; },
      install: async () => { await call("tunnel_install"); return tunnelStatus(); },
    },
    claude: {
      status: () => ai.list(false).then((l) => { const c = l.find((x) => x.id === "claude") || { installed: false, signedIn: false, line: "Not installed" }; return { installed: c.installed, version: c.version, signedIn: c.signedIn, line: c.line }; }),
      login: () => ai.login("claude"),
      ask: (prompt, onEvent) => ai.ask(prompt, { choice: "claude:" }, onEvent).then((o) => o.text),
    },
  };
  Object.freeze(d.backup); Object.freeze(d.ai); Object.freeze(d.quick); Object.freeze(d.tunnel); Object.freeze(d.claude);
  Object.defineProperty(window, "gtmDesktop", { value: Object.freeze(d), writable: false, configurable: false, enumerable: false });
})();"#;

fn ctx<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::State<'_, Ctx>, String> {
    app.try_state::<Ctx>()
        .ok_or_else(|| "The app is still starting".to_owned())
}

/// Only the app's own pages may call: never a customer page the window happens to show.
fn guard<R: Runtime>(app: &AppHandle<R>, w: &Webview<R>) -> Result<(), String> {
    let c = ctx(app)?;
    match w.url() {
        Ok(u) if is_app_page(&c.base, &u) => Ok(()),
        _ => Err("Not from this page".into()),
    }
}

/// The app-page check for other modules' commands (quick.rs).
pub fn guard_app<R: Runtime>(app: &AppHandle<R>, w: &Webview<R>) -> Result<(), String> {
    guard(app, w)
}

/// For the commands the main window shares with the Public address window: from the main window, only an app page.
pub fn guard_main(app: &AppHandle, w: &Webview) -> Result<(), String> {
    if w.label() == "main" {
        guard(app, w)
    } else {
        Ok(())
    }
}

/// Run `f` on its own thread and wait for it (dialogs block; the backup copy holds futures that aren't Send).
async fn off_thread<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await
        .map_err(|_| "Something went wrong. Try again.".to_owned())
}

// ---- notifications and Always on ----

/// A native notification (an @mention while the app is in the background). Text only, kept short.
/// The page's language: the Mac menus are built again in it (menu.rs).
#[tauri::command]
pub fn desk_set_lang(app: AppHandle, webview: Webview, lang: String) -> Result<(), String> {
    guard(&app, &webview)?;
    crate::menu::set_lang(&app, &lang).map_err(|e| e.to_string())
}

/// Start at login, from the first run's question or a settings switch: set when `on` is given.
#[tauri::command]
pub async fn desk_start_at_login(
    app: AppHandle,
    webview: Webview,
    on: Option<bool>,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    if let Some(on) = on {
        crate::login::set(&app, on)?;
    }
    let now = crate::login::on(&app);
    if let Some(t) = app.try_state::<crate::tray::Tray>() {
        t.set_login(now);
    }
    Ok(json!({ "on": now }))
}

#[tauri::command]
pub async fn desk_notify(
    app: AppHandle,
    webview: Webview,
    title: String,
    body: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    if !cfg!(target_os = "macos") {
        return Ok(json!({ "ok": false }));
    }
    let title: String = title.chars().take(120).collect();
    let body: String = body.chars().take(300).collect();
    // The words go in as arguments, never into the script itself.
    let ok = tokio::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv)\nend run",
            &title,
            &body,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await
        .is_ok_and(|s| s.success());
    Ok(json!({ "ok": ok }))
}

/// Running on a server is set up with us, not from the app.
#[tauri::command]
pub fn desk_server_use(
    app: AppHandle,
    webview: Webview,
    url: String,
    code: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let _ = (url, code);
    Err("This app runs on this computer. To run it on a server, talk to us.".into())
}

// ---- backups ----

fn backup_status(app: &AppHandle) -> Value {
    let cfg = crate::tray::config(app);
    let folder = crate::backups::folder(app);
    let b = &cfg["backup"];
    json!({
        "folder": folder.display().to_string(),
        "last": b["last"],
        "auto": b["auto"] != false,
        "error": b["error"],
        "local": true,
        "running": crate::backup::is_busy(),
        "count": crate::backup::list(&folder).len(),
        "warning": backup_warning(app, &folder),
        "stale": crate::backups::stale(&cfg),
        "inDataFolder": ctx(app).is_ok_and(|c| folder.starts_with(&c.data)),
    })
}

/// A data or backup folder inside a sync service (iCloud Drive, Dropbox, …), said once in Settings.
fn backup_warning(app: &AppHandle, folder: &std::path::Path) -> Value {
    let data = ctx(app).map(|c| c.data.clone()).ok();
    if let Some(s) = data.as_deref().and_then(crate::backup::synced) {
        return json!(format!(
            "The app's data folder is in {s}. Syncing a live database can damage it: move the app's data out of {s}."
        ));
    }
    match crate::backup::synced(folder) {
        Some(s) => json!(format!(
            "Backups go to a folder in {s}. That's fine for a copy elsewhere, but keep the backup code out of it."
        )),
        None => Value::Null,
    }
}

#[tauri::command]
pub fn desk_backup_status(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    Ok(backup_status(&app))
}

#[tauri::command]
pub async fn desk_backup_pick_folder(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    let h = app.clone();
    let picked = off_thread(move || {
        use tauri_plugin_dialog::DialogExt;
        h.dialog()
            .file()
            .set_title("Choose a backup folder")
            .set_directory(crate::backups::folder(&h))
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
    })
    .await?;
    if let Some(p) = picked {
        crate::backups::save(&app, json!({ "folder": p.display().to_string() }));
    }
    Ok(backup_status(&app))
}

#[tauri::command]
pub fn desk_backup_set_auto(app: AppHandle, webview: Webview, on: bool) -> Result<Value, String> {
    guard(&app, &webview)?;
    crate::backups::save(&app, json!({ "auto": on }));
    Ok(backup_status(&app))
}

#[tauri::command]
pub async fn desk_backup_now(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    let h = app.clone();
    let res = off_thread(move || {
        let Some(c) = h.try_state::<crate::backups::Ctx>() else {
            return Err("The app is still starting".to_owned());
        };
        crate::tray::set_backup(&h, "Backing up…");
        let r = tauri::async_runtime::block_on(crate::backup::backup_now(
            &c.data,
            &c.db,
            &crate::backups::folder(&h),
            &c.secrets,
        ));
        match &r {
            Ok((_, made, _)) => crate::backups::save(&h, json!({ "last": made, "error": null })),
            Err(e) => crate::backups::save(&h, json!({ "error": e })),
        }
        crate::tray::set_backup(&h, &crate::backups::line(&crate::tray::config(&h)));
        r.map(|_| ())
    })
    .await?;
    res?;
    Ok(backup_status(&app))
}

#[tauri::command]
pub fn desk_backup_show_code(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    let c = app
        .try_state::<crate::backups::Ctx>()
        .ok_or("The app is still starting")?;
    Ok(json!({ "code": crate::backup::code(&c.data)? }))
}

/// No code: pick a backup (or `name`, one from the list); `{ needsCode, made }` when it was made with other keys (call
/// again with the code). Then a last yes, and the restore runs at the next start (the app restarts), as the menu's
/// Restore does.
#[tauri::command]
pub async fn desk_backup_restore(
    app: AppHandle,
    webview: Webview,
    code: Option<String>,
    name: Option<String>,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let pick = match name.filter(|n| !n.is_empty()) {
        Some(n) => Some(named_backup(&app, &n)?),
        None => None,
    };
    restore_steps(&app, pick, code).await
}

/// A backup in the folder by its name (never a path from the page).
fn named_backup(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    crate::backup::list(&crate::backups::folder(app))
        .into_iter()
        .map(|(d, _)| d)
        .find(|d| d.file_name().is_some_and(|n| n.to_string_lossy() == name))
        .ok_or_else(|| "That backup isn't in the backups folder any more".to_owned())
}

/// The restore's steps, for Settings and for the start page's Restore a backup… (`recover.rs`).
pub(crate) async fn restore_steps(
    app: &AppHandle,
    pick: Option<PathBuf>,
    code: Option<String>,
) -> Result<Value, String> {
    let app = app.clone();
    let given = pick.is_some();
    if let Some(d) = pick
        && let Ok(mut g) = ctx(&app)?.picked.lock()
    {
        *g = Some(d);
    }
    let code = code.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty());
    let have = ctx(&app)?.picked.lock().ok().and_then(|g| g.clone());
    // A backup named from the list, or the one picked before the code was asked for; else pick one now.
    let dir = match (given, &code, have) {
        (true, _, Some(d)) | (false, Some(_), Some(d)) => d,
        _ => {
            let h = app.clone();
            let picked = off_thread(move || {
                use tauri_plugin_dialog::DialogExt;
                h.dialog()
                    .file()
                    .set_title("Choose a backup")
                    .set_directory(crate::backups::folder(&h))
                    .blocking_pick_folder()
                    .and_then(|f| f.into_path().ok())
            })
            .await?;
            let Some(d) = picked else {
                return Ok(json!({ "canceled": true }));
            };
            if let Ok(mut g) = ctx(&app)?.picked.lock() {
                *g = Some(d.clone());
            }
            d
        }
    };
    let forget = |app: &AppHandle| {
        if let Ok(c) = ctx(app)
            && let Ok(mut g) = c.picked.lock()
        {
            *g = None;
        }
    };
    let b = app
        .try_state::<crate::backups::Ctx>()
        .ok_or("The app is still starting")?;
    let look = match crate::backup::inspect(&b.data, Some(&b.secrets), &dir) {
        Ok(l) => l,
        Err(e) => {
            forget(&app);
            return Err(e);
        }
    };
    if look.needs_code && code.is_none() {
        return Ok(json!({ "needsCode": true, "made": look.made }));
    }
    if look.needs_code {
        crate::backup::check_code(&dir, code.as_deref().unwrap_or_default())?;
    }
    if crate::backup::is_busy() {
        return Err("A backup is running; try again in a minute".into());
    }
    let made = chrono::DateTime::parse_from_rfc3339(&look.made)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%-d %b %Y %H:%M")
                .to_string()
        })
        .unwrap_or(look.made.clone());
    let h = app.clone();
    let yes = off_thread(move || {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
        h.dialog()
            .message(format!(
                "Restore the backup from {made}?\n\nIt replaces everything in the app now. The app restarts."
            ))
            .title("GTM Engineers")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Restore".into(),
                "Cancel".into(),
            ))
            .blocking_show()
    })
    .await?;
    forget(&app);
    if !yes {
        return Ok(json!({ "canceled": true }));
    }
    let pending = json!({ "dir": dir, "code": code.unwrap_or_default() });
    // Written whole or not at all (temp file, synced, renamed, folder synced): it holds the backup code.
    crate::backups::write_pending(&b.data, &pending)
        .map_err(|_| "Couldn't start the restore. Nothing was changed.".to_owned())?;
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        h.request_restart();
    });
    Ok(json!({ "ok": true }))
}

#[tauri::command]
pub fn desk_backup_list(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    let items = crate::backup::items(&crate::backups::folder(&app));
    Ok(Value::Array(
        items
            .iter()
            .map(|i| {
                json!({
                    "name": i.dir.file_name().map(|n| n.to_string_lossy().into_owned()),
                    "made": i.made.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    "bytes": i.bytes,
                    "reason": i.reason,
                })
            })
            .collect(),
    ))
}

/// Copy a backup (still encrypted) to a folder the person picks: another disk, a USB stick.
#[tauri::command]
pub async fn desk_backup_export(
    app: AppHandle,
    webview: Webview,
    name: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let from = named_backup(&app, &name)?;
    let h = app.clone();
    let to = off_thread(move || {
        use tauri_plugin_dialog::DialogExt;
        h.dialog()
            .file()
            .set_title("Export the backup to…")
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
    })
    .await?;
    let Some(to) = to else {
        return Ok(json!({ "canceled": true }));
    };
    let dest = to.join(&name);
    if dest.exists() {
        return Err("A backup with that name is already there".into());
    }
    let (f, d) = (from.clone(), dest.clone());
    tokio::task::spawn_blocking(move || copy_dir(&f, &d))
        .await
        .map_err(|e| e.to_string())??;
    Ok(json!({ "ok": true, "to": dest.display().to_string() }))
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(from)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let t = e.file_type().map_err(|e| e.to_string())?;
        let dst = to.join(e.file_name());
        if t.is_dir() {
            copy_dir(&e.path(), &dst)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn desk_diagnostics(app: AppHandle, webview: Webview) -> Result<Value, String> {
    guard(&app, &webview)?;
    let h = app.clone();
    let p = tokio::task::spawn_blocking(move || crate::recover::diagnostics(&h))
        .await
        .map_err(|e| e.to_string())??;
    Ok(json!({ "file": p.file_name().map(|n| n.to_string_lossy().into_owned()) }))
}

/// Crash reports: only in a build made with a crash-report address, off unless turned on (desktop.json
/// "crash_reports"); takes effect at the next start.
#[tauri::command]
pub fn desk_crash_reports(
    app: AppHandle,
    webview: Webview,
    on: Option<bool>,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    if let Some(on) = on.filter(|_| crate::crash::available()) {
        let mut c = crate::tray::config(&app);
        c["crash_reports"] = json!(on);
        crate::tray::write_config(&app, &c);
    }
    Ok(json!({
        "available": crate::crash::available(),
        "on": crate::tray::config(&app)["crash_reports"] == true,
    }))
}

/// An app page's heartbeat (recover.rs). Any page on the app's address in the main window.
#[tauri::command]
pub fn desk_alive(app: AppHandle, webview: Webview) -> Result<(), String> {
    let c = ctx(&app)?;
    match webview.url() {
        Ok(u) if webview.label() == "main" && u.as_str().starts_with(&format!("{}/", c.base)) => {
            crate::recover::alive();
            Ok(())
        }
        _ => Err("Not from this page".into()),
    }
}

// ---- the person's AI ----

async fn list(app: &AppHandle, force: bool) -> Result<Value, String> {
    let c = ctx(app)?;
    let rows = match c.ai.clone() {
        Some(b) => b.rows(force).await,
        None => {
            if !force
                && let Ok(g) = c.list.lock()
                && let Some((at, v)) = g.as_ref()
                && at.elapsed() < Duration::from_secs(30)
            {
                return Ok(v.clone());
            }
            ai::rows(&c.data).await
        }
    };
    let v = Value::Array(rows.iter().map(ai::Row::json).collect());
    if let Ok(mut g) = c.list.lock() {
        *g = Some((Instant::now(), v.clone()));
    }
    Ok(v)
}

#[tauri::command]
pub async fn desk_ai_list(app: AppHandle, webview: Webview, force: bool) -> Result<Value, String> {
    guard(&app, &webview)?;
    list(&app, force).await
}

/// That tool's own sign-in: Claude Code's and Codex's in the browser (resolves when it's done); Antigravity's and
/// OpenCode's in a terminal.
#[tauri::command]
pub async fn desk_ai_login(app: AppHandle, webview: Webview, id: String) -> Result<Value, String> {
    guard(&app, &webview)?;
    let e = Engine::of(&id)
        .filter(|e| !e.is_key())
        .ok_or("Nothing to sign in to here")?;
    let ok = ai::sign_in_wait(e).await?;
    // Signed in, maybe to another account: every warm Claude Code goes; the list read again
    // below carries the new account into the next run's warm key.
    if ok && e == Engine::Claude {
        ai::forget_warm();
    }
    list(&app, true).await?;
    Ok(json!({ "ok": ok }))
}

/// Each AI opens its maker's install page in the browser (OpenRouter: its keys page). Claude Code too: the app no longer
/// downloads and runs Anthropic's install script itself, which it couldn't check (security plan, hole 6).
#[tauri::command]
pub async fn desk_ai_install(
    app: AppHandle,
    webview: Webview,
    id: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    match Engine::of(&id) {
        Some(e) => {
            crate::open_in_browser(e.install());
            Ok(json!({ "ok": true, "step": "page" }))
        }
        None => Err("This app doesn't set that one up".into()),
    }
}

/// Keep a pasted key on this computer (the keychain; never sent to our server, never shown again). Resolves its row.
#[tauri::command]
pub async fn desk_ai_set_key(
    app: AppHandle,
    webview: Webview,
    id: String,
    key: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let data = ctx(&app)?.data.clone();
    ai::set_key(&data, &id, &key)?;
    let rows = list(&app, true).await?;
    Ok(rows
        .as_array()
        .and_then(|r| r.iter().find(|x| x["id"] == id.as_str()).cloned())
        .unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn desk_ai_remove_key(
    app: AppHandle,
    webview: Webview,
    id: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let data = ctx(&app)?.data.clone();
    ai::remove_key(&data, &id);
    list(&app, true).await?;
    Ok(json!({ "ok": true }))
}

/// The model menu's pick ("auto" or "<engine>:<model>"), kept on this computer: what the server writes with.
#[tauri::command]
pub fn desk_ai_set_choice(
    app: AppHandle,
    webview: Webview,
    choice: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let data = ctx(&app)?.data.clone();
    ai::save_choice(&data, &choice)?;
    Ok(json!({ "choice": ai::read_choice(&data) }))
}

/// Ask with the person's own AI: the same engine code the server writes through (`ai::Bridge`), the pick first.
#[tauri::command]
pub async fn desk_ai_ask(
    app: AppHandle,
    webview: Webview,
    prompt: String,
    choice: String,
    kind: String,
) -> Result<Value, String> {
    guard(&app, &webview)?;
    let prompt = prompt.trim().to_owned();
    if prompt.is_empty() {
        return Err("Say what you want".into());
    }
    let b = ctx(&app)?
        .ai
        .clone()
        .ok_or("The AI on this computer is turned off for this app")?;
    let kind = if ai::KINDS.contains(&kind.as_str()) {
        kind
    } else {
        ai::job_kind(&prompt).to_owned()
    };
    let raw = json!({ "messages": [{ "role": "user", "content": prompt }] });
    let a = ai::Ask {
        fast: kind == "quick",
        last_user: prompt.clone(),
        prompt,
        ..Default::default()
    };
    let (ans, note) = b.answer(&a, &raw, &choice, &kind).await.map_err(|e| e.0)?;
    Ok(json!({ "text": ans.text, "by": ans.by, "kind": kind, "note": note }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command the windows may call but the build doesn't declare has no permission, and the app stops at start.
    #[test]
    fn every_window_command_is_declared_in_the_build() {
        let build = include_str!("../build.rs");
        for c in COMMANDS.iter().chain(QUICK) {
            assert!(
                build.contains(&format!("\"{c}\"")),
                "{c} is missing from build.rs"
            );
        }
        assert!(
            build.contains("\"desk_recover\""),
            "desk_recover is missing from build.rs"
        );
    }

    #[test]
    fn only_the_apps_own_pages() {
        let base = "http://127.0.0.1:3471";
        let u = |s: &str| tauri::Url::parse(s).expect("url");
        assert!(is_app_page(base, &u("http://127.0.0.1:3471/agent?x=1")));
        assert!(is_app_page(base, &u("http://127.0.0.1:3471/settings")));
        assert!(!is_app_page(base, &u("http://127.0.0.1:3471/lp/acme")));
        assert!(!is_app_page(base, &u("http://127.0.0.1:3471/a/xyz")));
        assert!(!is_app_page(
            base,
            &u("http://127.0.0.1:3471/api/abm/lp/pages/1/preview")
        ));
        assert!(!is_app_page(base, &u("http://127.0.0.1:3481/agent")));
        assert!(!is_app_page(base, &u("http://localhost:3471/agent")));
        assert!(!is_app_page(base, &u("tauri://localhost/index.html")));
    }

    #[test]
    fn script_names_the_address_and_every_call() {
        let s = script("http://127.0.0.1:3471");
        assert!(s.contains(r#"const BASE = "http://127.0.0.1:3471";"#));
        for c in COMMANDS {
            assert!(s.contains(&format!("\"{c}\"")), "{c} not in the script");
        }
        for q in QUICK {
            assert!(s.contains(&format!("\"{q}\"")), "{q} not in the script");
        }
        for t in TUNNEL {
            assert!(s.contains(&format!("\"{t}\"")), "{t} not in the script");
        }
    }
}
