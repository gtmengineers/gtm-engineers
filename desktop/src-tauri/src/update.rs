//! Updates (stage 7.3g): Tauri's updater reads `latest.json` (the newest version, and for each platform the download
//! and its signature), checks the signature against the public key in the app, installs, and the app restarts (the
//! Exit handler stops the server, the worker and Postgres first). `requireSignedVersion` is on, so an old release
//! can't be served as an "update" to force a downgrade.
//!
//! Off until the owner's key is made (`tauri signer generate`, kept in two places) and its public half and the
//! `latest.json` address (R2) go in tauri.conf.json `plugins.updater`. Checked 10 minutes after start, then daily,
//! and from the menu (Check for updates…). For checks, in debug builds or ones built with `--features update-overrides`
//! only (never a release: an environment setting must not be able to point updates at another server or key):
//! GTM_UPDATE_PUBKEY and GTM_UPDATE_URL stand in for the config, GTM_UPDATE_AUTO=1 installs without asking.
//! GTM_UPDATE_FIRST_SECS changes the first wait.

use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// The environment may stand in for the update settings only in test builds.
const OVERRIDES: bool = cfg!(debug_assertions) || cfg!(feature = "update-overrides");

/// A test build's stand-in setting; None in a release build, whatever is set.
fn test_env(k: &str) -> Option<String> {
    OVERRIDES.then(|| std::env::var(k).ok()).flatten()
}

/// The public key: the config's (a test build: GTM_UPDATE_PUBKEY first). None = updates off.
pub fn pubkey(app: &AppHandle) -> Option<String> {
    test_env("GTM_UPDATE_PUBKEY")
        .or_else(|| {
            app.config()
                .plugins
                .0
                .get("updater")
                .and_then(|u| u["pubkey"].as_str())
                .map(str::to_owned)
        })
        .filter(|k| !k.trim().is_empty())
}

fn say(app: &AppHandle, text: &str, error: bool) {
    let kind = if error {
        MessageDialogKind::Error
    } else {
        MessageDialogKind::Info
    };
    app.dialog()
        .message(text)
        .title("GTM Engineers")
        .kind(kind)
        .blocking_show();
}

async fn check(app: &AppHandle, told: bool) -> Result<(), String> {
    let Some(key) = pubkey(app) else {
        if told {
            say(app, "Updates aren't set up in this build.", false);
        }
        return Ok(());
    };
    let mut b = app.updater_builder().pubkey(key);
    if let Some(u) = test_env("GTM_UPDATE_URL") {
        b = b
            .endpoints(vec![u.parse().map_err(|e| format!("GTM_UPDATE_URL: {e}"))?])
            .map_err(|e| e.to_string())?;
    }
    let updater = b.build().map_err(|e| e.to_string())?;
    let Some(up) = updater.check().await.map_err(|e| e.to_string())? else {
        eprintln!(
            "gtm desktop: no update ({} is the newest)",
            app.package_info().version
        );
        if told {
            say(
                app,
                &format!(
                    "You have the newest version ({}).",
                    app.package_info().version
                ),
                false,
            );
        }
        return Ok(());
    };
    eprintln!("gtm desktop: update {} found", up.version);
    let auto = test_env("GTM_UPDATE_AUTO").as_deref() == Some("1");
    let yes = auto
        || app
            .dialog()
            .message(format!("Version {} is ready (you have {}).\n\nInstall it now? The app restarts; scheduled work carries on after.", up.version, app.package_info().version))
            .title("GTM Engineers")
            .buttons(MessageDialogButtons::OkCancelCustom("Install and restart".into(), "Later".into()))
            .blocking_show();
    if !yes {
        return Ok(());
    }
    // Work running now: wait for it (up to 10 minutes), or install now and let it be handed back.
    if !ready_for_restart(app, auto).await {
        return Ok(());
    }
    let t = std::time::Instant::now();
    up.download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    eprintln!(
        "gtm desktop: update {} installed in {} ms, restarting",
        up.version,
        t.elapsed().as_millis()
    );
    app.request_restart();
    Ok(())
}

/// Before restarting for an update: nothing running, or the person says go ahead anyway. Running jobs are waited for
/// (up to 10 minutes, checked every 5 s); a restart mid-run hands them back for the next launch (interrupted chat
/// answers get Try again). Unsaved typing in the window is kept as a draft on this computer only while it stays open.
async fn ready_for_restart(app: &AppHandle, auto: bool) -> bool {
    let busy = gtm_server::worker::busy();
    if busy == 0 {
        return true;
    }
    if !auto {
        let wait = app
            .dialog()
            .message(format!(
                "{busy} job{} running now. Wait for {} to finish, then install? (Install now restarts at once; it starts again after the update.)",
                if busy == 1 { " is" } else { "s are" },
                if busy == 1 { "it" } else { "them" }
            ))
            .title("GTM Engineers")
            .buttons(MessageDialogButtons::OkCancelCustom("Wait, then install".into(), "Install now".into()))
            .blocking_show();
        if !wait {
            return true;
        }
    }
    for _ in 0..120 {
        if gtm_server::worker::busy() == 0 {
            return true;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    eprintln!("gtm desktop: update waited 10 minutes for running work; installing now");
    true
}

/// The worker's state on the menu bar: "Agents paused: restarting" while
/// it is getting over a database error or starting again; "Running" when it is back.
pub fn watch_worker(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last = "";
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let h = gtm_server::worker::health();
            if h != last {
                let line = match h {
                    "running" => "Running",
                    "restarting" => "Agents paused: restarting",
                    _ => "Agents stopped: quit and open the app again",
                };
                if let Some(tr) = app.try_state::<crate::tray::Tray>() {
                    tr.set_status(line);
                }
                last = h;
            }
        }
    });
}

/// From the menu: says what happened.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = tauri::async_runtime::block_on(check(&app, true)) {
            say(&app, &format!("Couldn't check for updates: {e}"), true);
        }
    });
}

/// In the background: shortly after start, then daily; quiet unless there's an update.
pub fn schedule(app: &AppHandle) {
    watch_worker(app);
    let app = app.clone();
    let first = std::env::var("GTM_UPDATE_FIRST_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(600);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(first));
        loop {
            if let Err(e) = tauri::async_runtime::block_on(check(&app, false)) {
                eprintln!("gtm desktop: update check: {e}");
            }
            std::thread::sleep(Duration::from_secs(24 * 3600));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_builds_ignore_the_environment() {
        // SAFETY: this test alone touches these names.
        unsafe { std::env::set_var("GTM_UPDATE_URL", "https://elsewhere.example/latest.json") };
        let got = super::test_env("GTM_UPDATE_URL");
        if cfg!(debug_assertions) || cfg!(feature = "update-overrides") {
            assert!(got.is_some());
        } else {
            assert!(got.is_none(), "a release build took GTM_UPDATE_URL");
        }
    }
}
