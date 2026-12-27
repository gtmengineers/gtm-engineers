//! Crash reports, opt-in. Only a build made with `--features crash-reports` and a crash-report address in
//! GTM_SENTRY_DSN at build time can send any; even then they stay off until the person turns them on in Settings
//! (desktop.json "crash_reports", read at start). Before a report leaves, everything in it goes through the log
//! scrub (`logs::scrub`): no keys, passwords, tokens or the person's home folder.

/// Can this build send crash reports at all?
pub fn available() -> bool {
    cfg!(feature = "crash-reports")
        && option_env!("GTM_SENTRY_DSN").is_some_and(|d| !d.trim().is_empty())
}

/// Start crash reports when this build can and the person said yes. Keep the guard for the life of the app.
#[cfg(feature = "crash-reports")]
pub fn init(on: bool, release: &str) -> Option<sentry::ClientInitGuard> {
    let dsn = option_env!("GTM_SENTRY_DSN").filter(|d| !d.trim().is_empty())?;
    if !on {
        return None;
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let tidy = move |s: &str| {
        let s = crate::logs::scrub(s);
        if home.len() > 1 {
            s.replace(&home, "~")
        } else {
            s
        }
    };
    let mut o = sentry::ClientOptions::default();
    o.release = Some(release.to_owned().into());
    o.send_default_pii = false;
    o.attach_stacktrace = true;
    o.before_send = Some(std::sync::Arc::new(
        move |mut e: sentry::protocol::Event<'static>| {
            e.user = None;
            e.server_name = None;
            e.request = None;
            if let Some(m) = e.message.as_mut() {
                *m = tidy(m);
            }
            for x in e.exception.values.iter_mut() {
                if let Some(v) = x.value.as_mut() {
                    *v = tidy(v);
                }
            }
            for b in e.breadcrumbs.values.iter_mut() {
                if let Some(m) = b.message.as_mut() {
                    *m = tidy(m);
                }
                b.data.clear();
            }
            e.extra.clear();
            Some(e)
        },
    ));
    let guard = sentry::init((dsn, o));
    Some(guard)
}

#[cfg(not(feature = "crash-reports"))]
pub fn init(_on: bool, _release: &str) -> Option<()> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn off_without_an_address() {
        if option_env!("GTM_SENTRY_DSN").is_none() {
            assert!(!super::available());
            assert!(super::init(true, "0.1.0").is_none());
        }
    }
}
