//! `cargo xtask parity <group> [--keep]`: the side-by-side check of a group of ported actions and jobs against the
//! chat-first app (contracts/parity/README.md). Starts the app if it isn't running, builds Rust's server, then runs
//! contracts/parity/run.mjs, which does the presses and the comparing. Exit 2 means differences were found.

use std::{
    env, fs,
    path::Path,
    process::{self, Command},
};

use crate::oss;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn run(root: &Path) -> Result<()> {
    let args: Vec<String> = env::args().skip(2).collect();
    let keep = args.iter().any(|a| a == "--keep");
    let Some(group) = args.iter().find(|a| !a.starts_with("--")) else {
        return Err(
            "usage: cargo xtask parity <group> [--keep] (groups: folders in contracts/parity)"
                .into(),
        );
    };
    let dir = root.join("contracts/parity").join(group);
    if !dir.join("check.mjs").is_file() || !dir.join("seed.sql").is_file() {
        return Err(format!(
            "no check for {group:?}: expected {}/check.mjs and seed.sql",
            dir.display()
        )
        .into());
    }
    // One check at a time across every worktree: they share the app's database and its ports.
    let _lock = Lock::take()?;
    // Rust's side must be free; the app's ports are either its own copy (reused) or free (started here).
    if oss::listening(3662) {
        return Err(
            "port 3662 is in use: stop what's there first (Rust's side of the check runs on it)"
                .into(),
        );
    }
    let started = !oss::listening(oss::PA.web_port);
    if started {
        oss::up(root, oss::PA)?;
    }
    let target = env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let built = Command::new(cargo)
        .current_dir(root)
        .args(["build", "-q", "-p", "gtm-server"])
        .status()?;
    if !built.success() {
        return Err("building gtm-server failed".into());
    }
    let out = root.join(".dev/parity");
    fs::create_dir_all(&out)?;
    let status = Command::new("node")
        .current_dir(root)
        .arg(root.join("contracts/parity/run.mjs"))
        .arg(group)
        .env("PARITY_ROOT", root)
        .env("PARITY_PA", root.join(oss::PA.dir))
        .env("PARITY_BIN", target.join("debug/gtm-server"))
        .env("PARITY_OUT", &out)
        .status()?;
    if started && !keep {
        oss::down(root, oss::PA)?;
    }
    match status.code() {
        Some(0) => Ok(()),
        Some(2) => {
            drop(_lock);
            process::exit(2)
        }
        _ => Err(format!("the check didn't finish: see {}", out.display()).into()),
    }
}

/// The lock every worktree's check takes (in the main checkout's .dev, found through git's shared folder). A lock
/// left by a process that's gone is taken over.
struct Lock(std::path::PathBuf);
impl Lock {
    fn take() -> Result<Lock> {
        let out = Command::new("git")
            .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .output()?;
        let common = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        let dir = common.parent().unwrap_or(&common).join(".dev");
        fs::create_dir_all(&dir)?;
        let path = dir.join("parity.lock");
        let mut said = false;
        loop {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    use std::io::Write;
                    write!(f, "{}", process::id())?;
                    return Ok(Lock(path));
                }
                Err(_) => {
                    let pid = fs::read_to_string(&path).unwrap_or_default();
                    let alive = Command::new("kill")
                        .args(["-0", pid.trim()])
                        .stderr(std::process::Stdio::null())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    if !alive {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    if !said {
                        eprintln!(
                            "waiting for another side-by-side check (pid {}) to finish",
                            pid.trim()
                        );
                        said = true;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
