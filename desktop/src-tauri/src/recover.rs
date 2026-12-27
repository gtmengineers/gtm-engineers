//! The window never stays blank or stuck on developer text. When the app can't start, when an update couldn't finish,
//! when the keys are gone, when the server in the background stops or the page stops answering, the window shows the
//! start page (dist/index.html + start.js) with a plain title, what happened, and buttons that do something: Try
//! again, Restore a backup…, Keep my data and reconnect sign-ins, Reload, Restart the app, Check for updates, Send
//! diagnostics. The buttons call `desk_recover`, which only the start page may call (capability "start-screen").
//!
//! The watchdog (`watch`): the app's pages say they're alive every 15 s (bridge.rs); if the window is in front and
//! nothing has come for 45 s, or the server stops answering three times in a row, the recover screen replaces it.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, Url, WebviewWindow};

/// One screen: a title, what happened, the buttons, and details for Copy details.
#[derive(Clone, Debug)]
pub struct Screen {
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub actions: Vec<(&'static str, &'static str)>,
    pub detail: String,
}

impl Screen {
    pub fn json(&self) -> Value {
        json!({
            "kind": self.kind,
            "title": self.title,
            "text": self.text,
            "actions": self.actions.iter().map(|(a, l)| json!({ "action": a, "label": l })).collect::<Vec<_>>(),
            "detail": self.detail,
        })
    }

    /// Anything that went wrong at start, in plain words.
    pub fn start_failed(detail: &str) -> Screen {
        Screen {
            kind: "start-failed",
            title: "GTM Engineers couldn't start".into(),
            text: "Something stopped the app from starting. Your data hasn't been changed. Try again; if it keeps \
                happening, restore a backup or send us the diagnostics."
                .into(),
            actions: vec![
                ("restart", "Try again"),
                ("restore", "Restore a backup…"),
                ("diagnostics", "Send diagnostics"),
            ],
            detail: detail.into(),
        }
    }

    pub fn folder_busy(detail: &str) -> Screen {
        Screen {
            kind: "folder-busy",
            title: "The app's data is in use".into(),
            text: detail.into(),
            actions: vec![("restart", "Try again"), ("quit", "Quit")],
            detail: detail.into(),
        }
    }

    /// The keys aren't on this computer any more but the data is (a new Mac from Time Machine, a keychain reset), or
    /// they don't open the database.
    pub fn keys_missing(detail: &str) -> Screen {
        Screen {
            kind: "keys-missing",
            title: "Your saved sign-ins need reconnecting".into(),
            text: "GTM Engineers couldn't find the keys that open your data on this computer. This happens after \
                moving to a new computer or resetting the keychain. Your data is still here and nothing was changed.\n\n\
                Restore a backup to get everything back (you'll need its backup code). Or keep your data and \
                reconnect: your companies, chats and work stay; connected accounts and pasted API keys need \
                connecting again."
                .into(),
            actions: vec![
                ("restore", "Restore a backup…"),
                ("reconnect", "Keep my data and reconnect"),
                ("restart", "Try again"),
            ],
            detail: detail.into(),
        }
    }

    /// The keychain is there but said no (the person clicked Deny, or a new unsigned build).
    /// A restore put the backup's data back but couldn't save its keys (or stopped part way): nothing is lost, the
    /// restore is kept and finishes on the next try.
    pub fn restore_unfinished(detail: &str) -> Screen {
        Screen {
            kind: "restore-unfinished",
            title: "The restore isn't finished yet".into(),
            text: "The restore stopped part way (the disk, or the keys that open your data couldn't be saved yet), so \
                the app didn't start. Nothing is lost: the restore is kept and finishes when you try again. If your disk \
                is full, free some space first. If your Mac asks about the \"GTM Engineers\" keychain item, enter your \
                Mac password and click Always Allow."
                .into(),
            actions: vec![
                ("restart", "Try again"),
                ("diagnostics", "Send diagnostics"),
                ("quit", "Quit"),
            ],
            detail: detail.into(),
        }
    }

    pub fn keys_locked() -> Screen {
        Screen {
            kind: "keys-locked",
            title: "GTM Engineers couldn't read its keys".into(),
            text: "Your keychain didn't let the app read its keys, so nothing was changed. Try again; when your Mac \
                asks about the \"GTM Engineers\" keychain item, enter your Mac password and click Always Allow."
                .into(),
            actions: vec![("restart", "Try again"), ("quit", "Quit")],
            detail: String::new(),
        }
    }

    pub fn from_upgrade(p: &crate::upgrade::Problem) -> Screen {
        use crate::upgrade::Problem;
        match p {
            Problem::Newer => Screen {
                kind: "newer",
                title: "This data was made by a newer version".into(),
                text: "Your data was last opened by a newer version of GTM Engineers. Install the latest version to \
                    open it. Nothing was changed."
                    .into(),
                actions: vec![
                    ("update", "Check for updates"),
                    ("download", "Download the latest version"),
                    ("quit", "Quit"),
                ],
                detail: String::new(),
            },
            Problem::Damaged(why) => Screen {
                kind: "damaged",
                title: "This version can't open your data".into(),
                text: "This copy of GTM Engineers doesn't match your data. Install the latest version. Nothing was \
                    changed."
                    .into(),
                actions: vec![
                    ("update", "Check for updates"),
                    ("download", "Download the latest version"),
                    ("diagnostics", "Send diagnostics"),
                ],
                detail: why.clone(),
            },
            Problem::BackupFailed(why) => Screen {
                kind: "backup-failed",
                title: "Update paused: your data is safe".into(),
                text: "Before an update changes your data, GTM Engineers makes a backup. That backup didn't work, so \
                    nothing was changed. Free up some disk space, then try again."
                    .into(),
                actions: vec![
                    ("restart", "Try again"),
                    ("diagnostics", "Send diagnostics"),
                ],
                detail: why.clone(),
            },
            Problem::Failed { detail, backup } => Screen {
                kind: "update-failed",
                title: "Update couldn't finish: your data is safe".into(),
                text: if backup.is_some() {
                    "The update couldn't finish changing your data. Nothing from it was kept, and a backup was \
                     made just before it. Try again, or restore that backup."
                        .into()
                } else {
                    "Setting up your data couldn't finish. Nothing from it was kept. Try again, or restore a backup."
                        .into()
                },
                actions: vec![
                    ("restart", "Try again"),
                    ("restore", "Restore a backup…"),
                    ("diagnostics", "Send diagnostics"),
                ],
                detail: detail.clone(),
            },
        }
    }

    fn page_stuck() -> Screen {
        Screen {
            kind: "recover-page",
            title: "This window stopped responding".into(),
            text: "The agents keep working in the background. Reload the window to carry on."
                .into(),
            actions: vec![("reload", "Reload"), ("restart", "Restart the app")],
            detail: String::new(),
        }
    }

    fn server_stopped() -> Screen {
        Screen {
            kind: "recover-server",
            title: "GTM Engineers stopped working in the background".into(),
            text: "Restart the app to carry on. Your data is safe.".into(),
            actions: vec![
                ("restart", "Restart the app"),
                ("diagnostics", "Send diagnostics"),
            ],
            detail: String::new(),
        }
    }
}

/// The start page's address (tauri://localhost/index.html, or http://tauri.localhost/… on Windows).
static START: Mutex<Option<Url>> = Mutex::new(None);
/// The last app page the window showed (Reload goes back to it).
static LAST_GOOD: Mutex<Option<Url>> = Mutex::new(None);
/// The screen shown now, if any (the start page asks for it when it loads).
static SHOWN: Mutex<Option<Value>> = Mutex::new(None);
/// Last heartbeat from an app page, and when the window last came to the front (unix ms).
static ALIVE: AtomicI64 = AtomicI64::new(0);
static FRONT: AtomicI64 = AtomicI64::new(0);
static FOCUSED: AtomicBool = AtomicBool::new(false);
/// The app started (server up): the watchdog may act.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// A recover screen is up: the watchdog waits.
static SHOWING: AtomicBool = AtomicBool::new(false);

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn set_start(u: Url) {
    if let Ok(mut g) = START.lock() {
        *g = Some(u);
    }
}

pub fn page_loaded(u: &Url) {
    if let Ok(mut g) = LAST_GOOD.lock() {
        *g = Some(u.clone());
    }
    ALIVE.store(now_ms(), Ordering::SeqCst);
    SHOWING.store(false, Ordering::SeqCst);
}

pub fn alive() {
    ALIVE.store(now_ms(), Ordering::SeqCst);
}

pub fn focused(on: bool) {
    FOCUSED.store(on, Ordering::SeqCst);
    if on {
        FRONT.store(now_ms(), Ordering::SeqCst);
    }
}

pub fn running() {
    RUNNING.store(true, Ordering::SeqCst);
    ALIVE.store(now_ms(), Ordering::SeqCst);
}

/// Show a screen in the main window (on the start page; it goes there first when the window shows an app page).
pub fn show(w: &WebviewWindow, s: &Screen) {
    let v = s.json();
    if let Ok(mut g) = SHOWN.lock() {
        *g = Some(v.clone());
    }
    SHOWING.store(true, Ordering::SeqCst);
    let on_start = w
        .url()
        .ok()
        .is_some_and(|u| matches!(u.scheme(), "tauri") || u.host_str() == Some("tauri.localhost"));
    if on_start {
        let _ = w.eval(format!(
            "window.__gtmProblem = {v}; if (window.gtmShow) window.gtmShow(window.__gtmProblem);"
        ));
    } else if let Some(u) = START.lock().ok().and_then(|g| g.clone()) {
        let _ = w.navigate(u);
    }
}

/// What the start page shows when it loads (a screen set before it was ready, or after navigating back to it).
pub fn on_start_loaded(w: &WebviewWindow) {
    if let Some(v) = SHOWN.lock().ok().and_then(|g| g.clone()) {
        let _ = w.eval(format!(
            "window.__gtmProblem = {v}; if (window.gtmShow) window.gtmShow(window.__gtmProblem);"
        ));
    }
}

/// Watch the page and the server once the app runs.
pub fn watch(app: &AppHandle, base: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let addr = base.trim_start_matches("http://").to_owned();
        let mut misses = 0;
        loop {
            std::thread::sleep(Duration::from_secs(10));
            if !RUNNING.load(Ordering::SeqCst) || SHOWING.load(Ordering::SeqCst) {
                continue;
            }
            let Some(w) = app.get_webview_window("main") else {
                continue;
            };
            let up = addr
                .parse::<std::net::SocketAddr>()
                .ok()
                .and_then(|a| std::net::TcpStream::connect_timeout(&a, Duration::from_secs(3)).ok())
                .is_some();
            misses = if up { 0 } else { misses + 1 };
            if misses >= 3 {
                eprintln!("gtm desktop: the server stopped answering; showing the recover screen");
                if let Some(t) = app.try_state::<crate::tray::Tray>() {
                    t.set_status("Stopped: see the window");
                }
                show(&w, &Screen::server_stopped());
                continue;
            }
            // The page: only judged while the window is in front (a window behind others may be slowed down).
            let on_app = w
                .url()
                .ok()
                .is_some_and(|u| u.scheme() == "http" && u.host_str() == Some("127.0.0.1"));
            let quiet = now_ms()
                - ALIVE
                    .load(Ordering::SeqCst)
                    .max(FRONT.load(Ordering::SeqCst));
            if on_app
                && FOCUSED.load(Ordering::SeqCst)
                && w.is_visible().unwrap_or(false)
                && quiet > 45_000
            {
                eprintln!("gtm desktop: the window stopped responding; showing the recover screen");
                show(&w, &Screen::page_stuck());
            }
        }
    });
}

/// Help › Send diagnostics…: the zip, shown in Finder / Explorer.
pub fn diagnostics(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = LOG_DIR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or("No logs yet")?;
    let data = app
        .try_state::<crate::backups::Ctx>()
        .map(|c| c.data.clone());
    let free = data
        .as_deref()
        .and_then(crate::disk::free_bytes)
        .map(crate::disk::human)
        .unwrap_or_else(|| "?".into());
    let about = vec![
        format!("GTM Engineers {}", app.package_info().version),
        format!(
            "System: {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        format!("Free disk: {free}"),
        format!(
            "Data folder: {}",
            data.map(|d| d.display().to_string()).unwrap_or_default()
        ),
        format!(
            "Shown: {}",
            SHOWN
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|v| v["kind"].to_string()))
                .unwrap_or_else(|| "none".into())
        ),
    ];
    let p = crate::logs::diagnostics(&dir, &about)?;
    crate::logs::reveal(&p);
    Ok(p)
}

pub static LOG_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The start page's buttons. Only the start page may call this (capability "start-screen", local pages only).
#[tauri::command]
pub async fn desk_recover(
    app: AppHandle,
    webview: tauri::Webview,
    action: String,
    code: Option<String>,
) -> Result<Value, String> {
    let on_start = webview
        .url()
        .ok()
        .is_some_and(|u| matches!(u.scheme(), "tauri") || u.host_str() == Some("tauri.localhost"));
    if webview.label() != "main" || !on_start {
        return Err("Not from this page".into());
    }
    match action.as_str() {
        "restart" => {
            let h = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                h.request_restart();
            });
            Ok(json!({ "ok": true }))
        }
        "quit" => {
            app.exit(0);
            Ok(json!({ "ok": true }))
        }
        "reload" => {
            let to = LAST_GOOD.lock().ok().and_then(|g| g.clone());
            match (to, app.get_webview_window("main")) {
                (Some(u), Some(w)) => {
                    SHOWING.store(false, Ordering::SeqCst);
                    ALIVE.store(now_ms(), Ordering::SeqCst);
                    let _ = w.navigate(u);
                    Ok(json!({ "ok": true }))
                }
                _ => Err("Restart the app to carry on".into()),
            }
        }
        "update" => {
            crate::update::check_now(&app);
            Ok(json!({ "ok": true }))
        }
        "download" => {
            crate::open_in_browser("https://github.com/gtmengineers/gtm-engineers/releases/latest");
            Ok(json!({ "ok": true }))
        }
        "diagnostics" => {
            let h = app.clone();
            let p = tokio::task::spawn_blocking(move || diagnostics(&h))
                .await
                .map_err(|e| e.to_string())??;
            Ok(
                json!({ "ok": true, "file": p.file_name().map(|n| n.to_string_lossy().into_owned()) }),
            )
        }
        "restore" => crate::bridge::restore_steps(&app, None, code).await,
        "reconnect" => crate::reconnect(&app).await,
        _ => Err("Unknown action".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No screen says developer things (npm, db:new, migrations, stack traces) in its title or text.
    #[test]
    fn screens_speak_plainly() {
        use crate::upgrade::Problem;
        let all = [
            Screen::start_failed("x"),
            Screen::folder_busy("x"),
            Screen::keys_missing("x"),
            Screen::keys_locked(),
            Screen::page_stuck(),
            Screen::server_stopped(),
            Screen::from_upgrade(&Problem::Newer),
            Screen::from_upgrade(&Problem::Damaged("Migration 0003 edited".into())),
            Screen::from_upgrade(&Problem::BackupFailed("disk".into())),
            Screen::from_upgrade(&Problem::Failed {
                detail: "Migration 0092_x.sql failed".into(),
                backup: Some(PathBuf::from("b")),
            }),
        ];
        for s in all {
            let words = format!("{} {}", s.title, s.text).to_lowercase();
            for bad in ["npm", "db:new", "migration", "sql", "panic", "postgres"] {
                assert!(!words.contains(bad), "{}: {bad}", s.kind);
            }
            assert!(!s.actions.is_empty(), "{} has buttons", s.kind);
        }
        let newer = Screen::from_upgrade(&Problem::Newer);
        assert!(newer.text.contains("Nothing was changed"));
    }
}
