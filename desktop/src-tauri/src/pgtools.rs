//! The backup tools bundled next to the app's Postgres: pg_dump and pg_restore, built from the same PostgreSQL source
//! as the server (desktop/build-pg-tools.sh). Only the bundled copies are ever run, by absolute path, never one found
//! on the PATH: another version could write a copy this app can't read back, or not be there at all. The password
//! goes in the child's environment (PGPASSWORD), never on its command line, and the environment is otherwise cleared,
//! so nothing on this computer (PGHOST, PGSERVICE, ~/.pgpass via HOME) can point them at another database.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The app's own database.
pub const DB: &str = "pipeline";

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// The bundled Postgres folder, set once at start (main.rs).
pub fn set_dir(dir: &Path) {
    let _ = DIR.set(dir.to_owned());
}

pub fn dir() -> Option<&'static Path> {
    DIR.get().map(PathBuf::as_path)
}

/// A bundled tool: `<Postgres folder>/bin/<name>`, absolute, and there. Never searched for on the PATH.
pub fn tool(pg_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let p = crate::pg::exe(pg_dir, name);
    if !p.is_absolute() {
        return Err(format!("The app's {name} isn't at a full path"));
    }
    if !p.is_file() {
        return Err(format!("The app's {name} is missing"));
    }
    Ok(p)
}

/// Both tools are in this Postgres folder.
pub fn present(pg_dir: &Path) -> bool {
    tool(pg_dir, "pg_dump").is_ok() && tool(pg_dir, "pg_restore").is_ok()
}

fn command(exe: &Path, conn: Option<(u16, &str)>) -> Command {
    let mut c = Command::new(exe);
    c.env_clear();
    // Windows programs need these to start at all.
    for k in ["SystemRoot", "SYSTEMROOT", "TEMP", "TMP"] {
        if cfg!(windows)
            && let Some(v) = std::env::var_os(k)
        {
            c.env(k, v);
        }
    }
    c.env("PGCONNECT_TIMEOUT", "15")
        .env(
            "PGPASSFILE",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("PGSSLMODE", "disable")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some((port, password)) = conn {
        c.env("PGHOST", "127.0.0.1")
            .env("PGPORT", port.to_string())
            .env("PGUSER", "postgres")
            .env("PGPASSWORD", password);
    }
    c
}

fn run(name: &str, mut c: Command) -> Result<String, String> {
    let out = c.output().map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "{name}: {}",
        err.lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("failed")
            .trim()
    ))
}

/// The app's database as one portable file (pg_dump's custom format), written by the bundled pg_dump.
pub fn dump(pg_dir: &Path, port: u16, password: &str, out: &Path) -> Result<(), String> {
    let mut c = command(&tool(pg_dir, "pg_dump")?, Some((port, password)));
    c.args(["--format=custom", "--no-sync", "--dbname", DB, "--file"])
        .arg(out);
    run("pg_dump", c).map(|_| ())
}

/// The number of items in a portable file, read by the bundled pg_restore (it fails on a damaged file).
pub fn check(pg_dir: &Path, file: &Path) -> Result<usize, String> {
    let mut c = command(&tool(pg_dir, "pg_restore")?, None);
    c.arg("--list").arg(file).stdout(Stdio::piped());
    let list = run("pg_restore", c)?;
    let n = list
        .lines()
        .filter(|l| !l.starts_with(';') && !l.trim().is_empty())
        .count();
    if n == 0 {
        return Err("pg_restore: the portable copy is empty".into());
    }
    Ok(n)
}

/// Load a portable file into the (empty) app database with the bundled pg_restore; stops at the first error.
pub fn load(pg_dir: &Path, port: u16, password: &str, file: &Path) -> Result<(), String> {
    let mut c = command(&tool(pg_dir, "pg_restore")?, Some((port, password)));
    c.args(["--exit-on-error", "--single-transaction", "--dbname", DB])
        .arg(file);
    run("pg_restore", c).map(|_| ())
}

/// The major version of the bundled server ("18"), from `postgres --version`.
pub fn server_major(pg_dir: &Path) -> Option<String> {
    let out = Command::new(crate::pg::exe(pg_dir, "postgres"))
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let v = s.split_whitespace().last()?;
    Some(v.split('.').next()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bundled_tool_never_the_path() {
        // A folder without the tools: missing, even when a pg_dump is on the PATH.
        let empty = std::env::temp_dir().join(format!("gtm-pgtools-empty-{}", std::process::id()));
        std::fs::create_dir_all(empty.join("bin")).expect("dir");
        assert!(tool(&empty, "pg_dump").is_err());
        assert!(!present(&empty));
        // With them: the absolute path inside the folder.
        std::fs::write(crate::pg::exe(&empty, "pg_dump"), "x").expect("file");
        std::fs::write(crate::pg::exe(&empty, "pg_restore"), "x").expect("file");
        let p = tool(&empty, "pg_dump").expect("tool");
        assert!(p.is_absolute() && p.starts_with(&empty));
        assert!(present(&empty));
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn password_in_the_environment_not_the_arguments() {
        let c = command(Path::new("/bin/true"), Some((54999, "s3cret-pw")));
        assert!(
            c.get_args()
                .all(|a| !a.to_string_lossy().contains("s3cret-pw"))
        );
        let env: Vec<(String, String)> = c
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_string_lossy().into(), v?.to_string_lossy().into())))
            .collect();
        assert!(env.contains(&("PGPASSWORD".into(), "s3cret-pw".into())));
        assert!(env.contains(&("PGHOST".into(), "127.0.0.1".into())));
        // Nothing from this computer's environment except what is set here.
        assert!(env.iter().all(|(k, _)| k.starts_with("PG")
            || ["SystemRoot", "SYSTEMROOT", "TEMP", "TMP"].contains(&k.as_str())));
    }
}
