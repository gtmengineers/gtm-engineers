//! GTM Engineers desktop (stage 7.3): everything on this computer. The app starts its own Postgres (`pg.rs`, data in
//! the app's data folder), applies the migrations and makes the first company, then runs the server and the job runner
//! as tokio tasks in this process (spike 7.3a: up in under 0.1 s). The window shows "Starting…" until the app answers.
//! Quitting stops the server and the worker, then Postgres.
//! `--smoke` runs it hidden, prints the timings and the memory, and quits.
//! Development: GTM_PG_DIR (a Postgres with bin/ lib/ share/), GTM_MIGRATIONS_DIR, GTM_DESKTOP_DATA (the data folder),
//! GTM_DESKTOP_OPEN (a page to open once signed in, for checks).
//!
//! Data safety: one copy per data folder (`instance.rs`, plus the single-instance plugin for the usual
//! folder), Postgres stopped only through `pg_ctl` (`pg.rs`), a checked backup before an update changes the database
//! and a plain screen when it can't (`upgrade.rs`, `recover.rs`), keys never made anew over existing data, the disk
//! watched (`disk.rs`), logs with secrets scrubbed (`logs.rs`), and the local server taking changes only from this
//! launch's window (`gtm_server::guard`).

mod ai;
mod backup;
mod backups;
mod bridge;
mod crash;
mod disk;
mod durable;
mod instance;
mod keys;
mod login;
mod logs;
mod menu;
mod pg;
mod pgtools;
mod quick;
mod quit;
mod reader;
mod recover;
mod restored;
mod tray;
mod tunnel;
mod update;
mod upgrade;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use recover::Screen;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, webview::PageLoadEvent};
use tokio::sync::watch;

const IDENTIFIER: &str = "si.gtmengineers.desktop";
/// The one person on this computer (Electron's local mode used the same address).
const OWNER: &str = "me@gtm-engineers.local";

struct Running {
    parts: quit::Parts,
    pg: Option<pg::Pg>,
}

async fn stopped(mut rx: watch::Receiver<bool>) {
    let _ = rx.wait_for(|v| *v).await;
}

fn fail(msg: &str) -> ! {
    eprintln!("gtm desktop: {msg}");
    std::process::exit(1);
}

/// An address safe to hand to the system: http(s) or mailto only, parsed and written out again (no spaces, quotes or
/// other characters a command line could read as more than one word).
fn outside_link(url: &str) -> Option<String> {
    let u = tauri::Url::parse(url).ok()?;
    match u.scheme() {
        "http" | "https" if u.host_str().is_some() => Some(u.to_string()),
        "mailto" => Some(u.to_string()),
        _ => None,
    }
}

/// Open an address in the person's own browser (or mail app for mailto:). Never through a shell: on Windows the system's
/// ShellExecute with the address as one argument (security plan, hole 7), on the Mac /usr/bin/open.
fn open_in_browser(url: &str) {
    let Some(url) = outside_link(url) else {
        eprintln!("gtm desktop: not opening a link that isn't http(s) or mailto");
        return;
    };
    // A smoke run only says what it would open (its checks try links to other sites).
    if std::env::args().any(|a| a == "--smoke") {
        eprintln!("gtm desktop: would open {url} in the browser");
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide = |s: &str| {
            std::ffi::OsStr::new(s)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
        };
        let (verb, target) = (wide("open"), wide(&url));
        // SAFETY: both strings are NUL-terminated UTF-16 that live across the call; the other pointers may be null.
        unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let bin = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        let _ = std::process::Command::new(bin).arg(&url).spawn();
    }
}

/// The pages a signed-out window lands on.
fn sign_in_page(path: &str) -> bool {
    matches!(
        path.trim_end_matches('/'),
        "/auth/local" | "/signin" | "/agent/sign-in"
    )
}

/// The main window's navigation rule. The app's own pages: yes. A frame's own kinds (about:srcdoc, blob:, data:): yes.
/// Another http(s) site: on Windows the web view asks only for the window itself, so no, and it opens in the browser; the
/// Mac's web view also asks for frames inside a page (a live look at a site), so yes here and the window itself is sent
/// back if it ever starts loading one (on_page_load). Anything else (file:, other apps' schemes): no; mailto: opens the
/// mail app.
fn nav_allowed(url: &tauri::Url, port: u16) -> bool {
    if own_page(url, port) || matches!(url.scheme(), "about" | "blob" | "data") {
        return true;
    }
    match url.scheme() {
        "http" | "https" if cfg!(windows) => {
            open_in_browser(url.as_str());
            false
        }
        "http" | "https" => true,
        "mailto" => {
            open_in_browser(url.as_str());
            false
        }
        _ => false,
    }
}

/// The menu bar panel's and the Public address window's rule: their own pages and frame kinds only; an http(s) or mailto
/// link opens outside instead.
pub(crate) fn nav_strict(url: &tauri::Url, port: u16) -> bool {
    if own_page(url, port) || matches!(url.scheme(), "about" | "blob" | "data") {
        return true;
    }
    open_in_browser(url.as_str());
    false
}

/// May this app window show this address? Only the app's own pages and the start screen; anything else opens in the
/// browser instead (security plan, hole 3). Frames inside a page (a live look at a site, a page preview) are allowed:
/// the Mac's web view asks about them here too, and they never get the app's commands.
fn own_page(url: &tauri::Url, port: u16) -> bool {
    let local =
        url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(port);
    let start = matches!(url.scheme(), "tauri")
        || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"));
    local || start
}

/// Tauri's app data folder (`app_data_dir`), worked out before Tauri starts.
fn data_dir() -> PathBuf {
    // --data=<folder> too: an argument survives a restart (the app comes back through LaunchServices, without this
    // process's environment), so a test run stays in its own folder across an update.
    if let Some(d) = std::env::args().find_map(|a| a.strip_prefix("--data=").map(str::to_owned)) {
        return PathBuf::from(d);
    }
    if let Some(d) = std::env::var_os("GTM_DESKTOP_DATA") {
        return PathBuf::from(d);
    }
    let home = PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .unwrap_or_default(),
    );
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
    };
    base.join(IDENTIFIER)
}

/// Where the bundled folders sit: next to the program (Windows, Linux) or in Contents/Resources (Mac).
fn resource(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(PathBuf::from).unwrap_or_default();
    if cfg!(target_os = "macos") {
        dir.join("../Resources").join(name)
    } else {
        dir.join(name)
    }
}

fn random() -> String {
    let mut b = [0u8; 32];
    if getrandom::fill(&mut b).is_err() {
        fail("no random numbers on this computer");
    }
    B64.encode(b)
}

/// The database password and the sealing secrets, as kept in the keychain (`keys.rs`), so the same keys can move to a
/// server later. Read only: `fill_keys` makes missing ones, and only when that can't lock anyone out.
fn read_secrets(dir: &std::path::Path) -> Value {
    keys::get(dir, "secrets")
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

#[derive(Debug, PartialEq)]
enum Keys {
    /// Fine (or a new install): missing keys may be made.
    Ok,
    /// The keychain said no: the keys exist, we just can't read them.
    Locked,
    /// There's a database but no key to open it (a new Mac from Time Machine, a keychain reset). New keys would lock
    /// the app out of its own data and make every saved sign-in unreadable: make none, let the person pick.
    Missing,
}

fn key_state(dir: &std::path::Path, v: &Value, refused: bool) -> Keys {
    let has_db = dir.join("postgres").join("PG_VERSION").exists();
    if !has_db || v["DB_PASSWORD"].as_str().is_some_and(|p| !p.is_empty()) {
        Keys::Ok
    } else if refused {
        Keys::Locked
    } else {
        Keys::Missing
    }
}

/// Each key made once; the connections and X sealing keys are their own (sealed secrets v2), added to older installs.
/// Only when `key_state` is Ok. Err when they couldn't be saved: a database made with keys that weren't kept could
/// never be opened again.
fn fill_keys(dir: &std::path::Path, mut v: Value) -> Result<Value, String> {
    let mut changed = false;
    for k in SECRET_KEYS {
        if v[k].as_str().is_none_or(str::is_empty) {
            v[k] = json!(random());
            changed = true;
        }
    }
    if changed {
        keys::set(dir, "secrets", v.clone())?;
    }
    Ok(v)
}

/// "Keep my data and reconnect" (recover.rs, after the person says yes): the missing keys made, the database given
/// this app's password (single-user mode, the database stopped), then a restart. Saved sign-ins sealed with the old
/// keys need connecting again; everything else stays.
pub(crate) async fn reconnect(app: &tauri::AppHandle) -> Result<Value, String> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let Some(ctx) = app.try_state::<backups::Ctx>() else {
        return Err("The app is still starting".into());
    };
    let (data, h) = (ctx.data.clone(), app.clone());
    let yes = tokio::task::spawn_blocking(move || {
        h.dialog()
            .message(
                "Keep your data and start with new keys?\n\nYour companies, chats and work stay. Connected accounts and \
                 pasted API keys will need connecting again. A backup can't be opened with the new keys, so if you \
                 have one with its code, restore it instead.",
            )
            .title("GTM Engineers")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "Keep my data and reconnect".into(),
                "Cancel".into(),
            ))
            .blocking_show()
    })
    .await
    .map_err(|e| e.to_string())?;
    if !yes {
        return Ok(json!({ "canceled": true }));
    }
    if keys::refused() {
        return Err(
            "Your keychain isn't letting the app in. Try again and allow it when asked.".into(),
        );
    }
    let v = fill_keys(&data, read_secrets(&data))?;
    let pw = v["DB_PASSWORD"].as_str().unwrap_or_default().to_owned();
    let bin = pg_bin();
    let pgdata = data.join("postgres");
    tokio::task::spawn_blocking(move || {
        pg::stop_leftover(&bin, &pgdata)?;
        pg::reset_password(&bin, &pgdata, &pw)
    })
    .await
    .map_err(|e| e.to_string())??;
    eprintln!("gtm desktop: new keys made; the database opens with them");
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        h.request_restart();
    });
    Ok(json!({ "ok": true }))
}

/// The bundled Postgres folder (GTM_PG_DIR for development).
fn pg_bin() -> PathBuf {
    std::env::var_os("GTM_PG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| resource("postgres"))
}

const SECRET_KEYS: [&str; 7] = [
    "DB_PASSWORD",
    "ABM_SECRET_KEY",
    "ABM_TAG_SECRET",
    "GEN_KEYS_SECRET",
    "SHARED_SALT",
    "CONNECTIONS_SECRET_KEY",
    "X_TOKEN_KEY",
];

/// Everything after the window opens: the database, the migrations, then the server and the worker.
struct Boot {
    pg_dir: PathBuf,
    data: PathBuf,
    pg_port: u16,
    password: String,
    /// A problem found before the window opened (keys, the data folder): shown instead of starting.
    early: Option<Screen>,
    logs: PathBuf,
    backup_folder: PathBuf,
    secrets: Value,
    listener: std::net::TcpListener,
    bridge: Option<(std::net::TcpListener, ai::Bridge)>,
    public: Option<std::net::TcpListener>,
    rx: watch::Receiver<bool>,
    /// The worker's own stop (it goes first: quit.rs).
    rx_worker: watch::Receiver<bool>,
    keep: Arc<Mutex<Option<Running>>>,
    base: String,
    t0: Instant,
}

impl Boot {
    fn put(&self, f: impl FnOnce(&mut Running)) {
        if let Ok(mut g) = self.keep.lock()
            && let Some(r) = g.as_mut()
        {
            f(r);
        }
    }

    /// The address to open, or the screen that says what went wrong and what to do.
    async fn run(self) -> Result<String, Screen> {
        if let Some(s) = self.early.clone() {
            return Err(s);
        }
        let db = pg::start(pg::Start {
            bin: self.pg_dir.clone(),
            data: self.data.join("postgres"),
            port: self.pg_port,
            password: self.password.clone(),
            logs: self.logs.join("postgres"),
        })
        .await
        .map_err(|e| match e {
            // The keys don't open this database (never "click Always Allow": that isn't what's wrong).
            pg::StartError::WrongKey => {
                Screen::keys_missing("The saved key doesn't open the database.")
            }
            pg::StartError::Other(m) => {
                Screen::start_failed(&format!("The database didn't start: {m}"))
            }
        })?;
        eprintln!(
            "gtm desktop: database on port {} after {} ms",
            db.port,
            self.t0.elapsed().as_millis()
        );
        self.put(|r| r.pg = Some(db));
        let url = std::env::var("DATABASE_URL").unwrap_or_default();
        let dir = PathBuf::from(std::env::var("MIGRATIONS_DIR").unwrap_or_default());
        let backup_db = backup::Db {
            pg_port: self.pg_port,
            password: self.password.clone(),
            data: self.data.join("postgres"),
        };
        let made = upgrade::run(
            &url,
            &dir,
            || async {
                backup::backup_for(
                    &self.data,
                    &backup_db,
                    &self.backup_folder,
                    &self.secrets,
                    backup::Reason::BeforeUpdate,
                )
                .await
                .map(|(d, _, _)| d)
            },
            || async { gtm_server::migrate().await.map_err(|e| e.to_string()) },
        )
        .await
        .map_err(|p| Screen::from_upgrade(&p))?;
        if let Some(d) = made {
            eprintln!("gtm desktop: backed up before the update: {}", d.display());
        }
        eprintln!(
            "gtm desktop: migrations done after {} ms",
            self.t0.elapsed().as_millis()
        );
        let fail = |e: &dyn std::fmt::Display| Screen::start_failed(&e.to_string());
        let pool = gtm_db::connect(&url, gtm_db::SERVER_POOL)
            .await
            .map_err(|e| fail(&e))?;
        // After a restore: what may already have gone out waits for a yes, before anything can send. When
        // that doesn't work the app opens all the same, and nothing goes out until it does.
        gtm_areas::restored::open(&pool, &self.data.join("postgres").join(restored::NOTE)).await;
        let listener =
            tokio::net::TcpListener::from_std(self.listener.try_clone().map_err(|e| fail(&e))?)
                .map_err(|e| fail(&e))?;
        let mut public_task = None;
        if let Some(l) = self.public.as_ref() {
            let l = tokio::net::TcpListener::from_std(l.try_clone().map_err(|e| fail(&e))?)
                .map_err(|e| fail(&e))?;
            let (pool, base, rx4) = (pool.clone(), self.base.clone(), self.rx.clone());
            public_task = Some(tauri::async_runtime::spawn(async move {
                if let Err(e) = gtm_server::serve_public(l, Some(pool), base, stopped(rx4)).await {
                    eprintln!("public port: {e}");
                }
            }));
        }
        let rx1 = self.rx.clone();
        let server = tauri::async_runtime::spawn(async move {
            if let Err(e) = gtm_server::serve(listener, "off", Some(pool), stopped(rx1)).await {
                eprintln!("server: {e}");
            }
        });
        let rx2 = self.rx_worker.clone();
        let worker = tauri::async_runtime::spawn(async move {
            if let Err(e) = gtm_server::worker::supervise(stopped(rx2)).await {
                eprintln!("worker: {e}");
            }
        });
        let mut servers = vec![("app", server)];
        servers.extend(public_task.map(|t| ("public port", t)));
        if let Some((l, b)) = self.bridge.as_ref() {
            let l = tokio::net::TcpListener::from_std(l.try_clone().map_err(|e| fail(&e))?)
                .map_err(|e| fail(&e))?;
            let (router, rx3) = (ai::router(b.clone()), self.rx.clone());
            // Claude Code started ahead, so the first chat message doesn't wait for it.
            let warm = b.clone();
            tauri::async_runtime::spawn(async move { warm.warm_up().await });
            let bridge = tauri::async_runtime::spawn(async move {
                if let Err(e) = axum::serve(l, router)
                    .with_graceful_shutdown(stopped(rx3))
                    .await
                {
                    eprintln!("ai bridge: {e}");
                }
            });
            servers.push(("ai bridge", bridge));
        }
        self.put(|r| {
            r.parts.worker = Some(worker);
            r.parts.servers = servers;
        });
        eprintln!(
            "gtm desktop: app on {} after {} ms",
            self.base,
            self.t0.elapsed().as_millis()
        );
        // The window opens the pairing page with this launch's code (in the #, never sent to a server log): it signs
        // the owner in and goes on to /agent.
        Ok(format!(
            "{}/auth/pair#code={}",
            self.base,
            std::env::var("PAIR_CODE").unwrap_or_default()
        ))
    }
}

/// The smoke check's look at window.gtmDesktop (GTM_SMOKE_BRIDGE), in steps (a hidden window's timers may not run): the
/// calls, then the words on the Settings dialog, then on its Backups tab. Each answer goes in the address's #.
const BRIDGE_PROBE: [&str; 3] = [
    r#"(async () => {
  const d = window.gtmDesktop; if (!d) { location.hash = "no-gtmDesktop"; return; }
  location.hash = "started";
  const out = {}; const err = (e) => "error: " + (e && e.message || e);
  try { out.ai = (await d.ai.list(true)).map((a) => [a.id, a.installed ? "found" : "missing", a.signedIn ? "signed in" : "signed out", a.version, a.models.length + " models"].join(" ")); } catch (e) { out.ai = err(e); }
  try { const b = await d.backup.status(); out.backup = { local: b.local, auto: b.auto, count: b.count, folder: !!b.folder }; } catch (e) { out.backup = err(e); }
  try { const t = await d.tunnel.status(); out.tunnel = t.state + " · port " + t.port + " · local " + t.local; } catch (e) { out.tunnel = err(e); }
  try { await d.useServer("https://x.example", "c"); out.server = "resolved"; } catch (e) { out.server = err(e); }
  try { await d.ai.setKey("openrouter", "x"); out.key = "resolved"; } catch (e) { out.key = err(e); }
  out.asksOnServer = d.asksOnServer;
  location.hash = "p=" + encodeURIComponent(JSON.stringify(out));
})()"#,
    r#"(() => { const g = document.querySelector('[role=dialog][aria-label=Settings]'); location.hash = "p=" + encodeURIComponent(JSON.stringify(g ? g.innerText.replace(/\s+/g, " ").slice(0, 1500) : "no settings dialog")); const b = g && g.querySelector('button[aria-label="Backups"]'); if (b) b.click(); })()"#,
    r#"(() => { const g = document.querySelector('[role=dialog][aria-label=Settings]'); location.hash = "p=" + encodeURIComponent(JSON.stringify(g ? g.innerText.replace(/\s+/g, " ").slice(0, 1500) : "no settings dialog")); })()"#,
];

fn footprint_mb() -> String {
    std::process::Command::new("footprint")
        .arg(std::process::id().to_string())
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout).lines().find_map(|l| {
                l.split("Footprint:")
                    .nth(1)
                    .map(|v| v.trim().split(" (").next().unwrap_or("").to_owned())
            })
        })
        .unwrap_or_else(|| "?".into())
}

/// The app's data folder was picked for this run (a test run's own folder): no single-instance plugin, logs there.
fn own_data_folder() -> bool {
    std::env::args().any(|a| a.starts_with("--data="))
        || std::env::var_os("GTM_DESKTOP_DATA").is_some()
}

/// A test build driven by a walk script (GTM_WALK_PAIR, debug builds only, as `pair` below): never a window, a native
/// dialog or a focus steal over the person's screen.
fn walk_test() -> bool {
    cfg!(debug_assertions) && std::env::var("GTM_WALK_PAIR").is_ok_and(|c| c.len() >= 16)
}

/// A stop from outside (SIGTERM from `kill`, a log-out or a service manager; SIGINT from Ctrl-C in a terminal) ends
/// like Quit: `exit(0)`, so `RunEvent::Exit` drains the worker and stops Postgres through `pg_ctl` (never left running).
fn stop_on_signal(h: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let (Ok(mut term), Ok(mut int)) = (
                signal(SignalKind::terminate()),
                signal(SignalKind::interrupt()),
            ) else {
                return;
            };
            let name = tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = int.recv() => "SIGINT",
            };
            eprintln!("gtm desktop: {name}: stopping as Quit does");
        }
        #[cfg(not(unix))]
        if tokio::signal::ctrl_c().await.is_err() {
            return;
        }
        h.exit(0);
    });
}

/// A second copy of the app on the same data folder: with the usual folder the single-instance plugin hands the click
/// to the first copy and this one ends before its window; otherwise a short message, then it quits. Nothing in the
/// data folder is touched.
fn second_copy(context: tauri::Context<tauri::Wry>, data: &std::path::Path) -> ! {
    #[cfg(target_os = "macos")]
    if !own_data_folder() {
        frozen_copy(&context.config().identifier, data);
    }
    let mut b = tauri::Builder::default();
    if !own_data_folder() {
        b = b.plugin(tauri_plugin_single_instance::init(|_, _, _| {}));
    }
    let app = b
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let h = app.handle().clone();
            std::thread::spawn(move || {
                use tauri_plugin_dialog::DialogExt;
                h.dialog()
                    .message("GTM Engineers is already open. Find it in the menu bar.")
                    .title("GTM Engineers")
                    .blocking_show();
                h.exit(0);
            });
            Ok(())
        })
        .build(context)
        .unwrap_or_else(|e| fail(&e.to_string()));
    app.run(|_, _| {});
    std::process::exit(0)
}

/// The usual folder's first copy is asked to come forward. When it does, this one ends; when it's frozen, the person
/// is told and can restart it (before, a click on the icon did nothing at all). Returns only when nobody is listening.
#[cfg(target_os = "macos")]
fn frozen_copy(identifier: &str, data: &std::path::Path) {
    use std::io::Write;
    use std::time::{Duration, SystemTime};
    // The single-instance plugin's own socket and message: folder, arguments.
    let socket = format!("/tmp/{}_si.sock", identifier.replace(['.', '-'], "_"));
    let ask = || {
        std::os::unix::net::UnixStream::connect(&socket)
            .and_then(|mut s| s.write_all(b"/\0\0GTM Engineers"))
            .is_ok()
    };
    loop {
        // One second back: the file's time may be coarser than the clock.
        let asked = SystemTime::now() - Duration::from_secs(1);
        if !ask() {
            return;
        }
        if instance::came_forward(data, asked, Duration::from_secs(8)) {
            std::process::exit(0);
        }
        let Some(pid) = instance::holder(data) else {
            return;
        };
        let restart = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "button returned of (display dialog \"GTM Engineers is open but not responding. Your work is saved.\" with title \"GTM Engineers\" buttons {\"Keep waiting\", \"Restart it\"} default button \"Restart it\")",
            ])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "Restart it");
        if !restart {
            std::process::exit(0);
        }
        // Asked to stop first; forced only when it doesn't. The next start puts the database right, as after a crash.
        let send = |sig: libc::c_int| {
            // SAFETY: a plain signal to the process that wrote itself down as holding this folder.
            unsafe { libc::kill(pid.cast_signed(), sig) };
        };
        let gone = |tries: u32| {
            (0..tries).any(|_| {
                std::thread::sleep(Duration::from_millis(250));
                // SAFETY: signal 0 only asks whether the process is there.
                unsafe { libc::kill(pid.cast_signed(), 0) != 0 }
            })
        };
        // The holder may have changed while the question was open: only ever the same one.
        if instance::holder(data) != Some(pid) {
            continue;
        }
        send(libc::SIGTERM);
        if !gone(40) {
            send(libc::SIGKILL);
            gone(20);
        }
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        std::process::exit(0);
    }
}

/// The AI bridge alone, no window, database or server (`--bridge-only --data=<folder>`, port and key from
/// GTM_BRIDGE_PORT / GTM_BRIDGE_TOKEN): the walks run the app's real one-run path (this bridge starting Claude Code /
/// Codex, here the fake CLIs on PATH) against the built server.
fn bridge_only() -> ! {
    let data = std::env::args()
        .find_map(|a| a.strip_prefix("--data=").map(PathBuf::from))
        .unwrap_or_else(|| fail("--bridge-only needs --data=<folder>"));
    let token = std::env::var("GTM_BRIDGE_TOKEN").unwrap_or_default();
    if token.len() < 16 {
        fail("--bridge-only needs GTM_BRIDGE_TOKEN (16+ characters)");
    }
    let port: u16 = std::env::var("GTM_BRIDGE_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let rt = tokio::runtime::Runtime::new().unwrap_or_else(|e| fail(&e.to_string()));
    rt.block_on(async move {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .unwrap_or_else(|e| fail(&e.to_string()));
        let at = l.local_addr().map(|a| a.port()).unwrap_or(port);
        eprintln!("gtm desktop: ai bridge ready on http://127.0.0.1:{at}/v1");
        if let Err(e) = axum::serve(l, ai::router(ai::Bridge::new(token, data))).await {
            fail(&e.to_string());
        }
    });
    std::process::exit(0)
}

/// Tells the page whether the window is full screen: no window buttons there, so no room left for them (bridge.rs).
#[cfg(target_os = "macos")]
fn full_screen(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let on = w.is_fullscreen().unwrap_or(false);
        let _ = w.eval(format!(
            "document.documentElement.classList.toggle('gtm-full', {on})"
        ));
    }
}

fn main() {
    if std::env::args().any(|a| a == "--bridge-only") {
        bridge_only();
    }
    let t0 = Instant::now();
    let smoke = std::env::args().any(|a| a == "--smoke");
    // Start at login opens the app in the menu bar only.
    // A walk test build (GTM_WALK_PAIR) runs as quietly as Start at login: no window, no native dialogs.
    let hidden = std::env::args().any(|a| a == "--hidden") || walk_test();
    let data = data_dir();
    // For checks: take this data folder's keys out of the keychain.
    if std::env::args().any(|a| a == "--forget-keys") {
        match keys::forget(&data) {
            Ok(()) => std::process::exit(0),
            Err(e) => fail(&e),
        }
    }
    // The app's bundled settings (made once: the second copy's short run uses them too).
    let context = tauri::generate_context!();
    // One copy per data folder, before anything touches it (instance.rs).
    let _lock = match instance::take(&data) {
        Ok(l) => l,
        Err(instance::Taken::ByAnother) => second_copy(context, &data),
        Err(instance::Taken::Failed(e)) => fail(&format!("can't use {}: {e}", data.display())),
    };
    let log_dir = logs::dir(IDENTIFIER, own_data_folder().then_some(data.as_path()));
    logs::capture(&log_dir);
    if let Ok(mut g) = recover::LOG_DIR.lock() {
        *g = Some(log_dir.clone());
    }
    if std::fs::create_dir_all(data.join("files")).is_err() {
        fail(&format!("can't make {}", data.display()));
    }
    if let Some(s) = backup::synced(&data) {
        eprintln!(
            "gtm desktop: warning: the data folder is in {s}; syncing a live database can damage it"
        );
    }
    let pg_dir = pg_bin();
    pgtools::set_dir(&pg_dir); // backups run only the bundled pg_dump / pg_restore
    let mut early: Option<Screen> = None;
    if let Err(e) = pg::stop_leftover(&pg_dir, &data.join("postgres")) {
        early = Some(Screen::folder_busy(&e));
    }
    let mut s = read_secrets(&data);
    if smoke {
        eprintln!("gtm desktop: keys in {}", keys::place(&data));
    }
    // A restore the app was in the middle of (power cut, crash) is finished or undone, then a restore chosen before a
    // restart runs, with the database stopped. Database, files and keys are one step: keys that can't be saved stop
    // the app here with a clear screen (the restore is kept and finishes on the next try), never only a log line.
    let (restored, restore_note) = if early.is_none() {
        let save = |theirs: &Value| keys::set_checked(&data, "secrets", theirs.clone());
        match backups::resume_restore(&data, &s, &save) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("gtm desktop: {e}");
                early = Some(Screen::restore_unfinished(&e));
                (None, None)
            }
        }
    } else {
        (None, None)
    };
    if let Some(theirs) = restored {
        s = theirs;
    }
    match key_state(&data, &s, keys::refused()) {
        Keys::Ok => match fill_keys(&data, s.clone()) {
            Ok(v) => s = v,
            Err(e) => early = early.or_else(|| Some(Screen::start_failed(&e))),
        },
        Keys::Locked => early = early.or_else(|| Some(Screen::keys_locked())),
        Keys::Missing => {
            eprintln!(
                "gtm desktop: the data folder has a database but its keys are missing; making none"
            );
            early =
                early.or_else(|| Some(Screen::keys_missing("No saved key for this data folder.")));
        }
    }
    for k in SECRET_KEYS {
        logs::register_secret(s[k].as_str().unwrap_or_default());
    }
    let password = s["DB_PASSWORD"].as_str().unwrap_or_default().to_owned();
    let config = data.join("desktop.json");
    let mut saved = std::fs::read_to_string(&config)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let saved_port = |v: &Value, k: &str| v[k].as_u64().and_then(|p| u16::try_from(p).ok());
    // The database's port stays the same between launches when it's free (never 5432).
    let pg_port = pg::pick_port(saved_port(&saved, "pg_port"))
        .unwrap_or_else(|| fail("no free port for the database"));
    // The app's address stays the same between launches when it can (sign-in return addresses are registered with it).
    let listener = saved_port(&saved, "port")
        .and_then(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok())
        .or_else(|| {
            pg::free_port(3471).and_then(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok())
        })
        .unwrap_or_else(|| fail("no free port for the app"));
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    // The public port (what the tunnel points at) keeps its number, so the Cloudflare setting stays right.
    let public_port = saved_port(&saved, "public_port")
        .or_else(|| pg::free_port(3491))
        .unwrap_or(3491);
    saved["port"] = json!(port);
    saved["pg_port"] = json!(pg_port);
    saved["public_port"] = json!(public_port);
    let _ = std::fs::write(&config, saved.to_string());
    let backup_folder = backups::folder_in(&data, &saved);
    // Crash reports: only a build with a crash-report address, only once turned on in Settings (crash.rs).
    let _crash = crash::init(saved["crash_reports"] == true, env!("CARGO_PKG_VERSION"));
    // This launch's token: the window sends it with every change; nothing else on this computer can (guard.rs).
    // Test builds only: a walk script that signs in with GTM_WALK_PAIR also needs this token (GTM_WALK_LAUNCH).
    let launch = std::env::var("GTM_WALK_LAUNCH")
        .ok()
        .filter(|c| cfg!(debug_assertions) && c.len() >= 16)
        .unwrap_or_else(random);
    logs::register_secret(&launch);
    bridge::set_launch(&launch);
    let migrations = std::env::var_os("GTM_MIGRATIONS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| resource("migrations"));
    let base = format!("http://127.0.0.1:{port}");
    // The public address, when it's set up and on: the app's address becomes it, and the public port opens.
    let public_url = tunnel::public_url(&saved, &data);
    let public = public_url.as_ref().and_then(|_| {
        match std::net::TcpListener::bind(("127.0.0.1", public_port)) {
            Ok(l) => {
                let _ = l.set_nonblocking(true);
                Some(l)
            }
            Err(e) => {
                eprintln!("gtm desktop: public port {public_port}: {e}");
                None
            }
        }
    });
    let tunnel = tunnel::Tunnel::new(data.clone());
    let tunnel_on = public.is_some();
    let tunnel_at_exit = tunnel.clone();
    // The person's own AI (Claude Code, Codex, Antigravity, OpenCode, an OpenRouter key) behind the server's one AI API; GTM_DESKTOP_AI=off leaves writing off.
    let bridge = (std::env::var("GTM_DESKTOP_AI").as_deref() != Ok("off"))
        .then(|| std::net::TcpListener::bind(("127.0.0.1", 0)).ok())
        .flatten()
        .map(|l| (l, ai::Bridge::new(random(), data.clone())));
    // Test builds only: a walk script can sign in with a code it sets (GTM_WALK_PAIR). Release builds ignore it.
    let pair = std::env::var("GTM_WALK_PAIR")
        .ok()
        .filter(|c| cfg!(debug_assertions) && c.len() >= 16)
        .unwrap_or_else(random);
    let mut env: Vec<(String, String)> = vec![
        ("DATABASE_URL".into(), pg::url(pg_port, &password)),
        (
            "APP_URL".into(),
            public_url
                .clone()
                .filter(|_| public.is_some())
                .unwrap_or_else(|| base.clone()),
        ),
        ("PORT".into(), port.to_string()),
        ("SCREENS".into(), "rust".into()),
        ("RUST_ROUTES".into(), "all".into()),
        ("UPSTREAM".into(), "off".into()),
        ("NODE_ENV".into(), "production".into()),
        (
            "UPLOADS_DIR".into(),
            data.join("files").display().to_string(),
        ),
        ("MIGRATIONS_DIR".into(), migrations.display().to_string()),
        // Our own sign-in, as the app's desktop/local.js: the owner (ADMIN_EMAILS) signs this window in with a pairing
        // code made for this launch (PAIR_CODE), no email needed.
        ("AUTH_MODE".into(), "local".into()),
        ("APP_MODE".into(), "live".into()),
        ("ADMIN_EMAILS".into(), OWNER.into()),
        ("PAIR_CODE".into(), pair.clone()),
        ("DESKTOP_LAUNCH_TOKEN".into(), launch.clone()),
        ("COMPANY_NAME".into(), "My company".into()),
        ("DESKTOP_LOCAL".into(), "1".into()),
        ("GTM_DESKTOP".into(), "1".into()),
    ];
    if own_data_folder() {
        // A second copy on its own data folder: its own sign-in cookie, or it would sign the person's real app out.
        env.push(("GTM_SID_COOKIE".into(), format!("gtm_sid_{port}")));
    }
    logs::register_secret(&pair);
    if let Some((l, b)) = bridge.as_ref() {
        logs::register_secret(b.token());
        let p = l.local_addr().map(|a| a.port()).unwrap_or(0);
        env.push(("AI_BASE_URL".into(), format!("http://127.0.0.1:{p}/v1")));
        env.push(("AI_API_KEY".into(), b.token().to_owned()));
        env.push(("AI_MODEL".into(), "auto".into()));
        env.push(("AI_MODEL_FAST".into(), "auto-fast".into()));
        let _ = l.set_nonblocking(true);
    }
    for k in [
        "ABM_SECRET_KEY",
        "ABM_TAG_SECRET",
        "GEN_KEYS_SECRET",
        "SHARED_SALT",
        "CONNECTIONS_SECRET_KEY",
        "X_TOKEN_KEY",
    ] {
        env.push((k.into(), s[k].as_str().unwrap_or_default().to_owned()));
    }
    env.push(("GTM_RUN_MODE".into(), "desktop".into()));
    for (k, v) in env {
        // SAFETY: still single-threaded here (no runtime, no Tauri yet), so changing the environment is sound.
        unsafe { std::env::set_var(k, v) };
    }
    // The app is live: sample and recorded answers are never on, even if the shell that opened it set them.
    for k in ["PROVIDER_MODE", "WRITER"] {
        if std::env::var(k).as_deref() == Ok("mock") {
            // SAFETY: as above, still single-threaded.
            unsafe { std::env::remove_var(k) };
        }
    }
    // Anonymous usage counts stay off when turned off in the menu (desktop.json "telemetry": false).
    let usage_on = std::fs::read_to_string(data.join("desktop.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["telemetry"].as_bool())
        .unwrap_or(true);
    gtm_server::telemetry::set_enabled(usage_on);
    let running: Arc<Mutex<Option<Running>>> = Arc::new(Mutex::new(None));
    let keep = running.clone();
    let mut builder = tauri::Builder::default();
    // Registered first: a second launch (usual data folder) brings this copy's window forward instead (instance.rs
    // keeps the data folder to one copy whatever happens).
    if !own_data_folder() {
        let folder = data.clone();
        builder = builder.plugin(tauri_plugin_single_instance::init(move |app, _, _| {
            tray::show(app);
            let folder = folder.clone();
            let _ = app.run_on_main_thread(move || instance::answered(&folder));
        }));
    }
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        // ⌥Space opens the menu bar panel from anywhere (quick.rs); registered in setup, where a taken key is only logged.
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _, e| {
            if e.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                quick::toggle(app, None);
            }
        }).build())
        .invoke_handler(tauri::generate_handler![
            tunnel::tunnel_status,
            tunnel::tunnel_save,
            tunnel::tunnel_set_on,
            tunnel::tunnel_install,
            bridge::desk_notify,
            bridge::desk_start_at_login,
            bridge::desk_server_use,
            bridge::desk_backup_status,
            bridge::desk_backup_pick_folder,
            bridge::desk_backup_set_auto,
            bridge::desk_backup_now,
            bridge::desk_backup_show_code,
            bridge::desk_backup_restore,
            bridge::desk_backup_list,
            bridge::desk_backup_export,
            bridge::desk_diagnostics,
            bridge::desk_crash_reports,
            bridge::desk_alive,
            recover::desk_recover,
            bridge::desk_ai_list,
            bridge::desk_ai_login,
            bridge::desk_ai_install,
            bridge::desk_ai_set_key,
            bridge::desk_ai_remove_key,
            bridge::desk_ai_set_choice,
            bridge::desk_ai_ask,
            bridge::desk_set_lang,
            quick::desk_quick_report,
            quick::desk_open_main,
            quick::desk_quick_hide
        ])
        .on_window_event(|w, e| {
            // The menu bar panel goes when it loses focus, like a menu (quick.rs).
            if w.label() == quick::LABEL {
                if let tauri::WindowEvent::Focused(false) = e {
                    quick::on_blur(w.app_handle());
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    quick::hide(w.app_handle());
                }
                return;
            }
            // The site reader's window just closes.
            if w.label() == reader::LABEL {
                return;
            }
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::Resized(_) = e
                && w.label() == "main"
            {
                full_screen(w.app_handle());
            }
            if let tauri::WindowEvent::Focused(on) = e {
                recover::focused(*on);
            }
            // Closing the window keeps the agents working from the menu bar; Quit stops them.
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                tray::hide(w.app_handle());
            }
        })
        .setup(move |app| {
            stop_on_signal(app.handle().clone());
            login::init(app.handle());
            tray::make(app.handle(), config.clone())?;
            // A click on one of our notifications opens the menu bar panel on that card (quick.rs).
            {
                use tauri_plugin_notification::NotificationExt;
                let h = app.handle().clone();
                let _ = app.notification().on_action(move |a| quick::on_notification_action(&h, a));
            }
            if smoke {
                eprintln!("gtm desktop: version {}", app.package_info().version);
                // A restarted smoke run has no terminal: leave a line in the data folder too.
                let _ = std::fs::create_dir_all(data_dir());
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("smoke.log")) {
                    use std::io::Write;
                    let _ = writeln!(f, "version {} started", app.package_info().version);
                }
            }
            app.manage(tunnel::Ctx { tunnel: tunnel.clone(), port: public_port, data: data.clone() });
            {
                let (h, t) = (app.handle().clone(), tunnel.clone());
                std::thread::spawn(move || loop {
                    tray::set_tunnel(&h, &t.line(&tray::config(&h)));
                    std::thread::sleep(Duration::from_secs(5));
                });
            }
            app.manage(backups::Ctx {
                data: data.clone(),
                secrets: s.clone(),
                db: backup::Db { pg_port, password: password.clone(), data: data.join("postgres") },
            });
            if let Some(note) = restore_note.clone().filter(|_| !walk_test()) {
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    use tauri_plugin_dialog::DialogExt;
                    h.dialog().message(note).title("GTM Engineers").blocking_show();
                });
            }
            // window.gtmDesktop for the app's own pages (bridge.rs): the desktop forms of Your AI, Backups, Public address.
            app.manage(bridge::Ctx {
                base: base.clone(),
                data: data.clone(),
                ai: bridge.as_ref().map(|b| b.1.clone()),
                picked: Mutex::new(None),
                list: Mutex::new(None),
            });
            app.manage(quick::Quick::new(base.clone(), quick::notified_from(&tray::config(app.handle()))));
            bridge::allow(app.handle(), &base)?;
            menu::make(app.handle())?;
            // Mac only: on Windows Alt+Space is the window menu.
            if cfg!(target_os = "macos") {
                use tauri_plugin_global_shortcut::GlobalShortcutExt;
                if let Err(e) = app.global_shortcut().register("Alt+Space") {
                    eprintln!("gtm desktop: ⌥Space is taken by another app ({e}); the menu bar icon still opens the panel");
                }
            }
            quick::schedule(app.handle());
            if smoke {
                eprintln!("gtm desktop: menu bar icon ready");
            }
            if hidden {
                tray::hide(app.handle());
            }
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("GTM Engineers")
                .inner_size(1280.0, 820.0)
                // Never smaller than the desktop layout: under 1024 wide the screens switch to the phone app.
                .min_inner_size(1100.0, 700.0)
                // Files dropped on the window go to the page (the chat attaches them); the shell took them and did nothing.
                .disable_drag_drop_handler()
                // Links to other sites (new tabs, window.open) open in the person's browser; the app's own pages stay.
                .on_new_window(move |url, _| {
                    if url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(port) {
                        tauri::webview::NewWindowResponse::Allow
                    } else {
                        open_in_browser(url.as_str());
                        tauri::webview::NewWindowResponse::Deny
                    }
                })
                // The window never leaves the app (security plan, hole 3): see `nav_allowed`; a page from elsewhere that
                // still starts loading in the window is sent back below (on_page_load).
                .on_navigation(move |url| nav_allowed(url, port))
                .initialization_script(bridge::script(&base))
                .visible(!smoke && !hidden)
                .on_page_load({
                    let (handle, loaded, base) = (app.handle().clone(), Arc::new(Mutex::new(false)), base.clone());
                    // GTM_DESKTOP_OPEN=<path> (checks): once signed in (at /agent), go there, e.g. /agent?settings=ai.
                    let open_once = Arc::new(Mutex::new(std::env::var("GTM_DESKTOP_OPEN").ok().filter(|p| p.starts_with('/'))));
                    // The last app page shown, to go back to when a link tried to take the window to another site.
                    let last_good: Arc<Mutex<Option<tauri::Url>>> = Arc::new(Mutex::new(None));
                    // When the window was last signed back in by itself.
                    let paired: Arc<Mutex<Option<std::time::Instant>>> = Arc::new(Mutex::new(None));
                    move |w, p| {
                        #[cfg(target_os = "macos")]
                        full_screen(w.app_handle());
                        // The app on this Mac has one person and no email: a lost session is signed in again with this
                        // launch's code, never a sign-in form. Once in 10 seconds, so it can't go round in circles.
                        if own_page(p.url(), port) && p.url().scheme() == "http" && sign_in_page(p.url().path()) {
                            if p.event() == PageLoadEvent::Finished
                                && let Ok(mut last) = paired.lock()
                                && last.is_none_or(|t| t.elapsed().as_secs() >= 10)
                                && let Ok(u) = format!("{base}/auth/pair#code={}", std::env::var("PAIR_CODE").unwrap_or_default()).parse()
                            {
                                *last = Some(std::time::Instant::now());
                                eprintln!("gtm desktop: the window's sign-in was gone; signed in again");
                                let _ = w.navigate(u);
                            }
                            return;
                        }
                        if own_page(p.url(), port) {
                            if p.event() == PageLoadEvent::Finished && p.url().scheme() == "http" && let Ok(mut g) = last_good.lock() {
                                *g = Some(p.url().clone());
                                recover::page_loaded(p.url());
                                disk::show_banner(&w);
                            }
                            // The start page: the problem screen set before it was ready, if any.
                            if p.event() == PageLoadEvent::Finished && p.url().scheme() != "http"
                                && let Some(main) = w.app_handle().get_webview_window("main")
                            {
                                    recover::on_start_loaded(&main);
                            }
                        } else if p.event() == PageLoadEvent::Started && matches!(p.url().scheme(), "http" | "https") {
                            open_in_browser(p.url().as_str());
                            let back = last_good.lock().ok().and_then(|g| g.clone()).or_else(|| format!("{base}/agent").parse().ok());
                            if let Some(u) = back {
                                let _ = w.navigate(u);
                            }
                            return;
                        }
                        // Signed in (an app page, not the sign-in): the menu bar panel may load now (quick.rs).
                        if p.event() == PageLoadEvent::Finished
                            && p.url().port() == Some(port)
                            && p.url().path().starts_with("/agent")
                            && !p.url().path().starts_with("/agent/sign-in")
                            && !p.url().path().starts_with("/agent/start")
                        {
                            quick::set_ready(w.app_handle());
                        }
                        if p.event() == PageLoadEvent::Finished
                            && p.url().port() == Some(port)
                            && p.url().path() == "/agent"
                            && let Some(path) = open_once.lock().ok().and_then(|mut o| o.take())
                            && let Ok(u) = format!("{base}{path}").parse()
                        {
                            let _ = w.navigate(u);
                        }
                        if p.event() == PageLoadEvent::Finished
                            && p.url().port() == Some(port)
                            && let Ok(mut l) = loaded.lock()
                            && !*l
                        {
                            *l = true;
                            // Never the part after # (the pairing code).
                            let mut shown = p.url().clone();
                            shown.set_fragment(None);
                            eprintln!("gtm desktop: page loaded after {} ms ({shown})", t0.elapsed().as_millis());
                            if smoke {
                                let (h, b) = (handle.clone(), base.clone());
                                tauri::async_runtime::spawn(async move {
                                    let ok = tokio::net::TcpStream::connect(b.trim_start_matches("http://")).await.is_ok();
                                    // GTM_SMOKE_SECS: how long to stay up after the page loads (checks against the running app).
                                    let secs = std::env::var("GTM_SMOKE_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
                                    tokio::time::sleep(Duration::from_secs(secs)).await;
                                    eprintln!("gtm desktop: server reachable {ok}; app footprint {} (pid {})", footprint_mb(), std::process::id());
                                    // GTM_SMOKE_BRIDGE=1: window.gtmDesktop from the app's page (bridge.rs): what each part answers, and
                                    // the words on the Settings dialog when one is open (GTM_DESKTOP_OPEN=/agent?settings=ai).
                                    if std::env::var_os("GTM_SMOKE_BRIDGE").is_some() {
                                        for (i, probe) in BRIDGE_PROBE.iter().enumerate() {
                                            if let Some(w) = h.get_webview_window("main") {
                                                let _ = w.eval(*probe);
                                            }
                                            tokio::time::sleep(Duration::from_secs(if i == 0 { 15 } else { 4 })).await;
                                            let got = h.get_webview_window("main").and_then(|w| w.url().ok()).map(|u| format!("{} {}", u.path(), u.fragment().unwrap_or_default())).unwrap_or_default();
                                            eprintln!("gtm desktop: bridge probe {i} {got}");
                                        }
                                    }
                                    // GTM_SMOKE_IPC=1: try a command from each window; the Public address window may, and the main
                                    // window only from the app's own pages (bridge.rs).
                                    if std::env::var_os("GTM_SMOKE_IPC").is_some() {
                                        tunnel::open_window(&h);
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                        let probe = "(window.__TAURI__ ? (location.hash = 'global-tauri-exposed') : window.__TAURI_INTERNALS__ ? window.__TAURI_INTERNALS__.invoke('tunnel_status').then(r => location.hash = 'ok-' + (r.service || ''), e => location.hash = 'refused-' + encodeURIComponent(String(e)).slice(0, 80)) : (location.hash = 'no-bridge'))";
                                        for label in ["main", "tunnel"] {
                                            if let Some(w) = h.get_webview_window(label) {
                                                let _ = w.eval(probe);
                                            }
                                        }
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                        for label in ["main", "tunnel"] {
                                            let got = h.get_webview_window(label).and_then(|w| w.url().ok()).and_then(|u| u.fragment().map(str::to_owned)).unwrap_or_default();
                                            eprintln!("gtm desktop: ipc from {label}: {got}");
                                        }
                                        // The content rules (security plan, hole 3): an inline script and eval are refused on an app page.
                                        let main_hash = |h: &tauri::AppHandle| h.get_webview_window("main").and_then(|w| w.url().ok()).map(|u| format!("{}{}", u.path(), u.fragment().map(|f| format!(" #{f}")).unwrap_or_default())).unwrap_or_default();
                                        if let Some(w) = h.get_webview_window("main") {
                                            let _ = w.eval("(() => { const s = document.createElement('script'); s.textContent = 'window.__cspInline = 1'; document.head.appendChild(s); let ev = 'blocked'; try { (0, eval)('1'); ev = 'ran'; } catch (e) { /* refused */ } setTimeout(() => { location.hash = 'csp-inline-' + (window.__cspInline ? 'ran' : 'blocked') + '-eval-' + ev; }, 300); })()");
                                        }
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                        eprintln!("gtm desktop: csp on {}", main_hash(&h));
                                        // The window never leaves the app: another site opens outside and the window comes back; file: is refused.
                                        for to in ["https://example.com/", "file:///etc/hosts"] {
                                            if let Some(w) = h.get_webview_window("main") {
                                                let _ = w.eval(format!("location.href = {}", Value::from(to)));
                                            }
                                            tokio::time::sleep(Duration::from_secs(4)).await;
                                            eprintln!("gtm desktop: navigate to {to}: window on {}", h.get_webview_window("main").and_then(|w| w.url().ok()).map(|u| format!("{}://{}{}", u.scheme(), u.host_str().unwrap_or_default(), u.path())).unwrap_or_default());
                                        }
                                    }
                                    // GTM_SMOKE_QUICK=1: the menu bar panel end to end. The same calls the icon click, ⌥Space and a
                                    // notification (or the Dock right after one) make; macOS's own clicks need a person or UI scripting.
                                    if std::env::var_os("GTM_SMOKE_QUICK").is_some() {
                                        use tauri_plugin_global_shortcut::GlobalShortcutExt;
                                        eprintln!("gtm desktop: quick: icon {}, ⌥Space registered {}", h.tray_by_id("main").is_some(), h.global_shortcut().is_registered("Alt+Space"));
                                        // Have the agents look now (a new company's first brief), as the half-hourly pass would.
                                        if let Some(w) = h.get_webview_window("main") {
                                            let _ = w.eval("fetch('/api/a/chief.suggestionsRun', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' })");
                                        }
                                        tokio::time::sleep(Duration::from_secs(6)).await;
                                        if let Some(w) = h.get_webview_window(quick::LABEL) {
                                            let _ = w.eval("window.dispatchEvent(new Event('gtm:poll'))");
                                        }
                                        tokio::time::sleep(Duration::from_secs(6)).await;
                                        let report = |what: &str| {
                                            let (v, t, n, l) = quick::smoke_state(&h);
                                            eprintln!("gtm desktop: quick: {what}: showing {v}; notified {n:?}; last {l:?}; says \"{t}\"");
                                        };
                                        report("before");
                                        // The icon's click (left button up), with a rect like the menu bar's.
                                        let hh = h.clone();
                                        let _ = h.run_on_main_thread(move || quick::toggle(&hh, Some((2400.0, 0.0, 44.0, 48.0))));
                                        tokio::time::sleep(Duration::from_secs(4)).await;
                                        quick::smoke_read(&h);
                                        tokio::time::sleep(Duration::from_secs(1)).await;
                                        report("icon click");
                                        let hh = h.clone();
                                        let _ = h.run_on_main_thread(move || quick::toggle(&hh, Some((2400.0, 0.0, 44.0, 48.0))));
                                        tokio::time::sleep(Duration::from_millis(800)).await;
                                        report("icon click again");
                                        // ⌥Space: the registered shortcut's handler.
                                        tokio::time::sleep(Duration::from_millis(500)).await;
                                        let hh = h.clone();
                                        let _ = h.run_on_main_thread(move || quick::toggle(&hh, None));
                                        tokio::time::sleep(Duration::from_secs(2)).await;
                                        report("⌥Space");
                                        let hh = h.clone();
                                        let _ = h.run_on_main_thread(move || quick::hide(&hh));
                                        tokio::time::sleep(Duration::from_secs(1)).await;
                                        // The Dock icon within a minute of a notification (the fallback a click on it also uses).
                                        let hh = h.clone();
                                        let (tx, rx) = tokio::sync::oneshot::channel();
                                        let _ = h.run_on_main_thread(move || { let _ = tx.send(quick::opened_after_notification(&hh)); });
                                        let opened = rx.await.unwrap_or(false);
                                        tokio::time::sleep(Duration::from_secs(3)).await;
                                        quick::smoke_read(&h);
                                        tokio::time::sleep(Duration::from_secs(1)).await;
                                        report(&format!("Dock after notification (opened {opened})"));
                                    }
                                    if let Some(t) = h.try_state::<tunnel::Ctx>() {
                                        let st = t.tunnel.status(&tray::config(&h), t.port);
                                        eprintln!("gtm desktop: tunnel {} ({})", st["state"], st["error"]);
                                    }
                                    h.exit(0);
                                });
                            }
                        }
                    }
                });
            // One merged title bar on the Mac: the screens run up to the top, the window buttons sit over the
            // sidebar's top edge (the page leaves room and a drag strip, bridge.rs).
            #[cfg(target_os = "macos")]
            let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
            let window = builder.build()?;
            if let Ok(u) = window.url() {
                recover::set_start(u);
            }
            let (stop, rx) = watch::channel(false);
            let (stop_worker, rx_worker) = watch::channel(false);
            *keep.lock().map_err(|_| "lock")? = Some(Running {
                parts: quit::Parts { stop_worker, stop, worker: None, servers: vec![] },
                pg: None,
            });
            listener.set_nonblocking(true)?;
            let handle = app.handle().clone();
            let base_watch = base.clone();
            let ai_bridge = bridge.as_ref().map(|b| b.1.clone());
            let tunnel_boot = tunnel.clone();
            let boot_secrets = s.clone();
            let check_password = password.clone();
            let boot = Boot { pg_dir, data, pg_port, password, early, logs: log_dir, backup_folder, secrets: boot_secrets, listener,
                bridge,
                public, rx, rx_worker, keep: keep.clone(), base: base.clone(), t0 };
            // Its own thread with block_on: the start-up future holds sqlx futures that rustc can't prove Send when
            // spawned (rust#102211); the server and the worker it starts are spawned on the runtime as usual.
            std::thread::spawn(move || {
                let status = |t: &str| {
                    if let Some(tr) = handle.try_state::<tray::Tray>() {
                        tr.set_status(t);
                    }
                };
                match tauri::async_runtime::block_on(boot.run()) {
                    Ok(url) => {
                        status("Running");
                        recover::running();
                        recover::watch(&handle, base_watch.clone());
                        disk::watch(&handle);
                        if walk_test() {
                            // No dialog over the person's screen: the code goes to the data folder only.
                            backups::code_to_file(&handle);
                        }
                        if !walk_test() {
                            update::schedule(&handle);
                        }
                        if tunnel_on {
                            tunnel_boot.start();
                            if smoke {
                                eprintln!("gtm desktop: public port {public_port} open, tunnel starting");
                            }
                        }
                        if let Some(b) = ai_bridge.clone() {
                            let h = handle.clone();
                            // Which AI is ready, now and every minute (it changes when the person signs in).
                            std::thread::spawn(move || {
                                loop {
                                    let rows = tauri::async_runtime::block_on(b.rows(true));
                                    let line = match rows.iter().find(|r| r.installed && r.signed_in) {
                                        Some(r) if r.engine.is_key() => format!("AI: {} (your key)", r.name),
                                        Some(r) => format!("AI: {} on your plan", r.name),
                                        None => "AI: none ready (sign in below)".into(),
                                    };
                                    if smoke {
                                        eprintln!("gtm desktop: {line}");
                                    }
                                    tray::set_ai(&h, &line);
                                    std::thread::sleep(Duration::from_secs(60));
                                }
                            });
                        }
                        backups::schedule(&handle);
                        if !walk_test() {
                            reader::start(&handle);
                            reader::check(&handle, pg::url(pg_port, &check_password));
                        }
                        if let Ok(u) = url.parse() {
                            let _ = window.navigate(u);
                        }
                    }
                    Err(screen) => {
                        eprintln!("gtm desktop: {}: {} {}", screen.kind, screen.title, screen.detail);
                        status("Stopped: see the window");
                        if smoke {
                            handle.exit(1);
                        }
                        // Never a blank window or developer text: what happened and buttons that do something.
                        recover::show(&window, &screen);
                        tray::show(&handle);
                    }
                }
            });
            Ok(())
        })
        .build(context)
        .unwrap_or_else(|e| fail(&e.to_string()));
    app.run(move |app, event| {
        // A click on the Dock icon brings the window back.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event
            && !quick::opened_after_notification(app)
        {
            tray::show(app);
        }
        if let RunEvent::Exit = event {
            let t = Instant::now();
            // Gone from the screen first: the rest takes a second or so and needs nobody to watch it.
            for w in app.webview_windows().values() {
                let _ = w.hide();
            }
            eprintln!(
                "gtm desktop: quitting (window closed in {} ms)",
                t.elapsed().as_millis()
            );
            tunnel_at_exit.stop();
            ai::release_warm();
            if let Some(r) = running.lock().ok().and_then(|mut g| g.take()) {
                let late = quit::stop(r.parts);
                if !late.is_empty() {
                    eprintln!(
                        "gtm desktop: not waited for any longer: {}",
                        late.join(", ")
                    );
                }
                ai::stop_all();
                let app_ms = t.elapsed().as_millis();
                if let Some(mut db) = r.pg {
                    db.stop();
                }
                eprintln!(
                    "gtm desktop: server and worker stopped in {app_ms} ms, database in {} ms",
                    t.elapsed().as_millis() - app_ms
                );
            }
            logs::flush();
        }
    });
}

#[cfg(test)]
mod main_regressions_test;
