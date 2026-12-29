//! Start at login. On the Mac this is a launch agent that names the app's bundle id, so macOS shows "GTM Engineers" in
//! its notice and in Login Items; without it, it shows the company the signature belongs to.

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use tauri::{AppHandle, Manager};

pub struct Login(AutoLaunch);

impl Login {
    pub fn on(&self) -> bool {
        self.0.is_enabled().unwrap_or(false)
    }
    pub fn set(&self, on: bool) -> Result<(), String> {
        if on {
            self.0.enable()
        } else {
            self.0.disable()
        }
        .map_err(|e| e.to_string())
    }
}

fn build(app: &AppHandle) -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut b = AutoLaunchBuilder::new();
    b.set_app_name(&app.package_info().name)
        .set_args(&["--hidden"]);
    #[cfg(target_os = "macos")]
    {
        let exe = exe.canonicalize().map_err(|e| e.to_string())?;
        b.set_app_path(&exe.display().to_string())
            .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
            .set_bundle_identifiers(&[app.config().identifier.as_str()]);
    }
    #[cfg(target_os = "linux")]
    {
        let image = app
            .env()
            .appimage
            .and_then(|p| p.to_str().map(str::to_owned));
        b.set_app_path(&image.unwrap_or_else(|| exe.display().to_string()));
    }
    #[cfg(windows)]
    b.set_app_path(&exe.display().to_string());
    b.build().map_err(|e| e.to_string())
}

/// Kept with the app. One switched on by an earlier version (no bundle id in its file) is written again.
pub fn init(app: &AppHandle) {
    let a = match build(app) {
        Ok(a) => a,
        Err(e) => return eprintln!("gtm desktop: start at login: {e}"),
    };
    let l = Login(a);
    #[cfg(target_os = "macos")]
    // Never from a check on its own data folder: it would point the person's Start at login at the test copy.
    if !crate::own_data_folder() && l.on() && !names_the_app(app) {
        let _ = l.set(true);
    }
    app.manage(l);
}

#[cfg(target_os = "macos")]
fn names_the_app(app: &AppHandle) -> bool {
    let Ok(home) = app.path().home_dir() else {
        return true;
    };
    let file = home
        .join("Library/LaunchAgents")
        .join(format!("{}.plist", app.package_info().name));
    std::fs::read_to_string(file).map_or(true, |t| t.contains(app.config().identifier.as_str()))
}

pub fn on(app: &AppHandle) -> bool {
    app.try_state::<Login>().is_some_and(|l| l.on())
}

pub fn set(app: &AppHandle, on: bool) -> Result<(), String> {
    app.try_state::<Login>()
        .ok_or("Start at login isn't available here")?
        .set(on)
}
