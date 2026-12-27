//! Disk steps that survive a power cut, for a restore's recovery material. A file the
//! restore trusts after a crash is written whole to a new file, synced, renamed over the old one, and its folder
//! synced: a crash leaves the old copy or the new one, never half of either. A rename is only counted as done once its
//! folder is synced. Folder syncs are skipped on Windows (it has no way to sync a folder; NTFS journals renames).
//!
//! Tests can make any step fail, write half a file (a full disk) or end the process at a named point, and can record
//! the order of every sync and rename (`hooks`). None of that is in the app.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Sync a folder, so the names in it (new files, renames, removals) are on disk.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    point("sync-dir", &dir.display())?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    trace(format!("sync-dir {}", dir.display()));
    point("after-sync-dir", &dir.display())
}

/// Sync a file's contents to disk.
pub fn sync_file(path: &Path) -> io::Result<()> {
    point("sync-file", &path.display())?;
    // Windows needs a handle that may write to flush one.
    OpenOptions::new()
        .read(true)
        .write(cfg!(windows))
        .open(path)?
        .sync_all()?;
    trace(format!("sync-file {}", path.display()));
    point("after-sync-file", &path.display())
}

/// Every file and folder under `dir` synced, deepest first, then `dir` itself. Links are not followed.
pub fn sync_tree(dir: &Path) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let ty = e.file_type()?;
        if ty.is_dir() {
            sync_tree(&e.path())?;
        } else if ty.is_file() {
            sync_file(&e.path())?;
        }
    }
    sync_dir(dir)
}

fn parent(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_owned(),
        _ => PathBuf::from("."),
    }
}

/// Rename, then sync the folder(s) it touched: only then is the rename on disk.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let what = format!("{} -> {}", from.display(), to.display());
    point("rename", &what)?;
    fs::rename(from, to)?;
    trace(format!("rename {what}"));
    point("after-rename", &what)?;
    let (a, b) = (parent(from), parent(to));
    sync_dir(&b)?;
    if a != b {
        sync_dir(&a)?;
    }
    point("after-rename-sync", &what)
}

/// The file `path` holds `bytes` (this user only), or keeps what it held: written to `<name>.tmp` beside it, synced,
/// renamed over it, the folder synced. Never rewritten in place.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    let res = (|| {
        let mut o = OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&tmp)?;
        if let Err(e) = point("write", &tmp.display()) {
            // Tests: a full disk leaves half the new copy.
            if e.kind() == io::ErrorKind::StorageFull {
                f.write_all(&bytes[..bytes.len() / 2])?;
                // Tests: or the process ends half way through the write.
                #[cfg(test)]
                if hooks::torn(&e) {
                    let _ = f.flush();
                    std::process::exit(hooks::KILLED);
                }
            }
            return Err(e);
        }
        f.write_all(bytes)?;
        trace(format!("write {}", tmp.display()));
        point("after-write", &tmp.display())?;
        point("sync-file", &tmp.display())?;
        f.sync_all()?;
        trace(format!("sync-file {}", tmp.display()));
        point("after-sync-file", &tmp.display())?;
        drop(f);
        rename(&tmp, path)
    })();
    if res.is_err() {
        // The target is untouched (or, past the rename, already the whole new copy): only the temp goes.
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Remove a file (gone already is fine) and sync its folder.
pub fn remove_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    sync_dir(&parent(path))
}

/// Remove a folder and everything in it (gone already is fine) and sync its parent.
pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    sync_dir(&parent(path))
}

/// Tests: a named point a hook can fail or end the process at. Nothing in the app.
#[cfg(not(test))]
#[inline(always)]
pub fn point(_at: &str, _subject: &dyn std::fmt::Display) -> io::Result<()> {
    Ok(())
}

#[cfg(not(test))]
#[inline(always)]
fn trace(_line: String) {}

#[cfg(test)]
pub use hooks::point;

#[cfg(test)]
fn trace(line: String) {
    hooks::TRACE.with(|t| {
        if let Some(v) = t.borrow_mut().as_mut() {
            v.push(line);
        }
    });
}

#[cfg(test)]
pub mod hooks {
    use std::cell::RefCell;
    use std::io;

    /// What a hook does at its point.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Act {
        /// The step fails (an I/O error).
        Fail,
        /// At "write": half the bytes are written, then the disk is full.
        Partial,
        /// The process ends on the spot (exit code `KILLED`), with no clean-up: what a crash leaves on disk.
        Kill,
        /// At "write": half the bytes are written, then the process ends (a crash in the middle of a write).
        TornKill,
    }

    const TORN: &str = "injected: torn write";

    /// The error `point` gives for a torn write.
    pub fn torn(e: &io::Error) -> bool {
        e.to_string().starts_with(TORN)
    }

    /// The exit code of a process a hook ended.
    pub const KILLED: i32 = 86;

    /// At the `nth` time (from 1) point `at` is reached with a subject containing `subject`, do `act`.
    #[derive(Clone, Debug)]
    pub struct Hook {
        pub at: String,
        pub subject: String,
        pub nth: usize,
        pub act: Act,
        pub seen: usize,
        /// Fires every time from the `nth` on (a fault that lasts: a broken disk), not only once.
        pub lasting: bool,
    }

    impl Hook {
        pub fn new(at: &str, subject: &str, nth: usize, act: Act) -> Hook {
            Hook {
                at: at.into(),
                subject: subject.into(),
                nth,
                act,
                seen: 0,
                lasting: false,
            }
        }
        /// `new`, but the fault stays: every time from the `nth` on.
        pub fn lasting(at: &str, subject: &str, nth: usize, act: Act) -> Hook {
            Hook {
                lasting: true,
                ..Hook::new(at, subject, nth, act)
            }
        }
        /// "at|subject|nth", the way a parent test hands a kill point to its child process.
        /// "at|subject|nth|torn" for a torn write.
        pub fn kill_from(spec: &str) -> Option<Hook> {
            let mut p = spec.split('|');
            let (at, subject, nth) = (p.next()?, p.next()?, p.next()?.parse().ok()?);
            let act = if p.next() == Some("torn") {
                Act::TornKill
            } else {
                Act::Kill
            };
            Some(Hook::new(at, subject, nth, act))
        }
    }

    thread_local! {
        pub static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        /// Every durable step in order, once `trace_start` is called.
        pub static TRACE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    pub fn set(h: Option<Hook>) {
        HOOK.with(|c| *c.borrow_mut() = h);
    }

    /// Did the hook set go off?
    pub fn fired() -> bool {
        HOOK.with(|c| c.borrow().as_ref().is_some_and(|h| h.seen >= h.nth))
    }

    pub fn trace_start() {
        TRACE.with(|t| *t.borrow_mut() = Some(Vec::new()));
    }

    pub fn trace_take() -> Vec<String> {
        TRACE.with(|t| t.borrow_mut().take().unwrap_or_default())
    }

    pub fn point(at: &str, subject: &dyn std::fmt::Display) -> io::Result<()> {
        let act = HOOK.with(|c| {
            let mut c = c.borrow_mut();
            let h = c.as_mut()?;
            if h.at != at || !subject.to_string().contains(&h.subject) {
                return None;
            }
            h.seen += 1;
            (h.seen == h.nth || (h.lasting && h.seen > h.nth)).then_some(h.act)
        });
        match act {
            None => Ok(()),
            Some(Act::Kill) => std::process::exit(KILLED),
            Some(Act::Partial) => Err(io::Error::new(
                io::ErrorKind::StorageFull,
                format!("injected: disk full at {at} {subject}"),
            )),
            Some(Act::Fail) => Err(io::Error::other(format!("injected: {at} {subject} failed"))),
            Some(Act::TornKill) => Err(io::Error::new(
                io::ErrorKind::StorageFull,
                format!("{TORN} at {at} {subject}"),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hooks::{self, Act, Hook};
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gtm-durable-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("tmp");
        d
    }

    /// A write that fails at any step (half written on a full disk, sync refused, rename refused, folder sync
    /// refused) leaves the old copy whole; the order is write → sync → rename → folder sync.
    #[test]
    fn write_atomic_keeps_the_old_copy_on_any_failure() {
        let d = tmp("atomic");
        let f = d.join("pending.json");
        fs::write(&f, "old whole copy").expect("old");
        for (at, act) in [
            ("write", Act::Partial),
            ("write", Act::Fail),
            ("sync-file", Act::Fail),
            ("rename", Act::Fail),
        ] {
            hooks::set(Some(Hook::new(at, "pending.json", 1, act)));
            assert!(
                write_atomic(&f, b"new copy, much longer than the old").is_err(),
                "{at}"
            );
            assert!(hooks::fired(), "{at}");
            hooks::set(None);
            assert_eq!(
                fs::read_to_string(&f).expect("read"),
                "old whole copy",
                "{at}"
            );
            assert!(!d.join("pending.json.tmp").exists(), "{at}: temp tidied");
        }
        // The folder sync fails after the rename: an error (not counted as saved), the new copy whole.
        hooks::set(Some(Hook::new(
            "sync-dir",
            &d.display().to_string(),
            1,
            Act::Fail,
        )));
        assert!(write_atomic(&f, b"new").is_err());
        hooks::set(None);
        assert_eq!(fs::read_to_string(&f).expect("read"), "new");
        hooks::trace_start();
        write_atomic(&f, b"newer").expect("write");
        let t = hooks::trace_take();
        let (tmp_s, f_s, d_s) = (
            d.join("pending.json.tmp").display().to_string(),
            f.display().to_string(),
            d.display().to_string(),
        );
        assert_eq!(
            t,
            vec![
                format!("write {tmp_s}"),
                format!("sync-file {tmp_s}"),
                format!("rename {tmp_s} -> {f_s}"),
                format!("sync-dir {d_s}"),
            ]
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&f).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = fs::remove_dir_all(&d);
    }
}
