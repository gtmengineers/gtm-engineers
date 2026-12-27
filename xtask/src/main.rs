//! Local development supervisor and source inventory tasks.
mod oss;
mod parity;
mod record;
mod replay;
mod routes;
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{self, Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const TICK: Duration = Duration::from_millis(200);

fn port(value: Option<&str>, default: u16) -> Result<u16> {
    match value {
        None => Ok(default),
        Some(value) => match value.parse::<u16>() {
            Ok(value) if value != 0 => Ok(value),
            _ => Err(format!("invalid port {value:?}: expected 1..65535").into()),
        },
    }
}
fn env_port(name: &str, default: u16) -> Result<u16> {
    port(env::var(name).ok().as_deref(), default)
}
fn parse_pid(value: &str) -> Result<u32> {
    match value.trim().parse::<u32>() {
        Ok(pid) if pid > 1 && pid <= i32::MAX as u32 => Ok(pid),
        _ => Err(format!("invalid pid: {value:?}").into()),
    }
}
fn ours(root: &Path, cwd: &str) -> bool {
    cwd.lines()
        .filter_map(|line| line.strip_prefix('n'))
        .any(|cwd| {
            let path = Path::new(cwd);
            !path
                .components()
                .any(|part| part == std::path::Component::ParentDir)
                && path.starts_with(root)
        })
}
fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if !out.status.success() && !out.stdout.is_empty() {
        return Err(format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn command(pid: u32) -> Result<String> {
    output("ps", &["-p", &pid.to_string(), "-o", "command="])
}
fn cwd_ours(root: &Path, pid: u32) -> Result<bool> {
    Ok(ours(
        root,
        &output("lsof", &["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])?,
    ))
}
fn matches(name: &str, cmd: &str) -> bool {
    let words: Vec<_> = cmd.split_whitespace().collect();
    let executable = words
        .first()
        .and_then(|s| Path::new(s).file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("");
    match name {
        "server" => {
            executable == "gtm-server"
                || (executable == "cargo" && cmd.contains("run -p gtm-server"))
        }
        "web" => (executable == "npm" && cmd.contains("run dev")) || cmd.starts_with("npm run dev"),
        "initdb" => executable == "initdb" && cmd.contains(".pgdata"),
        "postgres" => executable == "postgres" && cmd.contains(".pgdata"),
        "supervisor" => executable == "xtask" && cmd.contains("__supervise"),
        _ => false,
    }
}
fn signal(pid: u32, group: bool, sig: &str) -> Result<()> {
    let target = if group {
        format!("-{pid}")
    } else {
        pid.to_string()
    };
    Command::new("kill")
        .args([sig, "--", &target])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(())
}
fn terminate(pid: u32, group: bool) -> Result<()> {
    let original = command(pid)?;
    if original.is_empty() {
        return Ok(());
    }
    signal(pid, group, "-TERM")?;
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until && command(pid)? == original {
        thread::sleep(TICK);
    }
    // The leader may be gone while children it started in the group are not: always sweep the group.
    if group || command(pid)? == original {
        signal(pid, group, "-KILL")?;
    }
    Ok(())
}
fn pg_bin(root: &Path, announce: bool) -> Result<Option<PathBuf>> {
    let explicit = env::var_os("PG_BIN");
    let bin = explicit.clone().map(PathBuf::from).unwrap_or_else(|| {
        root.join("../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin")
    });
    if ["initdb", "pg_ctl", "postgres"]
        .iter()
        .all(|name| bin.join(name).is_file())
    {
        Ok(Some(fs::canonicalize(bin)?))
    } else if explicit.is_some() {
        if announce {
            println!("Postgres skipped: PG_BIN does not contain initdb, pg_ctl and postgres");
        }
        Ok(None)
    } else {
        if announce {
            println!("Postgres skipped: embedded Postgres binaries were not found");
        }
        Ok(None)
    }
}
fn pg_stop(root: &Path, bin: &Path) -> Result<()> {
    let status = Command::new(bin.join("pg_ctl"))
        .current_dir(root)
        .args(["stop", "-m", "fast", "-t", "5", "-D", ".pgdata"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        return Err("pg_ctl stop failed".into());
    }
    println!("Stopped Postgres");
    Ok(())
}
fn stop(root: &Path, ports: &[u16], bin: Option<&Path>) -> Result<()> {
    let pids = root.join(".dev/pids");
    if pids.exists() {
        for entry in fs::read_dir(&pids)? {
            let path = entry?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("pid") {
                continue;
            }
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let pid = parse_pid(&fs::read_to_string(&path)?)?;
            let cmd = command(pid)?;
            if !cmd.is_empty() {
                if matches(name, &cmd) && cwd_ours(root, pid)? {
                    if name == "postgres"
                        && let Some(bin) = bin
                    {
                        if pg_stop(root, bin).is_err() {
                            terminate(pid, true)?;
                        }
                    } else {
                        terminate(pid, true)?;
                    }
                    println!("Stopped {name} (pid {pid})");
                } else {
                    println!("Left pid {pid} alone: {cmd}");
                }
            }
            fs::remove_file(path)?;
        }
    }
    for port in ports {
        let listeners = output("lsof", &["-t", &format!("-iTCP:{port}"), "-sTCP:LISTEN"])?;
        for line in listeners.lines() {
            let pid = parse_pid(line)?;
            let cmd = command(pid)?;
            if cwd_ours(root, pid)? {
                terminate(pid, false)?;
                println!("Stopped listener on {port} (pid {pid})");
            } else {
                println!("Left listener on {port} alone: pid {pid} {cmd}");
            }
        }
    }
    let postmaster = root.join(".pgdata/postmaster.pid");
    if postmaster.exists() {
        let content = fs::read_to_string(postmaster)?;
        let pid = parse_pid(content.lines().next().unwrap_or(""))?;
        if matches("postgres", &command(pid)?) && cwd_ours(root, pid)? {
            if let Some(bin) = bin {
                pg_stop(root, bin)?;
            } else {
                terminate(pid, false)?;
                println!("Stopped Postgres (pid {pid})");
            }
        }
    }
    Ok(())
}

struct Service {
    name: &'static str,
    child: Child,
}
struct Supervisor {
    root: PathBuf,
    bin: Option<PathBuf>,
    services: Vec<Service>,
    /// Set when the foreground xtask is gone (its end of our stdin pipe closed).
    orphaned: Arc<AtomicBool>,
}
impl Supervisor {
    fn spawn(&mut self, name: &'static str, cmd: &mut Command, stream: bool) -> Result<()> {
        cmd.process_group(0);
        if stream {
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("could not start {name}: {e}"))?;
        self.services.push(Service { name, child });
        let service = self.services.last_mut().ok_or("missing spawned service")?;
        fs::write(
            self.root.join(format!(".dev/pids/{name}.pid")),
            service.child.id().to_string(),
        )?;
        if stream {
            if let Some(out) = service.child.stdout.take() {
                prefix(name, out);
            }
            if let Some(err) = service.child.stderr.take() {
                prefix(name, err);
            }
        }
        Ok(())
    }
    fn check(&mut self) -> Result<()> {
        if self.orphaned.load(Ordering::Relaxed) {
            return Err("foreground xtask exited; stopping services".into());
        }
        for service in &mut self.services {
            if let Some(status) = service.child.try_wait()? {
                return Err(format!("{} exited ({status})", service.name).into());
            }
        }
        Ok(())
    }
    fn wait_ready(&mut self, port: u16, health: bool, seconds: u64) -> Result<()> {
        let until = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < until {
            self.check()?;
            if ready(port, health) {
                return Ok(());
            }
            thread::sleep(TICK);
        }
        Err(format!(
            "timed out after {seconds}s waiting for port {port}{}",
            if health { " /api/health HTTP 200" } else { "" }
        )
        .into())
    }
}
impl Drop for Supervisor {
    fn drop(&mut self) {
        for service in self.services.iter_mut().rev() {
            if service.name == "postgres"
                && let Some(bin) = &self.bin
                && let Err(e) = pg_stop(&self.root, bin)
            {
                eprintln!("{e}");
            }
            // Signal the entire owned group, including npm/cargo descendants after their leader exits.
            let _ = signal(service.child.id(), true, "-TERM");
        }
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            for service in &mut self.services {
                let _ = service.child.try_wait();
            }
            thread::sleep(TICK);
        }
        for service in &mut self.services {
            let _ = signal(service.child.id(), true, "-KILL");
            let _ = service.child.wait();
            let _ = fs::remove_file(self.root.join(format!(".dev/pids/{}.pid", service.name)));
        }
        let _ = fs::remove_file(self.root.join(".dev/pids/supervisor.pid"));
    }
}
fn prefix(name: &'static str, reader: impl Read + Send + 'static) {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            match line {
                Ok(line) => println!("[{name}] {line}"),
                Err(e) => {
                    eprintln!("[{name}] output error: {e}");
                    break;
                }
            }
        }
    });
}
fn ready(port: u16, health: bool) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut tcp) = TcpStream::connect_timeout(&addr, Duration::from_millis(200)) else {
        return false;
    };
    if !health {
        return true;
    }
    let timeout = Some(Duration::from_millis(300));
    if tcp.set_read_timeout(timeout).is_err() || tcp.set_write_timeout(timeout).is_err() {
        return false;
    }
    if tcp
        .write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut line = String::new();
    BufReader::new(tcp).read_line(&mut line).is_ok()
        && matches!(line.split_whitespace().nth(1), Some("200"))
}
/// The cargo that ran us (cargo sets CARGO for every program it runs), else ~/.cargo/bin/cargo, else PATH.
fn cargo_bin() -> PathBuf {
    if let Some(cargo) = env::var_os("CARGO") {
        return PathBuf::from(cargo);
    }
    let home = env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo/bin/cargo"));
    match home {
        Some(path) if path.is_file() => path,
        _ => PathBuf::from("cargo"),
    }
}
fn supervise(root: PathBuf, ports: [u16; 3], bin: Option<PathBuf>) -> Result<()> {
    // The foreground xtask holds the write end of our stdin. Ctrl-C ends it, the pipe closes, the read returns,
    // and we stop everything. No polling of the parent.
    let orphaned = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&orphaned);
    thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        flag.store(true, Ordering::Relaxed);
    });
    let mut supervisor = Supervisor {
        root: root.clone(),
        bin: bin.clone(),
        services: Vec::new(),
        orphaned,
    };
    fs::write(
        root.join(".dev/pids/supervisor.pid"),
        process::id().to_string(),
    )?;
    if let Some(bin) = bin {
        if !root.join(".pgdata/PG_VERSION").exists() {
            let mut init = Command::new(bin.join("initdb"));
            init.current_dir(&root).args([
                "-D",
                ".pgdata",
                "-U",
                "postgres",
                "--auth=trust",
                "-E",
                "UTF8",
            ]);
            supervisor.spawn("initdb", &mut init, true)?;
            loop {
                if supervisor.orphaned.load(Ordering::Relaxed) {
                    return Err("foreground xtask exited during initdb".into());
                }
                let service = supervisor.services.last_mut().ok_or("missing initdb")?;
                if let Some(status) = service.child.try_wait()? {
                    if !status.success() {
                        return Err(format!("initdb failed: {status}").into());
                    }
                    break;
                }
                thread::sleep(TICK);
            }
            supervisor.services.pop();
            fs::remove_file(root.join(".dev/pids/initdb.pid"))?;
        }
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join(".dev/postgres.log"))?;
        let mut pg = Command::new(bin.join("postgres"));
        pg.current_dir(&root)
            .args([
                "-D",
                ".pgdata",
                "-h",
                "127.0.0.1",
                "-p",
                &ports[1].to_string(),
            ])
            .stdout(log.try_clone()?)
            .stderr(log);
        supervisor.spawn("postgres", &mut pg, false)?;
        supervisor.wait_ready(ports[1], false, 15)?;
    }
    let mut server = Command::new(cargo_bin());
    server
        .current_dir(&root)
        .args(["run", "-p", "gtm-server"])
        .env("PORT", ports[0].to_string());
    if supervisor.bin.is_some() {
        server.env(
            "DATABASE_URL",
            format!("postgres://postgres@127.0.0.1:{}/postgres", ports[1]),
        );
    }
    supervisor.spawn("server", &mut server, true)?;
    supervisor.wait_ready(ports[0], true, 120)?;
    if root.join("web/package.json").exists() {
        let mut web = Command::new("npm");
        web.current_dir(root.join("web")).args([
            "run",
            "dev",
            "--",
            "--port",
            &ports[2].to_string(),
            "--strictPort",
        ]);
        supervisor.spawn("web", &mut web, true)?;
        println!("Web: http://127.0.0.1:{}", ports[2]);
    } else {
        println!("Web skipped: web/package.json is missing (web/ comes in stage 6)");
    }
    println!("Server: http://127.0.0.1:{}", ports[0]);
    if supervisor.bin.is_some() {
        println!(
            "Postgres: postgres://postgres@127.0.0.1:{}/postgres",
            ports[1]
        );
    }
    loop {
        supervisor.check()?;
        thread::sleep(TICK);
    }
}
fn run() -> Result<()> {
    let root = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))?;
    if env::args().nth(1).as_deref() == Some("record") {
        return record::run();
    }
    if env::args().nth(1).as_deref() == Some("replay") {
        return replay::run(&root);
    }
    if env::args().nth(1).as_deref() == Some("parity") {
        return parity::run(&root);
    }
    if env::args().nth(1).as_deref() == Some("routes") {
        return routes::run(&root);
    }
    if let Some(which) = env::args().nth(1).filter(|a| a == "oss" || a == "pa") {
        let app = if which == "pa" { oss::PA } else { oss::OSS };
        return match env::args().nth(2).as_deref() {
            Some("up") => oss::up(&root, app),
            Some("down") => oss::down(&root, app),
            Some("reset") => oss::reset(&root, app),
            Some("status") => oss::status(&root, app),
            _ => Err("usage: cargo xtask <oss|pa> <up|down|reset|status>".into()),
        };
    }
    let ports = [
        env_port("SERVER_PORT", 3500)?,
        env_port("PG_PORT", 54361)?,
        env_port("WEB_PORT", 5173)?,
    ];
    let args: Vec<_> = env::args().collect();
    let action = args.get(1).map(String::as_str).unwrap_or("");
    if !matches!(action, "dev" | "stop" | "__supervise") {
        return Err("usage: cargo xtask <dev|stop|routes|oss|pa|parity|replay|record> (SERVER_PORT, PG_PORT, WEB_PORT, PG_BIN override defaults)".into());
    }
    let bin = pg_bin(&root, action == "dev")?;
    if action == "__supervise" {
        return supervise(root, ports, bin);
    }
    stop(&root, &ports, bin.as_deref())?;
    if action == "stop" {
        return Ok(());
    }
    fs::create_dir_all(root.join(".dev/pids"))?;
    // Ctrl-C kills this foreground process. The supervisor is in its own process group, so it survives the
    // signal, sees its stdin close and tears down every service group, without unsafe signal handlers.
    let mut supervisor = Command::new(env::current_exe()?)
        .current_dir(root)
        .arg("__supervise")
        .stdin(Stdio::piped())
        .process_group(0)
        .spawn()?;
    // Kept open until this process ends; its closing is the supervisor's signal to stop.
    let _pipe = supervisor.stdin.take();
    let status = supervisor.wait()?;
    if !status.success() {
        return Err(format!("development supervisor exited: {status}").into());
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("xtask: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pid_files() {
        assert_eq!(parse_pid(" 123\n").ok(), Some(123));
        for value in ["", "0", "1", "-5", "abc", "12\n34", "4294967295"] {
            assert!(parse_pid(value).is_err());
        }
    }
    #[test]
    fn ports() {
        assert_eq!(port(None, 3500).ok(), Some(3500));
        assert_eq!(port(Some("54362"), 54361).ok(), Some(54362));
        for value in ["", "0", "65536", "abc"] {
            assert!(port(Some(value), 3500).is_err());
        }
    }
    #[test]
    fn ownership() {
        let root = Path::new("/repo/app");
        assert!(ours(root, "p123\nn/repo/app\n"));
        assert!(ours(root, "n/repo/app/web"));
        assert!(ours(root, "n/repo/app/.pgdata"));
        assert!(!ours(root, "n/repo/app-other"));
        assert!(!ours(root, "n/other/web"));
        assert!(!ours(root, ""));
    }
    #[test]
    fn process_identity() {
        assert!(matches("server", "/opt/bin/cargo run -p gtm-server"));
        assert!(matches("server", "target/debug/gtm-server"));
        assert!(!matches("server", "echo cargo run -p gtm-server"));
        assert!(!matches("postgres", "/bin/postgres -D /other/data"));
    }
}
