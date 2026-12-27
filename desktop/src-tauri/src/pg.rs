//! The bundled Postgres (stage 7.3c; Electron's `local.js` with embedded-postgres): its own data folder in the app's
//! data folder, a password made once (scram-sha-256, never trust), a saved port on 127.0.0.1 (never 5432), and `initdb`
//! on the first run (UTF-8, C locale, everywhere: on Windows the system's WIN1252 couldn't hold the app's text).
//! Postgres runs as our child process, listens only on 127.0.0.1 (no Unix socket: the data folder's path can be longer
//! than a socket allows), keeps its WAL under a cap, writes a log per weekday (seven days kept), and always gets a
//! fast shutdown through `pg_ctl` (on every system: no `kill`, no hard stop of the postmaster).
//!
//! A database left running by a force-quit app is stopped first, but only once `postmaster.pid` proves it is a
//! postgres for this very folder (the folder in the file, the program's name and, where the system says, its command
//! line); the app holds the data folder's lock (`instance.rs`), so no other copy of the app can own it. A pid file
//! whose process is gone or isn't a postgres is stale and removed; a postgres we can't prove is ours is left alone.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Pg {
    child: Child,
    pub port: u16,
    bin: PathBuf,
    data: PathBuf,
}

/// A program in the Postgres folder's bin/.
pub fn exe(dir: &Path, name: &str) -> PathBuf {
    dir.join("bin").join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    })
}

/// The first lines of `postmaster.pid`: the process, the data folder it serves, its port.
#[derive(Debug, Clone, PartialEq)]
pub struct PidFile {
    pub pid: u32,
    pub data_dir: PathBuf,
    pub port: Option<u16>,
}

pub fn read_pid_file(data: &Path) -> Option<PidFile> {
    let text = std::fs::read_to_string(data.join("postmaster.pid")).ok()?;
    let mut l = text.lines();
    let pid = l.next()?.trim().parse().ok()?;
    let data_dir = PathBuf::from(l.next()?.trim());
    let _started = l.next();
    let port = l.next().and_then(|p| p.trim().parse().ok());
    Some(PidFile {
        pid,
        data_dir,
        port,
    })
}

/// What the system says about a running process: its program's name or path, and its command line when it tells.
#[derive(Debug, Clone)]
pub struct Proc {
    pub program: String,
    pub cmdline: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Leftover {
    /// No pid file.
    Nothing,
    /// Our postgres for this folder, still running.
    Ours(u32),
    /// The file is there but its process is gone or isn't a postgres: safe to remove.
    Stale,
    /// A postgres runs under that number but nothing proves it serves this folder: leave it alone.
    Unproven(u32),
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let c = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
    c(a) == c(b)
}

/// Judge a pid file (pure: `probe` asks the system about a process, None = not running).
pub fn judge(data: &Path, pf: Option<&PidFile>, probe: impl Fn(u32) -> Option<Proc>) -> Leftover {
    let Some(pf) = pf else {
        return Leftover::Nothing;
    };
    if pf.pid == std::process::id() || pf.pid == 0 {
        return Leftover::Stale;
    }
    let Some(p) = probe(pf.pid) else {
        return Leftover::Stale;
    };
    let name = Path::new(p.program.trim())
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !matches!(name.as_str(), "postgres" | "postgres.exe" | "postmaster") {
        return Leftover::Stale;
    }
    let dir_ok = same_dir(&pf.data_dir, data);
    let cmd_ok = p.cmdline.as_deref().is_none_or(|c| {
        let d = data.display().to_string();
        let canon = std::fs::canonicalize(data)
            .map(|x| x.display().to_string())
            .unwrap_or_else(|_| d.clone());
        c.contains(&d) || c.contains(&canon)
    });
    if dir_ok && cmd_ok {
        Leftover::Ours(pf.pid)
    } else {
        Leftover::Unproven(pf.pid)
    }
}

/// The system's answer about a process (None: not running).
#[cfg(unix)]
pub fn probe(pid: u32) -> Option<Proc> {
    let ps = |field: &str| {
        Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", field])
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let program = ps("comm=")?;
    Some(Proc {
        program,
        cmdline: ps("command="),
    })
}

/// Windows: `tasklist` names the program (it has no command line); the pid file's folder is the proof.
#[cfg(windows)]
pub fn probe(pid: u32) -> Option<Proc> {
    use std::os::windows::process::CommandExt;
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.starts_with('"'))?;
    let mut cols = line.split("\",\"");
    let program = cols.next()?.trim_matches('"').to_owned();
    let p: u32 = cols.next()?.trim_matches('"').parse().ok()?;
    (p == pid).then_some(Proc {
        program,
        cmdline: None,
    })
}

fn pg_ctl(bin: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(exe(bin, "pg_ctl"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

/// `pg_ctl stop` in `mode`, waiting up to `secs`. True once it has stopped.
fn ctl_stop(bin: &Path, data: &Path, mode: &str, secs: u32) -> bool {
    pg_ctl(bin)
        .arg("stop")
        .arg("-D")
        .arg(data)
        .args(["-m", mode, "-w", "-t", &secs.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

/// A Postgres left running on this data folder (force quit, crash): proven ours, then a fast shutdown. Called first
/// thing, before the ports are picked, so its port is free again. Err: a postgres we can't prove is ours holds the
/// folder (nothing is touched).
pub fn stop_leftover(bin: &Path, data: &Path) -> Result<(), String> {
    let pf = read_pid_file(data);
    match judge(data, pf.as_ref(), probe) {
        Leftover::Nothing => Ok(()),
        Leftover::Stale => {
            eprintln!("postgres: removing a stale postmaster.pid");
            let _ = std::fs::remove_file(data.join("postmaster.pid"));
            Ok(())
        }
        Leftover::Ours(pid) => {
            eprintln!("postgres: stopping the one left running ({pid})");
            if !ctl_stop(bin, data, "fast", 20) && !ctl_stop(bin, data, "immediate", 10) {
                return Err("The database from the last time the app ran is still stopping. Wait a minute, \
                    then open the app again."
                    .into());
            }
            Ok(())
        }
        Leftover::Unproven(pid) => Err(format!(
            "Another program (process {pid}) is using the app's database folder. Restart your computer, then open \
             the app again."
        )),
    }
}

/// Make the data folder on the first run.
fn init(bin: &Path, data: &Path, password: &str) -> Result<(), String> {
    if data.join("PG_VERSION").exists() {
        return Ok(());
    }
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let pw = data.with_extension("pw");
    crate::keys::write_private(&pw, password)?;
    let out = Command::new(exe(bin, "initdb"))
        .arg("-D")
        .arg(data)
        .args([
            "-U",
            "postgres",
            "-A",
            "scram-sha-256",
            "-E",
            "UTF8",
            "--locale=C",
        ])
        .arg(format!("--pwfile={}", pw.display()))
        .output();
    let _ = std::fs::remove_file(&pw);
    let out = out.map_err(|e| format!("initdb: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(data);
        return Err(format!(
            "initdb: {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .last()
                .unwrap_or("failed")
        ));
    }
    Ok(())
}

/// Give the database's own user a new password, with the database stopped (single-user mode: no network, no
/// password asked). Only for the recovery the person picks when the keys are gone (main.rs): the data stays.
pub fn reset_password(bin: &Path, data: &Path, password: &str) -> Result<(), String> {
    use std::io::Write;
    if !data.join("PG_VERSION").exists() {
        return Err("There's no database to open".into());
    }
    if password.is_empty()
        || !password
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("bad password".into());
    }
    let mut child = Command::new(exe(bin, "postgres"))
        .arg("--single")
        .arg("-D")
        .arg(data)
        .args(["-c", "logging_collector=off", "postgres"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("postgres: {e}"))?;
    if let Some(mut i) = child.stdin.take() {
        writeln!(i, "ALTER USER postgres WITH PASSWORD '{password}';")
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || err.contains("ERROR") {
        return Err(format!(
            "Couldn't open the database: {}",
            err.lines()
                .find(|l| l.contains("ERROR"))
                .unwrap_or("failed")
        ));
    }
    Ok(())
}

/// What a start needs. Postgres's first words (before its log collector starts) go to `<data>.log`; then a file per
/// weekday in `logs` (overwritten a week later, so seven days are kept).
pub struct Start {
    pub bin: PathBuf,
    pub data: PathBuf,
    pub port: u16,
    pub password: String,
    pub logs: PathBuf,
}

/// The settings each start passes (never in postgresql.conf: an update can change them).
fn settings(port: u16, logs: &Path) -> Vec<String> {
    let mut v: Vec<String> = vec!["-p".into(), port.to_string()];
    for s in [
        "listen_addresses=127.0.0.1".to_owned(),
        "unix_socket_directories=".to_owned(),
        // A cap on the WAL a busy day can pile up (disk space, `disk.rs`).
        "max_wal_size=512MB".to_owned(),
        "min_wal_size=64MB".to_owned(),
        "logging_collector=on".to_owned(),
        format!("log_directory={}", logs.display()),
        "log_filename=postgresql-%a.log".to_owned(),
        "log_truncate_on_rotation=on".to_owned(),
        "log_rotation_age=1d".to_owned(),
        "log_rotation_size=0".to_owned(),
        "log_line_prefix=%m [%p] ".to_owned(),
    ] {
        v.push("-c".into());
        v.push(s);
    }
    v
}

/// Why `start` failed: the key doesn't open this database (the person picks a recovery), or anything else.
#[derive(Debug)]
pub enum StartError {
    WrongKey,
    Other(String),
}

impl From<String> for StartError {
    fn from(s: String) -> Self {
        StartError::Other(s)
    }
}

/// Start it. Returns once the `pipeline` database answers.
pub async fn start(s: Start) -> Result<Pg, StartError> {
    let Start {
        bin,
        data,
        port,
        password,
        logs,
    } = s;
    if port == 5432 {
        return Err(StartError::Other("port 5432 is never used".into()));
    }
    let (b, d, pw) = (bin.clone(), data.clone(), password.clone());
    tokio::task::spawn_blocking(move || init(&b, &d, &pw))
        .await
        .map_err(|e| e.to_string())??;
    let _ = std::fs::create_dir_all(&logs);
    // Kept across starts (a failure before a restart stays readable), rolled over at 10 MB.
    let first = data.with_extension("log");
    if std::fs::metadata(&first).is_ok_and(|m| m.len() > 10 * 1024 * 1024) {
        let _ = std::fs::rename(&first, data.with_extension("log.1"));
    }
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&first)
        .map_err(|e| e.to_string())?;
    let child = Command::new(exe(&bin, "postgres"))
        .arg("-D")
        .arg(&data)
        .args(settings(port, &logs))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| format!("postgres: {e}"))?;
    let mut pg = Pg {
        child,
        port,
        bin,
        data: data.clone(),
    };
    let admin = format!(
        "postgres://postgres:{}@127.0.0.1:{port}/postgres",
        enc(&password)
    );
    let end = Instant::now() + Duration::from_secs(60);
    let pool = loop {
        if let Ok(Some(status)) = pg.child.try_wait() {
            let tail = std::fs::read_to_string(data.with_extension("log")).unwrap_or_default();
            return Err(StartError::Other(format!(
                "The database didn't start ({status}): {}",
                tail.lines().last().unwrap_or("no reason given")
            )));
        }
        match gtm_db::connect(&admin, 1).await {
            Ok(p) => break p,
            // Wrong password (28P01): waiting won't help. The keys don't match this database.
            Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("28P01") => {
                pg.stop();
                return Err(StartError::WrongKey);
            }
            Err(_) if Instant::now() < end => tokio::time::sleep(Duration::from_millis(150)).await,
            Err(e) => {
                pg.stop();
                return Err(StartError::Other(format!(
                    "The database didn't answer in 60 s: {e}"
                )));
            }
        }
    };
    let has: Result<bool, sqlx::Error> =
        sqlx::query_scalar("select exists(select 1 from pg_database where datname = 'pipeline')")
            .fetch_one(&pool)
            .await;
    let made = match has {
        Ok(true) => Ok(()),
        Ok(false) => sqlx::query("create database pipeline")
            .execute(&pool)
            .await
            .map(|_| ()),
        Err(e) => Err(e),
    };
    pool.close().await;
    if let Err(e) = made {
        pg.stop();
        return Err(StartError::Other(e.to_string()));
    }
    Ok(pg)
}

/// The address for the app (the same password, the `pipeline` database).
pub fn url(port: u16, password: &str) -> String {
    format!(
        "postgres://postgres:{}@127.0.0.1:{port}/pipeline",
        enc(password)
    )
}

pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

impl Pg {
    /// Fast shutdown through `pg_ctl` (running queries end, the data is safe), up to 10 s; if it still hasn't
    /// stopped, an immediate shutdown (the next start replays the WAL; nothing committed is lost). Never a hard kill.
    pub fn stop(&mut self) {
        if let Ok(Some(_)) = self.child.try_wait() {
            return;
        }
        if !ctl_stop(&self.bin, &self.data, "fast", 10) {
            eprintln!("postgres: fast shutdown took too long; asking for an immediate one");
            ctl_stop(&self.bin, &self.data, "immediate", 5);
        }
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        eprintln!("postgres: still running after shutdown; the next start stops it");
    }

    /// The exit code once it has stopped (tests).
    #[cfg(test)]
    pub fn exited(&mut self) -> Option<std::process::ExitStatus> {
        self.child.try_wait().ok().flatten()
    }
}

/// A free port from `start` (40 tries), never 5432.
pub fn free_port(start: u16) -> Option<u16> {
    (start..start.saturating_add(40))
        .filter(|p| *p != 5432)
        .find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
}

/// The database's port: the one saved last time when it's still free, else a free one from 54381.
pub fn pick_port(saved: Option<u16>) -> Option<u16> {
    saved
        .filter(|p| *p != 5432 && *p >= 1024)
        .filter(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .or_else(|| free_port(54381))
}

/// A Postgres folder for tests on a real database: GTM_PG_DIR (bin/ lib/ share/), or PG_BIN's parent.
#[cfg(test)]
pub fn test_pg_dir() -> Option<PathBuf> {
    std::env::var_os("GTM_PG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("PG_BIN").and_then(|b| PathBuf::from(b).parent().map(Path::to_owned))
        })
        .filter(|d| exe(d, "postgres").exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pf(pid: u32, dir: &Path) -> PidFile {
        PidFile {
            pid,
            data_dir: dir.to_owned(),
            port: Some(54381),
        }
    }

    #[test]
    fn a_stale_pid_is_only_ours_when_proven() {
        let d = std::env::temp_dir().join(format!("gtm-pid-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("dir");
        let other = d.join("elsewhere");
        let pg = |cmd: Option<String>| {
            move |_| {
                Some(Proc {
                    program:
                        "/Applications/GTM Engineers.app/Contents/Resources/postgres/bin/postgres"
                            .into(),
                    cmdline: cmd.clone(),
                })
            }
        };
        let cmd = Some(format!("postgres -D {} -p 54381", d.display()));
        assert_eq!(judge(&d, None, pg(cmd.clone())), Leftover::Nothing);
        assert_eq!(
            judge(&d, Some(&pf(4242, &d)), pg(cmd.clone())),
            Leftover::Ours(4242)
        );
        // Gone: stale.
        assert_eq!(judge(&d, Some(&pf(4242, &d)), |_| None), Leftover::Stale);
        // The number now belongs to another program: stale, never stopped.
        let safari = |_| {
            Some(Proc {
                program: "/Applications/Safari.app/Contents/MacOS/Safari".into(),
                cmdline: Some("Safari".into()),
            })
        };
        assert_eq!(judge(&d, Some(&pf(4242, &d)), safari), Leftover::Stale);
        // A postgres for another folder, or with another command line: never ours.
        assert_eq!(
            judge(&d, Some(&pf(4242, &other)), pg(cmd.clone())),
            Leftover::Unproven(4242)
        );
        assert_eq!(
            judge(
                &d,
                Some(&pf(4242, &d)),
                pg(Some("postgres -D /var/lib/pg".into()))
            ),
            Leftover::Unproven(4242)
        );
        // Windows names it postgres.exe and gives no command line: the file's folder is the proof.
        let win = |_| {
            Some(Proc {
                program: "postgres.exe".into(),
                cmdline: None,
            })
        };
        assert_eq!(judge(&d, Some(&pf(4242, &d)), win), Leftover::Ours(4242));
        // Our own number (the file outlived a reboot and the number came back as this app): stale.
        assert_eq!(
            judge(&d, Some(&pf(std::process::id(), &d)), pg(cmd)),
            Leftover::Stale
        );
        // The file's own format.
        std::fs::write(
            d.join("postmaster.pid"),
            format!("4242\n{}\n1700000000\n54381\n\n127.0.0.1\n", d.display()),
        )
        .expect("write");
        assert_eq!(read_pid_file(&d), Some(pf(4242, &d)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn never_5432() {
        assert_eq!(pick_port(Some(5432)).map(|p| p != 5432), Some(true));
        assert!(free_port(5430).is_some_and(|p| p != 5432));
    }

    /// On a real Postgres (GTM_PG_DIR or PG_BIN): start, a fast shutdown through pg_ctl (exit 0, "fast shutdown" in
    /// the weekday log), a wrong key told apart, a leftover from a "crash" proven ours and stopped, a stale pid file
    /// removed, and the password reset that the keys-lost recovery uses.
    #[tokio::test]
    async fn real_postgres_lifecycle() {
        let Some(bin) = test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        let root = std::env::temp_dir().join(format!("gtm-pg-life-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, logs) = (root.join("postgres"), root.join("logs"));
        let port = free_port(55710).expect("port");
        let go = |pw: &str| Start {
            bin: bin.clone(),
            data: data.clone(),
            port,
            password: pw.into(),
            logs: logs.clone(),
        };
        let mut pg = start(go("first-pw")).await.expect("start");
        assert!(read_pid_file(&data).is_some());
        pg.stop();
        assert!(pg.exited().is_some_and(|s| s.success()), "clean exit");
        let log: String = std::fs::read_dir(&logs)
            .expect("logs")
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
            .collect();
        assert!(log.contains("fast shutdown request"), "{log}");
        assert!(matches!(
            start(go("wrong")).await,
            Err(StartError::WrongKey)
        ));
        // A "crash": the app went away and its postgres kept running; the next start proves it's ours and stops it.
        let pg2 = start(go("first-pw")).await.expect("start again");
        let pid = read_pid_file(&data).expect("pid").pid;
        std::mem::forget(pg2);
        assert_eq!(
            judge(&data, read_pid_file(&data).as_ref(), probe),
            Leftover::Ours(pid)
        );
        stop_leftover(&bin, &data).expect("stopped");
        assert_ne!(
            judge(&data, read_pid_file(&data).as_ref(), probe),
            Leftover::Ours(pid)
        );
        // A pid file left by a power cut whose number is now another program's (this test): removed, start works.
        std::fs::write(
            data.join("postmaster.pid"),
            format!("{}\n{}\n0\n{port}\n", std::process::id(), data.display()),
        )
        .expect("write");
        stop_leftover(&bin, &data).expect("stale");
        assert!(!data.join("postmaster.pid").exists());
        // The keys-lost recovery: a new password opens the same data.
        reset_password(&bin, &data, "second-pw").expect("reset");
        let mut pg3 = start(go("second-pw"))
            .await
            .expect("start with the new password");
        pg3.stop();
        let _ = std::fs::remove_dir_all(&root);
    }
}
