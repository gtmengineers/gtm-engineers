//! Disk space on the data folder's disk, checked at launch and hourly (main.rs). Under 2 GB the window shows a warning;
//! under 500 MB agents stop taking new work (`gtm_jobs::set_paused`) and the banner says why, until there is room
//! again. Postgres's WAL is capped too (`pg.rs`), so a busy day can't fill the disk on its own.

use std::path::Path;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

static STATE: AtomicU8 = AtomicU8::new(0);
static FREE: AtomicU64 = AtomicU64::new(u64::MAX);

pub const LOW: u64 = 2 * 1024 * 1024 * 1024;
pub const CRITICAL: u64 = 500 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Level {
    Fine,
    Low,
    Critical,
}

pub fn level(free: u64) -> Level {
    if free < CRITICAL {
        Level::Critical
    } else if free < LOW {
        Level::Low
    } else {
        Level::Fine
    }
}

/// Free bytes for this user on the disk that holds `p` (None: the system wouldn't say).
#[cfg(unix)]
pub fn free_bytes(p: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    // SAFETY: `c` is a NUL-terminated path that lives across the call; `st` is a plain struct the call fills in.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    #[allow(clippy::unnecessary_cast)]
    (r == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

#[cfg(windows)]
pub fn free_bytes(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = p
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free: u64 = 0;
    // SAFETY: `wide` is a NUL-terminated UTF-16 path that lives across the call; the other outputs may be null.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

fn code(l: Level) -> u8 {
    match l {
        Level::Fine => 0,
        Level::Low => 1,
        Level::Critical => 2,
    }
}

/// The banner's words for a level (None: no banner).
pub fn banner_text(l: Level, free: u64) -> Option<String> {
    match l {
        Level::Fine => None,
        Level::Low => Some(format!(
            "Your disk is nearly full ({} free). Free up some space so your agents keep working.",
            human(free)
        )),
        Level::Critical => Some(format!(
            "Your disk is almost full ({} free). Agents are paused until you free up some space.",
            human(free)
        )),
    }
}

/// Look once: pause or resume the agents, update the banner, say it when it gets worse.
fn check(app: &AppHandle) {
    let Some(data) = app
        .try_state::<crate::backups::Ctx>()
        .map(|c| c.data.clone())
    else {
        return;
    };
    let Some(free) = free_bytes(&data) else {
        return;
    };
    let l = level(free);
    gtm_jobs::set_paused(l == Level::Critical);
    FREE.store(free, Ordering::SeqCst);
    let was = STATE.swap(code(l), Ordering::SeqCst);
    if was != code(l) {
        eprintln!("gtm desktop: disk: {} free ({l:?})", human(free));
        if let Some(w) = app.get_webview_window("main") {
            show_banner(&w);
        }
        if code(l) > was
            && let Some(t) = banner_text(l, free)
        {
            use tauri_plugin_notification::NotificationExt;
            let _ = app
                .notification()
                .builder()
                .title("GTM Engineers")
                .body(t)
                .show();
        }
    }
}

/// At launch, then hourly (every 5 minutes while agents are paused, so they resume soon after space is freed).
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            check(&app);
            let wait = if STATE.load(Ordering::SeqCst) == 2 {
                300
            } else {
                3600
            };
            std::thread::sleep(Duration::from_secs(wait));
        }
    });
}

/// Put the banner on the window's page (again after each page load), or take it away.
pub fn show_banner(w: &WebviewWindow) {
    let l = match STATE.load(Ordering::SeqCst) {
        2 => Level::Critical,
        1 => Level::Low,
        _ => Level::Fine,
    };
    let text = banner_text(l, FREE.load(Ordering::SeqCst));
    let _ = w.eval(format!(
        "(() => {{ const old = document.getElementById('gtm-disk-banner'); if (old) old.remove(); const t = {}; if (!t) return; \
         const b = document.createElement('div'); b.id = 'gtm-disk-banner'; b.setAttribute('role', 'alert'); b.textContent = t; \
         b.style.cssText = 'position:fixed;left:50%;bottom:16px;transform:translateX(-50%);z-index:2147483646;max-width:640px;\
         padding:10px 16px;border-radius:12px;font:13px/1.4 system-ui;box-shadow:0 4px 16px rgba(0,0,0,.18);' + ({} ? \
         'background:#b91c1c;color:#fff' : 'background:#fde68a;color:#1c1917'); \
         (document.body || document.documentElement).appendChild(b); }})()",
        serde_json::Value::from(text),
        l == Level::Critical
    ));
}

/// "1.4 GB" for a message.
pub fn human(b: u64) -> String {
    let gb = b as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{} MB", b / (1024 * 1024))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_this_disk() {
        assert_eq!(level(10 * LOW), Level::Fine);
        assert_eq!(level(LOW - 1), Level::Low);
        assert_eq!(level(CRITICAL - 1), Level::Critical);
        assert!(free_bytes(&std::env::temp_dir()).is_some_and(|b| b > 0));
        assert_eq!(human(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
        assert_eq!(human(300 * 1024 * 1024), "300 MB");
        assert!(banner_text(Level::Fine, LOW).is_none());
        assert!(banner_text(Level::Critical, CRITICAL - 1).is_some_and(|t| t.contains("paused")));
    }
}
