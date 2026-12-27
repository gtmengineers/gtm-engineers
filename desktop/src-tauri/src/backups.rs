//! Backups in the menu bar menu (Electron's backup IPC, without a screen yet): Back up now, Back up every day (on unless
//! turned off; checked two minutes after start, then hourly), Show the backup code, Open the backups folder, and Restore
//! a backup…. A restore is written down as pending and the app restarts: it runs at the next start, before the
//! database does (`resume_restore`). Settings sit in desktop.json under "backup": { folder, last, auto, error }.

use crate::backup;
use crate::tray;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

pub struct Ctx {
    pub data: PathBuf,
    pub secrets: Value,
    pub db: backup::Db,
}

pub(crate) const PENDING: &str = "restore-pending.json";

/// Save the pending restore request (it holds the only copy of a typed backup code): written whole beside it, synced,
/// renamed over it, the folder synced, this user only. A full disk or a crash keeps the old request whole.
pub(crate) fn write_pending(data: &Path, request: &Value) -> Result<(), String> {
    crate::durable::write_atomic(&data.join(PENDING), request.to_string().as_bytes())
        .map_err(|e| e.to_string())
}

pub(crate) fn folder(app: &AppHandle) -> PathBuf {
    let data = app
        .try_state::<Ctx>()
        .map(|c| c.data.clone())
        .unwrap_or_default();
    folder_in(&data, &tray::config(app))
}

/// The backups folder: the person's pick (desktop.json), else backups/ in the data folder.
pub fn folder_in(data: &Path, cfg: &Value) -> PathBuf {
    cfg["backup"]["folder"]
        .as_str()
        .filter(|f| !f.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| backup::default_folder(data))
}

pub(crate) fn save(app: &AppHandle, patch: Value) {
    let mut c = tray::config(app);
    if !c["backup"].is_object() {
        c["backup"] = json!({});
    }
    if let (Some(b), Some(p)) = (c["backup"].as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            if v.is_null() {
                b.remove(k);
            } else {
                b.insert(k.clone(), v.clone());
            }
        }
    }
    tray::write_config(app, &c);
}

/// "Backed up 20 Dec 06:40", "Backup failed: …" or "No backup yet", for the menu.
pub fn line(cfg: &Value) -> String {
    let b = &cfg["backup"];
    if let Some(e) = b["error"].as_str() {
        return format!("Backup failed: {e}");
    }
    match b["last"]
        .as_str()
        .and_then(|l| chrono::DateTime::parse_from_rfc3339(l).ok())
    {
        Some(t) => format!(
            "Backed up {}",
            t.with_timezone(&chrono::Local).format("%-d %b %H:%M")
        ),
        None => "No backup yet".into(),
    }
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

/// Run a backup now (on its own thread: the copy holds sqlx futures, rust#102211).
fn run(app: &AppHandle, told: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(ctx) = app.try_state::<Ctx>() else {
            return;
        };
        if backup::is_busy() {
            if told {
                say(&app, "A backup is already running.", false);
            }
            return;
        }
        tray::set_backup(&app, "Backing up…");
        let reason = if told {
            backup::Reason::Manual
        } else {
            backup::Reason::Daily
        };
        let res = tauri::async_runtime::block_on(backup::backup_for(
            &ctx.data,
            &ctx.db,
            &folder(&app),
            &ctx.secrets,
            reason,
        ));
        match res {
            Ok((dir, made, bytes)) => {
                save(&app, json!({ "last": made, "error": null }));
                eprintln!(
                    "gtm desktop: backup done ({} MB) {}",
                    bytes / 1_000_000,
                    dir.display()
                );
            }
            Err(e) => {
                save(&app, json!({ "error": e }));
                eprintln!("gtm desktop: backup failed: {e}");
                if told {
                    say(&app, &format!("The backup failed: {e}"), true);
                } else {
                    // A background failure is said out loud, not only in the menu.
                    use tauri_plugin_notification::NotificationExt;
                    let _ = app
                        .notification()
                        .builder()
                        .title("The daily backup didn't work")
                        .body(format!("{e}. Open Settings › Backups to try again."))
                        .show();
                }
            }
        }
        tray::set_backup(&app, &line(&tray::config(&app)));
    });
}

/// The daily backup: two minutes after start (GTM_BACKUP_FIRST_SECS to change), then checked hourly.
pub fn schedule(app: &AppHandle) {
    let app = app.clone();
    let first = std::env::var("GTM_BACKUP_FIRST_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(first));
        let mut told: Option<std::time::Instant> = None;
        loop {
            if backup::due(&tray::config(&app)) {
                run(&app, false);
            }
            // No good backup for 3 days: said once a day, not only in the menu.
            if stale(&tray::config(&app))
                && told.is_none_or(|t| t.elapsed() > Duration::from_secs(24 * 3600))
            {
                told = Some(std::time::Instant::now());
                use tauri_plugin_notification::NotificationExt;
                let _ = app
                    .notification()
                    .builder()
                    .title("No backup for 3 days")
                    .body("Open Settings › Backups to back up now. Keep a copy off this computer too.")
                    .show();
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

/// Automatic backups are on but the last good one is over 3 days old (or there's none after a day of use).
pub fn stale(cfg: &Value) -> bool {
    let b = &cfg["backup"];
    if b["auto"] == false {
        return false;
    }
    match b["last"]
        .as_str()
        .and_then(|l| chrono::DateTime::parse_from_rfc3339(l).ok())
    {
        Some(t) => chrono::Utc::now().signed_duration_since(t).num_days() >= 3,
        None => b["error"].is_string(),
    }
}

/// The backup code, shown once after setup with "I saved it" (and Copy): backups made on this computer can't be
/// opened anywhere else without it. Asked again at each start until confirmed (desktop.json "code_confirmed").
pub fn confirm_code_once(app: &AppHandle) {
    if tray::config(app)["code_confirmed"] == true {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        let Some(data) = app.try_state::<Ctx>().map(|c| c.data.clone()) else {
            return;
        };
        let code = match backup::code(&data) {
            Ok(c) => c,
            Err(e) => return eprintln!("gtm desktop: backup code: {e}"),
        };
        loop {
            let saved = app
                .dialog()
                .message(format!(
                    "Save your backup code\n\n{code}\n\nYou'll need it to restore your data on another computer or after a \
                     reset. Keep it in a password manager or on paper, not only on this computer."
                ))
                .title("GTM Engineers")
                .buttons(MessageDialogButtons::OkCancelCustom(
                    "I saved it".into(),
                    "Copy code".into(),
                ))
                .blocking_show();
            if saved {
                let mut c = tray::config(&app);
                c["code_confirmed"] = json!(true);
                tray::write_config(&app, &c);
                return;
            }
            copy(&code);
        }
    });
}

/// Walk test builds (no dialogs): the backup code written to `backup-code.txt` in the data folder, owner-only.
pub fn code_to_file(app: &AppHandle) {
    let Some(data) = app.try_state::<Ctx>().map(|c| c.data.clone()) else {
        return;
    };
    match backup::code(&data) {
        Ok(code) => {
            let file = data.join("backup-code.txt");
            if let Err(e) = std::fs::write(&file, format!("{code}\n")) {
                eprintln!("gtm desktop: backup code: {e}");
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
            }
        }
        Err(e) => eprintln!("gtm desktop: backup code: {e}"),
    }
}

fn open_folder(p: &Path) {
    let _ = std::fs::create_dir_all(p);
    let cmd = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

fn copy(text: &str) {
    use std::io::Write;
    let cmd = if cfg!(target_os = "macos") {
        "pbcopy"
    } else if cfg!(windows) {
        "clip"
    } else {
        return;
    };
    if let Ok(mut c) = std::process::Command::new(cmd)
        .stdin(std::process::Stdio::piped())
        .spawn()
    {
        if let Some(i) = c.stdin.as_mut() {
            let _ = i.write_all(text.as_bytes());
        }
        let _ = c.wait();
    }
}

/// The code for a backup made with other secrets. A Mac asks in a small box; elsewhere this waits for the Settings screen.
fn ask_code() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = std::process::Command::new("osascript")
        .args([
            "-e",
            "text returned of (display dialog \"This backup was made on another computer. Enter its backup code:\" default answer \"\" with title \"GTM Engineers\" buttons {\"Cancel\", \"Continue\"} default button \"Continue\")",
        ])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn restore(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(ctx) = app.try_state::<Ctx>() else {
            return;
        };
        let Some(dir) = app
            .dialog()
            .file()
            .set_title("Choose a backup")
            .set_directory(folder(&app))
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
        else {
            return;
        };
        let look = match backup::inspect(&ctx.data, Some(&ctx.secrets), &dir) {
            Ok(l) => l,
            Err(e) => return say(&app, &e, true),
        };
        let mut code = String::new();
        if look.needs_code {
            let Some(c) = ask_code() else {
                if !cfg!(target_os = "macos") {
                    say(
                        &app,
                        "This backup was made on another computer. Open Settings › Backups and click Restore from a backup… to enter its backup code.",
                        true,
                    );
                }
                return;
            };
            if let Err(e) = backup::check_code(&dir, &c) {
                return say(&app, &e, true);
            }
            code = c;
        }
        if backup::is_busy() {
            return say(&app, "A backup is running; try again in a minute.", true);
        }
        let made = chrono::DateTime::parse_from_rfc3339(&look.made)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%-d %b %Y %H:%M")
                    .to_string()
            })
            .unwrap_or(look.made);
        let yes = app
            .dialog()
            .message(format!("Restore the backup from {made}?\n\nIt replaces everything in the app now. The app restarts."))
            .title("GTM Engineers")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom("Restore".into(), "Cancel".into()))
            .blocking_show();
        if !yes {
            return;
        }
        let pending = json!({ "dir": dir, "code": code });
        if write_pending(&ctx.data, &pending).is_err() {
            return say(
                &app,
                "Couldn't start the restore. Nothing was changed.",
                true,
            );
        }
        app.request_restart();
    });
}

/// At start, with the database stopped: finish a restore the app was in the middle of, then put back a backup chosen
/// before the restart. Database, files and keys are one step: the pending request (with its code) and the backup's
/// sealed keys stay on disk until `save` has stored the keys for sure, so a crash at any point is finished at the next
/// start. Returns the secrets to use and what to tell the person; Err (the keys couldn't be saved) must stop the app
/// with a clear screen: the data is restored, its keys wait for the next try.
pub fn resume_restore(
    data: &Path,
    secrets: &Value,
    save: &dyn Fn(&Value) -> Result<(), String>,
) -> Result<(Option<Value>, Option<String>), String> {
    let file = data.join(PENDING);
    let pending: Option<Value> = std::fs::read_to_string(&file)
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap_or_default());
    let code = pending
        .as_ref()
        .and_then(|p| p["code"].as_str())
        .unwrap_or_default()
        .to_owned();
    // A restore that had started switching live data and can't be finished stops the app here: the request and its
    // code stay, and the next start finishes it. Never given up, never started over.
    match backup::finish_interrupted(data) {
        Ok(backup::Recovery::Clean) => {}
        Ok(backup::Recovery::Done(n) | backup::Recovery::KeysNext(n)) => {
            eprintln!("gtm desktop: {n}")
        }
        Err(e) => {
            return Err(format!(
                "The restore stopped part way: {e}. Nothing is lost: it finishes when the app starts again."
            ));
        }
    }
    let keys_saved = |theirs: &Value| -> Result<(), String> {
        backup::crash_point("before-save");
        save(theirs).map_err(|e| {
            format!("The backup was put back, but its keys couldn't be saved to this computer's keychain: {e}")
        })?;
        backup::crash_point("saved");
        // Saved for sure: the request says so before anything is cleared (a crash now only tidies up next time). Written
        // whole or not at all: until then the request with its code is kept as it was.
        write_pending(data, &json!({ "done": true }))
            .map_err(|e| format!("The backup was restored, but finishing it failed: {e}"))?;
        backup::crash_point("marked");
        backup::restore_keys_saved(data)?;
        backup::crash_point("cleaned");
        let _ = crate::durable::remove_file(&file);
        Ok(())
    };
    // Done, keys saved: only the tidying up was left.
    if pending.as_ref().is_some_and(|p| p["done"] == true) {
        backup::restore_keys_saved(data)?;
        let _ = crate::durable::remove_file(&file);
        return Ok((None, Some("The backup was restored.".into())));
    }
    // Database and files are in place, the keys still to save.
    if backup::keys_outstanding(data) {
        let theirs = backup::kept_keys(data, &code).map_err(|e| {
            format!("The backup was put back, but its keys couldn't be opened: {e}")
        })?;
        keys_saved(&theirs)?;
        return Ok((Some(theirs), Some("The backup was restored.".into())));
    }
    // Anything else still journaled had started switching: never start the app on it.
    if backup::restore_in_progress(data) && backup::switching(data) {
        return Err(
            "The restore stopped part way. Nothing is lost: it finishes when the app starts again."
                .into(),
        );
    }
    let Some(mut p) = pending else {
        return Ok((None, None));
    };
    // Giving up and starting over are only for a restore that hasn't changed live data: an old copy still waiting to
    // be cleared is tried again next start, the request kept.
    if backup::restore_in_progress(data) {
        return Ok((
            None,
            Some("Couldn't restore the backup yet: an earlier copy is still being cleared. It tries again when the app starts again.".into()),
        ));
    }
    // A restore that keeps dying part way (say, the disk is full) is given up after 3 tries, saying so.
    let tries = p["tries"].as_u64().unwrap_or(0);
    if tries >= 3 {
        let _ = std::fs::remove_file(&file);
        return Ok((
            None,
            Some(
                "Couldn't restore the backup: it stopped part way 3 times. Nothing was changed."
                    .into(),
            ),
        ));
    }
    p["tries"] = json!(tries + 1);
    // Never rewritten in place: a full disk here must not cut the request (and the code in it) short.
    if write_pending(data, &p).is_err() {
        return Ok((
            None,
            Some("Couldn't restore the backup: its request couldn't be updated. Nothing was changed.".into()),
        ));
    }
    let dir = PathBuf::from(p["dir"].as_str().unwrap_or_default());
    match backup::restore(data, Some(secrets), &dir, &code) {
        Ok(Some(theirs)) => {
            eprintln!("gtm desktop: restored {}", dir.display());
            keys_saved(&theirs)?;
            Ok((Some(theirs), Some("The backup was restored.".into())))
        }
        Ok(None) => {
            eprintln!("gtm desktop: restored {}", dir.display());
            let _ = std::fs::remove_file(&file);
            Ok((None, Some("The backup was restored.".into())))
        }
        // Failed after it had started changing things: the request stays, and the next start finishes it.
        Err(e) if backup::restore_in_progress(data) => Err(format!(
            "The restore stopped part way: {e}. Nothing is lost: it finishes when the app starts again."
        )),
        Err(e) => {
            eprintln!("gtm desktop: restore failed: {e}");
            let _ = std::fs::remove_file(&file);
            Ok((
                None,
                Some(format!(
                    "Couldn't restore the backup: {e}. Nothing was changed."
                )),
            ))
        }
    }
}

/// The menu's backup items.
pub fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "backup_now" => run(app, true),
        "backup_auto" => {
            let on = tray::config(app)["backup"]["auto"] != false;
            save(app, json!({ "auto": !on }));
        }
        "backup_code" => {
            let Some(ctx) = app.try_state::<Ctx>() else {
                return;
            };
            let app = app.clone();
            let data = ctx.data.clone();
            std::thread::spawn(move || match backup::code(&data) {
                Ok(c) => {
                    let copy_it = app
                        .dialog()
                        .message(format!("Your backup code:\n\n{c}\n\nKeep it somewhere other than this computer. It's needed to restore these backups on another computer."))
                        .title("GTM Engineers")
                        .buttons(MessageDialogButtons::OkCancelCustom("Copy".into(), "Done".into()))
                        .blocking_show();
                    if copy_it {
                        copy(&c);
                    }
                }
                Err(e) => say(&app, &e, true),
            });
        }
        "backup_folder" => open_folder(&folder(app)),
        "backup_restore" => restore(app),
        _ => {}
    }
}

#[cfg(test)]
#[path = "backups_regressions_test.rs"]
mod regressions_test;
