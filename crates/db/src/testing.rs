//! A throwaway Postgres for tests: `initdb` into a temp folder, start on a free port, create `pipeline`, apply the
//! migrations, stop and delete on drop. Finds the binaries in `PG_BIN`, then `pg_config --bindir`, then the
//! embedded copy next to this repo.
//!
//! A database that can't be set up FAILS the test (panics with why): a database test never passes by skipping. Only
//! an explicit opt-out, `GTM_TEST_SKIP_DB=1`, makes `start()` answer `None` (the test then returns early), and every
//! such skip is printed loudly ("SKIPPED, NOT RUN") so a run without a database is never read as a pass.
//!
//! It never leaks a database, however the test ends:
//! - a normal end or a panic (unwinding): `Drop` stops Postgres and deletes the folder;
//! - an abort, a kill, a timeout or Ctrl-C (no `Drop`): a small watchdog started with each database (its own process
//!   group, deaf to Ctrl-C) waits for the test process to go, then stops Postgres and deletes the folder;
//! - anything older (a machine that lost power mid-run, runs from before the watchdog): the first database a test
//!   process starts sweeps leftovers first, stopping only Postgres whose data folder is a `gtm-testpg-<pid>-<port>`
//!   temp folder of a process that's gone.

use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Once,
};

/// The temp folder name every test database uses: `gtm-testpg-<owner pid>-<port>`.
pub const PREFIX: &str = "gtm-testpg-";

pub struct TempPg {
    dir: PathBuf,
    bin: PathBuf,
    watchdog: Option<Child>,
    pub url: String,
}

fn bin_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PG_BIN") {
        return Some(p.into());
    }
    if let Ok(o) = Command::new("pg_config").arg("--bindir").output()
        && o.status.success()
    {
        return Some(String::from_utf8_lossy(&o.stdout).trim().into());
    }
    let embedded = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin",
    );
    embedded.join("initdb").exists().then_some(embedded)
}

/// Is this process still running? (`kill -0`: no signal is sent.)
fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        return true; // no sweep on Windows: never stop what we can't check
    }
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The owner pid in a `gtm-testpg-<pid>-<port>` name.
pub fn owner_of(name: &str) -> Option<u32> {
    let rest = name.strip_prefix(PREFIX)?;
    let (pid, port) = rest.split_once('-')?;
    port.parse::<u16>().ok()?;
    pid.parse().ok()
}

/// The postmaster pid and data folder of a test Postgres in a `ps -axo pid=,command=` line, if it is one: the line
/// must run the `postgres` program with `-D <temp>/gtm-testpg-<pid>-<port>/data`.
pub fn testpg_in_ps_line(line: &str) -> Option<(u32, String)> {
    let line = line.trim();
    let (pid, cmd) = line.split_once(char::is_whitespace)?;
    let pid: u32 = pid.parse().ok()?;
    let prog = cmd.split_whitespace().next()?;
    if !(prog == "postgres" || prog.ends_with("/postgres")) {
        return None;
    }
    let mut it = cmd.split_whitespace().skip_while(|w| *w != "-D");
    it.next()?;
    let data = it.next()?;
    let folder = Path::new(data).parent()?.file_name()?.to_str()?;
    owner_of(folder)?;
    Path::new(data)
        .file_name()
        .is_some_and(|f| f == "data")
        .then(|| (pid, data.to_owned()))
}

/// Stops and deletes test databases left by test processes that are gone. Safe at any time: a database whose owner
/// is still running (another test binary, a parallel runner) is never touched. Answers how many it stopped.
pub fn sweep_leftovers(bin: Option<&Path>) -> usize {
    if cfg!(windows) {
        return 0;
    }
    let me = std::process::id();
    let mut stopped = 0;
    // 1. Folders in the temp dir.
    if let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(owner) = owner_of(&name) else {
                continue;
            };
            if owner == me || alive(owner) {
                continue;
            }
            let dir = e.path();
            if dir.join("data/postmaster.pid").exists()
                && let Some(b) = bin
            {
                let _ = Command::new(b.join("pg_ctl"))
                    .arg("-D")
                    .arg(dir.join("data"))
                    .args(["-m", "immediate", "-t", "10", "stop"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                stopped += 1;
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    // 2. Running postmasters whose folder is already gone (or that pg_ctl couldn't stop).
    if let Ok(o) = Command::new("ps").args(["-axo", "pid=,command="]).output() {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let Some((pid, data)) = testpg_in_ps_line(line) else {
                continue;
            };
            let folder = Path::new(&data)
                .parent()
                .and_then(Path::file_name)
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            let Some(owner) = owner_of(&folder) else {
                continue;
            };
            if owner == me || alive(owner) {
                continue;
            }
            // SIGQUIT is Postgres's immediate shutdown; KILL if it's still there after 5 s.
            let _ = Command::new("kill")
                .args(["-QUIT", &pid.to_string()])
                .stderr(Stdio::null())
                .status();
            for _ in 0..50 {
                if !alive(pid) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if alive(pid) {
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .stderr(Stdio::null())
                    .status();
            }
            stopped += 1;
            if let Some(p) = Path::new(&data).parent() {
                let _ = std::fs::remove_dir_all(p);
            }
        }
    }
    stopped
}

/// A watchdog for one database: when the test process `owner` is gone, stop Postgres and delete `dir`. It runs in its
/// own process group and ignores Ctrl-C, hang-up and TERM, so it outlives a test run that is interrupted or killed.
fn watchdog(owner: u32, pg_ctl: &Path, dir: &Path) -> Option<Child> {
    if cfg!(windows) {
        return None;
    }
    let mut c = Command::new("/bin/sh");
    c.arg("-c")
        .arg(
            "trap '' INT TERM HUP; while kill -0 \"$1\" 2>/dev/null; do sleep 1; done; \
             \"$2\" -D \"$3/data\" -m immediate -t 10 stop >/dev/null 2>&1; rm -rf \"$3\"",
        )
        .arg("gtm-testpg-watchdog")
        .arg(owner.to_string())
        .arg(pg_ctl)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c.spawn().ok()
}

static SWEEP: Once = Once::new();

/// The explicit opt-out: database tests are skipped (and say so) instead of failing when there's no Postgres.
pub const SKIP_ENV: &str = "GTM_TEST_SKIP_DB";

fn skip_allowed() -> bool {
    std::env::var(SKIP_ENV).is_ok_and(|v| v == "1" || v == "true")
}

/// A test that needs something it can't have: fails, unless skipping was asked for (then says so, loudly).
fn not_run(why: &str) -> Option<TempPg> {
    let test = std::thread::current()
        .name()
        .unwrap_or("a database test")
        .to_owned();
    if skip_allowed() {
        let line = format!("SKIPPED, NOT RUN: {test}: {why} ({SKIP_ENV}=1)");
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            eprintln!("::warning title=Database test not run::{line}");
        } else {
            eprintln!("\n*** {line} ***\n");
        }
        return None;
    }
    panic!(
        "{test}: the test database couldn't be set up: {why}. Fix Postgres (PG_BIN=<its bin folder>) or, to skip \
         database tests on purpose, set {SKIP_ENV}=1 (they are then reported as not run, never as passed)."
    );
}

impl TempPg {
    /// A fresh database with the migrations applied. Panics when it can't be set up (see the module notes);
    /// `None` only with `GTM_TEST_SKIP_DB=1`.
    pub async fn start() -> Option<TempPg> {
        match Self::try_start().await {
            Ok(pg) => Some(pg),
            Err(why) => not_run(&why),
        }
    }

    /// The same, with the reason it failed.
    pub async fn try_start() -> Result<TempPg, String> {
        let bin = bin_dir().ok_or("no Postgres found (PG_BIN, pg_config)")?;
        if !bin.join("initdb").exists() {
            return Err(format!("no initdb in {}", bin.display()));
        }
        SWEEP.call_once(|| {
            let n = sweep_leftovers(Some(&bin));
            if n > 0 {
                eprintln!("TempPg: stopped {n} test database(s) left by earlier runs");
            }
        });
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no free port: {e}"))?
            .port();
        let dir = std::env::temp_dir().join(format!("{PREFIX}{}-{port}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // From here on the folder is ours: Drop (and, if Drop never runs, the watchdog) stops Postgres and deletes
        // it on every way out, the early returns below included.
        let mut pg = TempPg {
            url: format!("postgres://postgres@127.0.0.1:{port}/pipeline"),
            watchdog: None,
            dir: dir.clone(),
            bin: bin.clone(),
        };
        pg.watchdog = watchdog(std::process::id(), &bin.join("pg_ctl"), &dir);
        let quiet = |what: &str, c: &mut Command| {
            let o = c
                .stdout(Stdio::null())
                .output()
                .map_err(|e| format!("{what}: {e}"))?;
            if o.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "{what} failed: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ))
            }
        };
        quiet(
            "initdb",
            Command::new(bin.join("initdb"))
                .args(["-U", "postgres", "--auth=trust", "-D"])
                .arg(dir.join("data")),
        )?;
        quiet(
            "pg_ctl start (see the log in the temp folder)",
            Command::new(bin.join("pg_ctl"))
                .arg("-D")
                .arg(dir.join("data"))
                .args([
                    "-o",
                    &format!(
                        "-p {port} -k {} -c listen_addresses=127.0.0.1",
                        dir.display()
                    ),
                    "-w",
                    "-l",
                ])
                .arg(dir.join("log"))
                .arg("start"),
        )?;
        let admin = crate::connect(&format!("postgres://postgres@127.0.0.1:{port}/postgres"), 1)
            .await
            .map_err(|e| format!("connecting: {e}"))?;
        sqlx::query("create database pipeline")
            .execute(&admin)
            .await
            .map_err(|e| format!("create database: {e}"))?;
        admin.close().await;
        let db = crate::connect(&pg.url, 2)
            .await
            .map_err(|e| format!("connecting: {e}"))?;
        let migrations = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
        crate::migrate::migrate(&db, &migrations, |_| {})
            .await
            .map_err(|e| format!("migrations: {e}"))?;
        db.close().await;
        Ok(pg)
    }

    /// The temp folder (data, socket and log).
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempPg {
    fn drop(&mut self) {
        if self.dir.join("data/postmaster.pid").exists() {
            let _ = Command::new(self.bin.join("pg_ctl"))
                .arg("-D")
                .arg(self.dir.join("data"))
                .args(["-m", "immediate", "-t", "10", "stop"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
        if let Some(mut w) = self.watchdog.take() {
            let _ = w.kill();
            let _ = w.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_from_folder_name() {
        assert_eq!(owner_of("gtm-testpg-1234-54321"), Some(1234));
        assert_eq!(owner_of("gtm-testpg-1234"), None);
        assert_eq!(owner_of("gtm-testpg-x-1"), None);
        assert_eq!(owner_of("other-1234-54321"), None);
    }

    #[test]
    fn only_test_postgres_lines_match() {
        let ok = "  4242 /opt/pg/bin/postgres -D /var/folders/x/T/gtm-testpg-99-50001/data -p 50001 -k /var/folders/x/T/gtm-testpg-99-50001 -c listen_addresses=127.0.0.1";
        assert_eq!(
            testpg_in_ps_line(ok),
            Some((4242, "/var/folders/x/T/gtm-testpg-99-50001/data".to_owned()))
        );
        // The owner's app database, the desktop's database, a child process, another program: never.
        for no in [
            "  1 /opt/pg/bin/postgres -D /Users/me/Library/Application/si.gtmengineers.desktop/postgres -p 54381",
            "  2 postgres: checkpointer",
            "  3 /bin/sh -c sleep gtm-testpg-1-2/data",
            "  4 /opt/pg/bin/postgres -D /tmp/gtm-testpg-notapid-1/data",
            "  5 /opt/pg/bin/postgres -D /Users/me/Code/gtm-engineers/.pgdata -p 54341",
        ] {
            assert_eq!(testpg_in_ps_line(no), None, "{no}");
        }
    }
}
