//! TempPg never leaks a database: not when a test panics, not when the test process is aborted or killed, and a
//! leftover from a dead run is swept. (24 Dec: 13 leaked test databases made 11 tests fail.)
use gtm_db::testing::{PREFIX, TempPg, sweep_leftovers};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CHILD: &str = "GTM_TESTPG_CHILD";

fn pg_bin() -> Option<PathBuf> {
    std::env::var_os("PG_BIN").map(PathBuf::from).or_else(|| {
        let o = Command::new("pg_config").arg("--bindir").output().ok()?;
        o.status
            .success()
            .then(|| String::from_utf8_lossy(&o.stdout).trim().into())
    })
}

/// Postgres's bin folder; without one these checks fail, unless database tests are skipped on purpose.
fn need_pg() -> Option<PathBuf> {
    match pg_bin().filter(|b| b.join("initdb").exists()) {
        Some(b) => Some(b),
        None if std::env::var(gtm_db::testing::SKIP_ENV).is_ok_and(|v| v == "1" || v == "true") => {
            eprintln!("\n*** SKIPPED, NOT RUN: TempPg clean-up checks: no Postgres ***\n");
            None
        }
        None => panic!(
            "no Postgres for the TempPg clean-up checks: set PG_BIN (or GTM_TEST_SKIP_DB=1 to skip on purpose)"
        ),
    }
}

fn postmaster_running(dir: &Path) -> bool {
    let Ok(o) = Command::new("ps").args(["-axo", "command="]).output() else {
        return false;
    };
    let needle = dir.join("data").display().to_string();
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .any(|l| l.contains(&needle) && l.contains("postgres"))
}

fn gone_within(dir: &Path, secs: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if !dir.exists() && !postmaster_running(dir) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

/// Runs one of the child "tests" below in a new process; answers the temp folder it printed.
fn run_child(name: &str) -> Option<PathBuf> {
    let out = Command::new(std::env::current_exe().ok()?)
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(CHILD, name)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
        l.split_once("TEMPPG_DIR=")
            .map(|(_, d)| PathBuf::from(d.trim()))
    })
}

// ---- children (do nothing unless started by a parent test) ----

#[tokio::test]
async fn child_aborts() {
    if std::env::var(CHILD).as_deref() != Ok("child_aborts") {
        return;
    }
    let pg = TempPg::try_start().await.expect("database");
    println!("TEMPPG_DIR={}", pg.dir().display());
    std::process::abort(); // no unwinding, no Drop
}

#[tokio::test]
async fn child_panics() {
    if std::env::var(CHILD).as_deref() != Ok("child_panics") {
        return;
    }
    let pg = TempPg::try_start().await.expect("database");
    println!("TEMPPG_DIR={}", pg.dir().display());
    panic!("a test that fails while holding a database");
}

// ---- the checks ----

#[test]
fn aborted_test_process_leaves_no_database() {
    if std::env::var_os(CHILD).is_some() || need_pg().is_none() {
        return;
    }
    let dir = run_child("child_aborts").expect("the child test printed its folder");
    assert!(
        gone_within(&dir, 20),
        "the watchdog didn't stop {}",
        dir.display()
    );
}

#[test]
fn panicking_test_leaves_no_database() {
    if std::env::var_os(CHILD).is_some() || need_pg().is_none() {
        return;
    }
    let dir = run_child("child_panics").expect("the child test printed its folder");
    assert!(gone_within(&dir, 10), "Drop didn't stop {}", dir.display());
}

#[test]
fn leftover_from_a_dead_run_is_swept() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let Some(bin) = need_pg() else {
        return;
    };
    // A pid that is surely gone: a finished child's.
    let mut c = Command::new("true").spawn().expect("true");
    let dead = c.id();
    c.wait().expect("wait");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port();
    let dir = std::env::temp_dir().join(format!("{PREFIX}{dead}-{port}"));
    let _ = std::fs::remove_dir_all(&dir);
    let ok = Command::new(bin.join("initdb"))
        .args(["-U", "postgres", "--auth=trust", "-D"])
        .arg(dir.join("data"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && Command::new(bin.join("pg_ctl"))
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
            .arg("start")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    assert!(ok, "couldn't start the pretend leftover");
    assert!(postmaster_running(&dir));
    let n = sweep_leftovers(Some(&bin));
    assert!(n >= 1, "the sweep stopped nothing");
    assert!(gone_within(&dir, 10), "the sweep left {}", dir.display());
}

#[tokio::test]
async fn a_broken_database_setup_fails_instead_of_skipping() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    // A child with a Postgres folder that has no initdb and no opt-out: TempPg::start must panic (test fails).
    let out = Command::new(std::env::current_exe().expect("exe"))
        .args(["--exact", "child_broken_setup", "--test-threads=1"])
        .env(CHILD, "child_broken_setup")
        .env("PG_BIN", "/nonexistent-pg-bin")
        .env_remove(gtm_db::testing::SKIP_ENV)
        .output()
        .expect("child");
    assert!(!out.status.success(), "a broken setup passed");
    // With the opt-out it is skipped, and says so.
    let out = Command::new(std::env::current_exe().expect("exe"))
        .args([
            "--exact",
            "child_broken_setup",
            "--test-threads=1",
            "--nocapture",
        ])
        .env(CHILD, "child_broken_setup")
        .env("PG_BIN", "/nonexistent-pg-bin")
        .env(gtm_db::testing::SKIP_ENV, "1")
        .output()
        .expect("child");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("SKIPPED, NOT RUN"));
}

#[tokio::test]
async fn child_broken_setup() {
    if std::env::var(CHILD).as_deref() != Ok("child_broken_setup") {
        return;
    }
    let Some(_pg) = TempPg::start().await else {
        return;
    };
    panic!("a database came up from a missing Postgres");
}
