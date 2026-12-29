//! The menu bar icon (tray on Windows; stage 7.3d, Electron's `makeTray`). The agents keep working with the window
//! closed: the app stays here until Quit. Start at login opens it here without a window (`--hidden`); Keep the Mac awake
//! stops idle sleep so scheduled work runs on time (off unless turned on: it costs battery). A status line says whether
//! the app is starting, running or stopped with an error.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

pub struct Tray {
    status: MenuItem<tauri::Wry>,
    updates: MenuItem<tauri::Wry>,
    backup: MenuItem<tauri::Wry>,
    ai: MenuItem<tauri::Wry>,
    tunnel: MenuItem<tauri::Wry>,
    login: CheckMenuItem<tauri::Wry>,
    awake: Mutex<Option<std::process::Child>>,
    /// Windows: the system's "keep awake" request, held while on.
    #[cfg(windows)]
    awake_win: Mutex<Option<keepawake::KeepAwake>>,
    config: PathBuf,
}

fn read(config: &Path) -> Value {
    std::fs::read_to_string(config)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

/// desktop.json, as it is now.
pub fn config(app: &AppHandle) -> Value {
    app.try_state::<Tray>()
        .map(|t| read(&t.config))
        .unwrap_or_else(|| json!({}))
}

pub fn write_config(app: &AppHandle, v: &Value) {
    if let Some(t) = app.try_state::<Tray>() {
        let _ = std::fs::write(&t.config, v.to_string());
    }
}

pub fn set_tunnel(app: &AppHandle, text: &str) {
    if let Some(t) = app.try_state::<Tray>() {
        let _ = t.tunnel.set_text(text);
    }
}

pub fn set_ai(app: &AppHandle, text: &str) {
    if let Some(t) = app.try_state::<Tray>() {
        let _ = t.ai.set_text(text);
    }
}

pub fn set_backup(app: &AppHandle, text: &str) {
    if let Some(t) = app.try_state::<Tray>() {
        let _ = t.backup.set_text(text);
    }
}

/// Open (or bring back) the window, with its Dock icon.
pub fn show(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Close = hide: the window and the Dock icon go, the agents keep working.
pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

impl Tray {
    /// Keep the menu's tick in step when the first run turns Start at login on.
    pub fn set_login(&self, on: bool) {
        let _ = self.login.set_checked(on);
    }
    pub fn set_status(&self, text: &str) {
        let _ = self.status.set_text(text);
    }

    /// The updates line: what an update is doing now (greyed out meanwhile), or None for "Check for updates…".
    pub fn set_updates(&self, doing: Option<&str>) {
        let _ = self.updates.set_text(doing.unwrap_or("Check for updates…"));
        let _ = self.updates.set_enabled(doing.is_none());
    }

    /// Stops idle sleep while on (`caffeinate -i` tied to this process on a Mac; Windows' keep-awake request there).
    fn set_awake(&self, on: bool) {
        #[cfg(windows)]
        if let Ok(mut w) = self.awake_win.lock() {
            if on && w.is_none() {
                *w = keepawake::Builder::default()
                    .idle(true)
                    .reason("Scheduled work")
                    .app_name("GTM Engineers")
                    .app_reverse_domain("si.gtmengineers.desktop")
                    .create()
                    .ok();
            }
            if !on {
                *w = None;
            }
        }
        let Ok(mut a) = self.awake.lock() else { return };
        if on && a.is_none() && cfg!(target_os = "macos") {
            *a = std::process::Command::new("caffeinate")
                .args(["-i", "-w", &std::process::id().to_string()])
                .spawn()
                .ok();
        }
        if !on && let Some(mut c) = a.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Build it. `config` is the app's desktop.json (keeps "awake").
pub fn make(app: &AppHandle, config: PathBuf) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Starting…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open GTM Engineers", true, None::<&str>)?;
    let login_on = crate::login::on(app);
    let login =
        CheckMenuItem::with_id(app, "login", "Start at login", true, login_on, None::<&str>)?;
    let awake_on = read(&config)["awake"].as_bool().unwrap_or(false);
    let awake_label = if cfg!(target_os = "macos") {
        "Keep the Mac awake for scheduled work"
    } else {
        "Keep the computer awake for scheduled work"
    };
    let awake = CheckMenuItem::with_id(app, "awake", awake_label, true, awake_on, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit GTM Engineers", true, None::<&str>)?;
    let cfg = read(&config);
    let backup = MenuItem::with_id(
        app,
        "backup_line",
        crate::backups::line(&cfg),
        false,
        None::<&str>,
    )?;
    let backup_now = MenuItem::with_id(app, "backup_now", "Back up now", true, None::<&str>)?;
    let backup_auto = CheckMenuItem::with_id(
        app,
        "backup_auto",
        "Back up every day",
        true,
        cfg["backup"]["auto"] != false,
        None::<&str>,
    )?;
    let backup_code = MenuItem::with_id(
        app,
        "backup_code",
        "Show the backup code",
        true,
        None::<&str>,
    )?;
    let backup_folder = MenuItem::with_id(
        app,
        "backup_folder",
        "Open the backups folder",
        true,
        None::<&str>,
    )?;
    let backup_restore = MenuItem::with_id(
        app,
        "backup_restore",
        "Restore a backup…",
        true,
        None::<&str>,
    )?;
    let ai = MenuItem::with_id(app, "ai_line", "AI: checking…", false, None::<&str>)?;
    let ai_claude = MenuItem::with_id(
        app,
        "ai_claude",
        "Sign in to Claude Code…",
        true,
        None::<&str>,
    )?;
    let ai_codex = MenuItem::with_id(app, "ai_codex", "Sign in to Codex…", true, None::<&str>)?;
    let tunnel = MenuItem::with_id(
        app,
        "tunnel_line",
        "Public address: off",
        false,
        None::<&str>,
    )?;
    let tunnel_open = MenuItem::with_id(app, "tunnel_open", "Public address…", true, None::<&str>)?;
    let updates = MenuItem::with_id(
        app,
        "update_check",
        "Check for updates…",
        true,
        None::<&str>,
    )?;
    // Anonymous usage counts (gtm_telemetry): on unless turned off here; kept in desktop.json "telemetry".
    let usage_on = read(&config)["telemetry"].as_bool().unwrap_or(true);
    let usage = CheckMenuItem::with_id(
        app,
        "usage",
        "Share anonymous usage",
        true,
        usage_on,
        None::<&str>,
    )?;
    // As the owner's app has it (Open, Start at login, Keep awake, Quit), plus updates and the usage switch, which
    // have no other home. Backups, your AI and the public address live in Settings; their items are still made, so their lines keep updating if shown again.
    let _ = (
        &backup_now,
        &backup_auto,
        &backup_code,
        &backup_folder,
        &backup_restore,
        &ai_claude,
        &ai_codex,
        &tunnel_open,
    );
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &sep()?,
            &open,
            &sep()?,
            &login,
            &awake,
            &updates,
            &usage,
            &sep()?,
            &quit,
        ],
    )?;
    let state = Tray {
        status,
        updates: updates.clone(),
        backup,
        ai,
        tunnel,
        login: login.clone(),
        awake: Mutex::new(None),
        #[cfg(windows)]
        awake_win: Mutex::new(None),
        config: config.clone(),
    };
    state.set_awake(awake_on);
    app.manage(state);
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id("main")
        .icon_templated(icon)
        .tooltip("GTM Engineers")
        .menu(&menu)
        // Mac: a click opens the panel of today's suggestions (quick.rs), the menu is on the right button (or ⌃-click).
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|t, e| {
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
            let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = e
            else {
                return;
            };
            if cfg!(target_os = "macos") {
                let app = t.app_handle();
                let scale = app
                    .get_webview_window("main")
                    .and_then(|w| w.scale_factor().ok())
                    .unwrap_or(1.0);
                let (p, s) = (
                    rect.position.to_physical::<f64>(scale),
                    rect.size.to_physical::<f64>(scale),
                );
                crate::quick::toggle(app, Some((p.x, p.y, s.width, s.height)));
            } else {
                // Windows and Linux: a click on the icon opens the window (the menu is on the right button).
                show(t.app_handle());
            }
        })
        .on_menu_event(move |app, e| match e.id().as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            "login" => {
                if let Err(e) = crate::login::set(app, !crate::login::on(app)) {
                    eprintln!("gtm desktop: start at login: {e}");
                }
                let _ = login.set_checked(crate::login::on(app));
            }
            "awake" => {
                let on = awake.is_checked().unwrap_or(false);
                if let Some(t) = app.try_state::<Tray>() {
                    t.set_awake(on);
                    let mut c = read(&t.config);
                    c["awake"] = json!(on);
                    let _ = std::fs::write(&t.config, c.to_string());
                }
            }
            "usage" => {
                let on = usage.is_checked().unwrap_or(true);
                gtm_server::telemetry::set_enabled(on);
                if let Some(t) = app.try_state::<Tray>() {
                    let mut c = read(&t.config);
                    c["telemetry"] = json!(on);
                    let _ = std::fs::write(&t.config, c.to_string());
                }
            }
            "tunnel_open" => crate::tunnel::open_window(app),
            "update_check" => crate::update::check_now(app),
            "ai_claude" | "ai_codex" => {
                let e = if e.id().as_ref() == "ai_claude" {
                    crate::ai::Engine::Claude
                } else {
                    crate::ai::Engine::Codex
                };
                if let Err(m) = crate::ai::sign_in(e) {
                    set_ai(app, &m);
                }
            }
            other => crate::backups::on_menu(app, other),
        })
        .build(app)?;
    Ok(())
}
