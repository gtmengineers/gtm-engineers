//! The app's logs. Everything the app prints (its own lines, the server's, the worker's) goes to a file in the system's
//! log folder: ~/Library/Logs/<bundle id> on the Mac, %LOCALAPPDATA%\<bundle id>\logs on Windows (a test run with its
//! own data folder keeps its logs there, in logs/). Files roll over at 10 MB and the newest 5 are kept; Postgres writes
//! its own per weekday under postgres/ (`pg.rs`, seven days). On the Mac and Linux every line is scrubbed before it is
//! written: this launch's secrets (registered at start) and anything shaped like a key, a password or a token become
//! `***`. On Windows the system writes the lines straight to the file, so the scrub happens when a diagnostics file is
//! made.
//!
//! Help › Send diagnostics… builds a zip of the recent logs (scrubbed again) plus a short note (app version, system,
//! free disk) and shows it in Finder / Explorer. Nothing is uploaded: the person attaches it to an email if they want.

use regex::Regex;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const KEEP: usize = 5;
const BASE: &str = "gtm-desktop";

static SECRETS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A value that must never reach a log (8 characters or more).
pub fn register_secret(s: &str) {
    let s = s.trim();
    if s.len() >= 8
        && let Ok(mut v) = SECRETS.lock()
        && !v.iter().any(|x| x == s)
    {
        v.push(s.to_owned());
        // Longest first, so a secret that contains another is masked whole.
        v.sort_by_key(|x| std::cmp::Reverse(x.len()));
    }
}

static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        // postgres://user:password@host
        (r"(?i)([a-z][a-z0-9+.-]*://[^:/@\s]*:)[^@\s/]+@", "${1}***@"),
        (r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}", "$1 ***"),
        // "password": "…", "api_key": "…", token=…, #code=…
        (
            r#"(?i)("?(?:password|passwd|secret|token|api[_-]?key|apikey|access[_-]?key|private[_-]?key|authorization|cookie|pair[_-]?code|refresh[_-]?token|client[_-]?secret)"?\s*[:=]\s*)("[^"]*"|[^\s,;&"}]+)"#,
            "$1***",
        ),
        (r"([#?&]code=)[^\s&#]+", "${1}***"),
        // Shapes of real keys.
        (r"\bsk-[A-Za-z0-9_-]{16,}", "sk-***"),
        (r"\b(gh[pousr]_|github_pat_|xox[abposr]-|glpat-|op_|gtm_)[A-Za-z0-9_-]{12,}", "${1}***"),
        (r"\bAKIA[0-9A-Z]{16}\b", "AKIA***"),
        (r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}", "***jwt***"),
    ]
    .into_iter()
    .map(|(p, r)| (Regex::new(p).expect("scrub pattern"), r))
    .collect()
});

/// The line with every secret masked.
pub fn scrub(line: &str) -> String {
    let mut s = line.to_owned();
    if let Ok(v) = SECRETS.lock() {
        for x in v.iter() {
            if s.contains(x.as_str()) {
                s = s.replace(x.as_str(), "***");
            }
        }
    }
    for (re, with) in PATTERNS.iter() {
        if re.is_match(&s) {
            s = re.replace_all(&s, *with).into_owned();
        }
    }
    s
}

/// The log folder. `own_data`: the data folder when a test run chose its own (its logs stay with it).
pub fn dir(identifier: &str, own_data: Option<&Path>) -> PathBuf {
    if let Some(d) = own_data {
        return d.join("logs");
    }
    let home = PathBuf::from(
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .unwrap_or_default(),
    );
    if cfg!(target_os = "macos") {
        home.join("Library/Logs").join(identifier)
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
            .join(identifier)
            .join("logs")
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/state"))
            .join(identifier)
            .join("logs")
    }
}

fn numbered(dir: &Path, n: usize) -> PathBuf {
    if n == 0 {
        dir.join(format!("{BASE}.log"))
    } else {
        dir.join(format!("{BASE}.{n}.log"))
    }
}

/// gtm-desktop.log → .1 → … → .(keep-1); the oldest goes.
pub fn rotate(dir: &Path, keep: usize) {
    let _ = std::fs::remove_file(numbered(dir, keep - 1));
    for n in (0..keep - 1).rev() {
        let _ = std::fs::rename(numbered(dir, n), numbered(dir, n + 1));
    }
}

/// The current file, rolled over at `max` bytes.
pub struct Rolling {
    dir: PathBuf,
    max: u64,
    keep: usize,
    file: Option<std::fs::File>,
    size: u64,
}

impl Rolling {
    pub fn new(dir: &Path, max: u64, keep: usize) -> Rolling {
        let _ = std::fs::create_dir_all(dir);
        let mut r = Rolling {
            dir: dir.to_owned(),
            max,
            keep: keep.max(2),
            file: None,
            size: 0,
        };
        r.open();
        r
    }
    fn open(&mut self) {
        let path = numbered(&self.dir, 0);
        self.size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        self.file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok();
    }
    pub fn line(&mut self, text: &str) {
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let row = format!("{stamp} {text}\n");
        if self.size + row.len() as u64 > self.max && self.size > 0 {
            self.file = None;
            rotate(&self.dir, self.keep);
            self.open();
        }
        if let Some(f) = self.file.as_mut()
            && f.write_all(row.as_bytes()).is_ok()
        {
            self.size += row.len() as u64;
        }
    }
}

static WRITER: Mutex<Option<Rolling>> = Mutex::new(None);

fn write_line(text: &str) {
    if let Ok(mut g) = WRITER.lock()
        && let Some(w) = g.as_mut()
    {
        w.line(text);
    }
}

/// The line `flush` sends through; the log threads take it out and count it.
#[cfg(unix)]
const FLUSH: &str = "\u{1}flush";
/// How many log threads are reading, and how many flush lines they have reached.
#[cfg(unix)]
static FLUSHED: (Mutex<(usize, usize)>, std::sync::Condvar) =
    (Mutex::new((0, 0)), std::sync::Condvar::new());

/// Wait (half a second at most) until everything printed so far is in the log: the last thing before the app exits,
/// since the exit would take the log threads, and the quit's own lines, with it.
#[cfg(unix)]
pub fn flush() {
    let Ok(g) = FLUSHED.0.lock() else { return };
    let (threads, seen) = *g;
    if threads == 0 {
        return;
    }
    println!("{FLUSH}");
    eprintln!("{FLUSH}");
    let most = std::time::Duration::from_millis(500);
    let _ = FLUSHED
        .1
        .wait_timeout_while(g, most, |(_, now)| *now < seen + threads);
}
#[cfg(not(unix))]
pub fn flush() {}

/// Send what the app prints to the log folder too (call once, first thing in main). The terminal, when there is one,
/// still gets every line (scrubbed).
#[cfg(unix)]
pub fn capture(dir: &Path) {
    use std::io::{BufRead, BufReader};
    use std::os::fd::FromRawFd;
    if let Ok(mut g) = WRITER.lock() {
        *g = Some(Rolling::new(dir, MAX_BYTES, KEEP));
    }
    for fd in [1, 2] {
        let mut p = [0i32; 2];
        // SAFETY: plain descriptor calls; each new descriptor is owned by exactly one File below.
        let orig = unsafe {
            if libc::pipe(p.as_mut_ptr()) != 0 {
                continue;
            }
            let orig = libc::dup(fd);
            if orig < 0 || libc::dup2(p[1], fd) < 0 {
                libc::close(p[0]);
                libc::close(p[1]);
                continue;
            }
            libc::close(p[1]);
            orig
        };
        // SAFETY: p[0] and orig are open descriptors this thread alone owns from here on.
        let (read, mut out) = unsafe {
            (
                std::fs::File::from_raw_fd(p[0]),
                std::fs::File::from_raw_fd(orig),
            )
        };
        let started = std::thread::Builder::new()
            .name(format!("log-{fd}"))
            .spawn(move || {
                for line in BufReader::new(read).split(b'\n') {
                    let Ok(line) = line else { break };
                    if line == FLUSH.as_bytes() {
                        if let Ok(mut g) = FLUSHED.0.lock() {
                            g.1 += 1;
                        }
                        FLUSHED.1.notify_all();
                        continue;
                    }
                    let text = scrub(&String::from_utf8_lossy(&line));
                    let _ = writeln!(out, "{text}");
                    write_line(&text);
                }
            });
        if started.is_ok()
            && let Ok(mut g) = FLUSHED.0.lock()
        {
            g.0 += 1;
        }
    }
}

/// Windows: the system writes the app's output straight to the file (rolled over at start when it is too big).
#[cfg(windows)]
pub fn capture(dir: &Path) {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::System::Console::{STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};
    let _ = std::fs::create_dir_all(dir);
    let path = numbered(dir, 0);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        rotate(dir, KEEP);
    }
    let Ok(f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return;
    };
    let h = f.into_raw_handle();
    // SAFETY: `h` is an open file handle that stays open for the life of the process (never closed).
    unsafe {
        SetStdHandle(STD_OUTPUT_HANDLE, h as _);
        SetStdHandle(STD_ERROR_HANDLE, h as _);
    }
}

#[cfg(not(any(unix, windows)))]
pub fn capture(_: &Path) {}

/// Files to put in a diagnostics zip: the app's logs and the last week of Postgres's, newest first.
fn recent(dir: &Path) -> Vec<(String, PathBuf)> {
    let week = std::time::Duration::from_secs(8 * 24 * 3600);
    let mut out = vec![];
    for (sub, prefix) in [("", ""), ("postgres", "postgres/")] {
        let Ok(rd) = std::fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let fresh = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_none_or(|d| d < week);
            if p.is_file() && name.ends_with(".log") && fresh {
                out.push((format!("{prefix}{name}"), p));
            }
        }
    }
    out.sort();
    out
}

/// Build the diagnostics zip in `<logs>/diagnostics/` and return its path. `about`: lines for about.txt.
pub fn diagnostics(dir: &Path, about: &[String]) -> Result<PathBuf, String> {
    let out_dir = dir.join("diagnostics");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    // Only the newest three diagnostics files stay.
    if let Ok(rd) = std::fs::read_dir(&out_dir) {
        let mut old: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "zip"))
            .collect();
        old.sort();
        old.reverse();
        for p in old.into_iter().skip(2) {
            let _ = std::fs::remove_file(p);
        }
    }
    let path = out_dir.join(format!(
        "GTM Engineers diagnostics {}.zip",
        chrono::Local::now().format("%Y-%m-%d %H%M%S")
    ));
    let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let tidy = |s: &str| {
        let s = scrub(s);
        if home.len() > 1 {
            s.replace(&home, "~")
        } else {
            s
        }
    };
    z.start_file("about.txt", opts).map_err(|e| e.to_string())?;
    for l in about {
        writeln!(z, "{}", tidy(l)).map_err(|e| e.to_string())?;
    }
    for (name, p) in recent(dir) {
        let Ok(bytes) = std::fs::read(&p) else {
            continue;
        };
        // At most the last 10 MB of each.
        let from = bytes.len().saturating_sub(MAX_BYTES as usize);
        let text = String::from_utf8_lossy(&bytes[from..]);
        z.start_file(name, opts).map_err(|e| e.to_string())?;
        for line in text.lines() {
            writeln!(z, "{}", tidy(line)).map_err(|e| e.to_string())?;
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(path)
}

/// Show a file in Finder / Explorer (selected).
pub fn reveal(p: &Path) {
    if cfg!(target_os = "macos") {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(p)
            .spawn();
    } else if cfg!(windows) {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", p.display()))
            .spawn();
    } else if let Some(d) = p.parent() {
        let _ = std::process::Command::new("xdg-open").arg(d).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_never_reach_a_line() {
        register_secret("launch-token-9f8e7d6c5b4a");
        let cases = [
            (
                "db postgres://postgres:hunter2pw@127.0.0.1:54381/pipeline",
                "hunter2pw",
            ),
            ("Authorization: Bearer abcdefgh12345678", "abcdefgh12345678"),
            (r#"{"api_key": "k-123456789"}"#, "k-123456789"),
            ("token=zzzzzzzzzz&x=1", "zzzzzzzzzz"),
            ("opened /auth/pair#code=PAIRPAIRPAIR", "PAIRPAIRPAIR"),
            (
                concat!("key sk", "-ant-api03-abcdefghijklmnopqrstuv"),
                "abcdefghijklmnopqrstuv",
            ),
            (
                concat!("gh token gh", "p_abcdefghijklmnopqrstuvwxyz"),
                "abcdefghijklmnopqrstuvwxyz",
            ),
            (
                "header x-gtm-launch launch-token-9f8e7d6c5b4a",
                "launch-token-9f8e7d6c5b4a",
            ),
        ];
        for (line, secret) in cases {
            let s = scrub(line);
            assert!(!s.contains(secret), "{line} → {s}");
            assert!(s.contains("***"), "{s}");
        }
        // Ordinary lines stay as they are.
        let plain = "gtm desktop: database on port 54381 after 812 ms";
        assert_eq!(scrub(plain), plain);
    }

    #[test]
    fn rolls_over_and_keeps_five() {
        let d = std::env::temp_dir().join(format!("gtm-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut r = Rolling::new(&d, 200, KEEP);
        for i in 0..200 {
            r.line(&format!("line {i} {}", "x".repeat(40)));
        }
        let files: Vec<String> = std::fs::read_dir(&d)
            .expect("dir")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files.len(), KEEP, "{files:?}");
        assert!(std::fs::metadata(numbered(&d, 0)).expect("current").len() <= 200);
        let newest = std::fs::read_to_string(numbered(&d, 0)).expect("read");
        assert!(newest.contains("line 199"));
        // A diagnostics zip of them, with secrets scrubbed again.
        std::fs::write(d.join("extra.log"), "password=letmein123\n").expect("write");
        let z = diagnostics(&d, &["version 0.1.0".into()]).expect("zip");
        let bytes = std::fs::read(&z).expect("read zip");
        assert!(bytes.starts_with(b"PK"));
        assert!(!String::from_utf8_lossy(&bytes).contains("letmein123"));
        assert!(String::from_utf8_lossy(&bytes).contains("about.txt"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
