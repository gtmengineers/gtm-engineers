//! One copy of the app per data folder. The system's own file lock on `<data>/app.lock` (released by the system when
//! the process ends, even after a crash), taken before anything touches the folder: a second copy (double-click on
//! Windows, start-at-login plus a click, one copy from the disk image and one from Applications) never stops or
//! starts the first copy's Postgres. With the usual data folder the single-instance plugin (main.rs) also brings the
//! first copy's window forward; this lock is the guarantee behind it.

use std::fs::{File, OpenOptions};
use std::path::Path;

/// Held for the life of the process.
pub struct Lock {
    _file: File,
}

#[derive(Debug, PartialEq)]
pub enum Taken {
    /// Another running copy holds this folder.
    ByAnother,
    /// The lock file couldn't be opened at all (a read-only folder): say so rather than run unguarded.
    Failed(String),
}

pub fn take(data: &Path) -> Result<Lock, Taken> {
    std::fs::create_dir_all(data).map_err(|e| Taken::Failed(e.to_string()))?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(data.join("app.lock"))
        .map_err(|e| Taken::Failed(e.to_string()))?;
    match file.try_lock() {
        Ok(()) => {
            // Who holds it, for a person looking (never read back).
            use std::io::{Seek, Write};
            let mut f = &file;
            let _ = f.set_len(0);
            let _ = f.seek(std::io::SeekFrom::Start(0));
            let _ = write!(f, "{}", std::process::id());
            Ok(Lock { _file: file })
        }
        Err(std::fs::TryLockError::WouldBlock) => Err(Taken::ByAnother),
        Err(std::fs::TryLockError::Error(e)) => Err(Taken::Failed(e.to_string())),
    }
}

/// The first copy's sign that its window thread is working: written when a second launch asks it to come forward.
const SHOWN: &str = "app.shown";

/// Called on the first copy's main thread.
pub fn answered(data: &Path) {
    let _ = std::fs::write(data.join(SHOWN), std::process::id().to_string());
}

/// Whether the first copy came forward after `asked`, looked for until `wait` is over.
pub fn came_forward(data: &Path, asked: std::time::SystemTime, wait: std::time::Duration) -> bool {
    let until = std::time::Instant::now() + wait;
    loop {
        if std::fs::metadata(data.join(SHOWN))
            .and_then(|m| m.modified())
            .is_ok_and(|m| m >= asked)
        {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The process holding the folder, as it wrote itself down.
pub fn holder(data: &Path) -> Option<u32> {
    std::fs::read_to_string(data.join("app.lock"))
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 1 && *p != std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_answers_is_told_from_a_frozen_one() {
        use std::time::{Duration, SystemTime};
        let d = std::env::temp_dir().join(format!("gtm-shown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        let asked = SystemTime::now() - Duration::from_secs(1);
        assert!(!came_forward(&d, asked, Duration::from_millis(150)));
        answered(&d);
        assert!(came_forward(&d, asked, Duration::from_millis(150)));
        // An answer from before this launch doesn't count.
        assert!(!came_forward(
            &d,
            SystemTime::now() + Duration::from_secs(5),
            Duration::from_millis(150)
        ));
        std::fs::write(d.join("app.lock"), "4242").expect("lock");
        assert_eq!(holder(&d), Some(4242));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_second_copy_cannot_take_the_folder() {
        let d = std::env::temp_dir().join(format!("gtm-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let first = take(&d).expect("first copy");
        assert!(matches!(take(&d), Err(Taken::ByAnother)), "second copy");
        drop(first);
        let again = take(&d).expect("free again once the first copy is gone");
        drop(again);
        let _ = std::fs::remove_dir_all(&d);
    }
}
