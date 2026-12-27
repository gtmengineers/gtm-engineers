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

#[cfg(test)]
mod tests {
    use super::*;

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
