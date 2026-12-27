//! `cargo xtask oss up | down | reset | status`: the original Node app in `.oss-ref/`, for
//! recording and for the baseline soak. `cargo xtask pa …`: the same for the chat-first app in `.pa-ref/`
//! (the chat-first reference app), run as its desktop app runs it (local sign-in, live mode), with mock data. Unlike `dev`, it runs detached (so a 24 h soak survives this terminal),
//! one copy only: `up` stops any earlier copy first. Production mode (`next start`), local mode (no sign-in),
//! mock outside data, heap snapshots on SIGUSR2 into `.dev/heap/`.

use std::{
    env, fs,
    net::{SocketAddr, TcpStream},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const WEB_PORT: u16 = 3600;
pub const PG_PORT: u16 = 54371;

/// Which Node app: the open-source copy (`oss`) or the chat-first app (`pa`).
#[derive(Clone, Copy)]
pub struct App {
    pub name: &'static str,
    pub dir: &'static str,
    pub web_port: u16,
    pub pg_port: u16,
    /// Settings on top of the shared ones (mock data, empty HOME, its own database).
    pub env: &'static [(&'static str, &'static str)],
    /// Scripts run after the migrations, as the app's own installer does.
    pub setup: &'static [&'static str],
}

pub const OSS: App = App {
    name: "oss",
    dir: ".oss-ref",
    web_port: WEB_PORT,
    pg_port: PG_PORT,
    env: &[],
    setup: &[],
};
/// As `desktop/local.js` starts it (AUTH_MODE local, APP_MODE live), except: mock data, the demo writer (no Claude
/// Code runs), no tunnel. Ports 3660/54391 (3650 and 54371 belong to other copies).
pub const PA: App = App {
    name: "pa",
    dir: ".pa-ref",
    web_port: 3660,
    pg_port: 54391,
    env: &[
        ("AUTH_MODE", "local"),
        ("APP_MODE", "live"),
        ("NODE_ENV", "production"),
        ("APP_URL", "http://127.0.0.1:3660"),
        ("ADMIN_EMAILS", "owner@example.com"),
        ("COMPANY_NAME", "My company"),
        ("DESKTOP_LOCAL", "1"),
        ("GTM_DESKTOP", "1"),
        ("ABM_SECRET_KEY", "replay-abm-secret-key-0000000000000000"),
        ("GEN_KEYS_SECRET", "replay-gen-keys-secret-00000000000000"),
        ("WRITER", "demo"),
        // No mail server here: the sign-in link comes back on screen (the recorder signs in as the owner with it).
        ("SIGNIN_LINK_ON_SCREEN", "1"),
    ],
    // desktop/local.js: the first company and its owner (ADMIN_EMAILS) after the migrations.
    setup: &["pipeline/b/bootstrap.ts"],
};

impl App {
    fn names(&self) -> [String; 2] {
        [
            format!("{}-web", self.name),
            format!("{}-worker", self.name),
        ]
    }
    fn database_url(&self) -> String {
        format!("postgres://postgres@127.0.0.1:{}/pipeline", self.pg_port)
    }
}

fn pg_bin(root: &Path) -> Result<PathBuf> {
    let bin = env::var_os("PG_BIN").map(PathBuf::from).unwrap_or_else(|| {
        root.join("../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin")
    });
    if ["initdb", "pg_ctl", "postgres"]
        .iter()
        .all(|n| bin.join(n).is_file())
    {
        Ok(bin)
    } else {
        Err(format!(
            "Postgres binaries not found in {} (set PG_BIN)",
            bin.display()
        )
        .into())
    }
}

fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn listening(port: u16) -> bool {
    TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(200),
    )
    .is_ok()
}

fn run(cmd: &mut Command, what: &str) -> Result<()> {
    let out = cmd.output().map_err(|e| format!("{what}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{what} failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(())
}

pub fn down(root: &Path, app: App) -> Result<()> {
    let dev = root.join(".dev");
    for name in app.names() {
        let file = dev.join(format!("{name}.pid"));
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        if let Ok(pid) = text.trim().parse::<u32>()
            && pid > 1
            && alive(pid)
        {
            // Each was started as its own process group: stop the whole group (npm/tsx/next children too).
            let group = format!("-{pid}");
            let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
            let until = Instant::now() + Duration::from_secs(8);
            while alive(pid) && Instant::now() < until {
                thread::sleep(Duration::from_millis(200));
            }
            let _ = Command::new("kill")
                .args(["-KILL", "--", &group])
                .stderr(Stdio::null())
                .status();
            println!("Stopped {name} (pid {pid})");
        }
        let _ = fs::remove_file(file);
    }
    let data = dev.join(format!("{}-pg", app.name));
    if data.join("postmaster.pid").exists() {
        let bin = pg_bin(root)?;
        run(
            Command::new(bin.join("pg_ctl"))
                .args(["stop", "-m", "fast", "-w", "-D"])
                .arg(&data),
            "pg_ctl stop",
        )?;
        println!("Stopped Postgres (port {})", app.pg_port);
    }
    Ok(())
}

pub fn reset(root: &Path, app: App) -> Result<()> {
    down(root, app)?;
    for dir in [
        root.join(format!(".dev/{}-pg", app.name)),
        root.join(app.dir).join(".uploads"),
    ] {
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
            println!("Removed {}", dir.display());
        }
    }
    Ok(())
}

pub fn up(root: &Path, app: App) -> Result<()> {
    let oss = root.join(app.dir);
    if !oss.join(".next/BUILD_ID").exists() {
        return Err(format!(
            "`{}` is not built: run `npx next build` in it first",
            app.dir
        )
        .into());
    }
    down(root, app)?;
    let (web_port, pg_port) = (app.web_port, app.pg_port);
    for port in [web_port, pg_port] {
        if listening(port) {
            return Err(format!("port {port} is in use by something else; stop it first").into());
        }
    }
    let dev = root.join(".dev");
    fs::create_dir_all(dev.join("heap"))?;
    let home = dev.join(format!("{}-home", app.name));
    fs::create_dir_all(&home)?;
    let bin = pg_bin(root)?;
    let data = dev.join(format!("{}-pg", app.name));
    if !data.join("PG_VERSION").exists() {
        run(
            Command::new(bin.join("initdb")).arg("-D").arg(&data).args([
                "-U",
                "postgres",
                "--auth=trust",
                "-E",
                "UTF8",
            ]),
            "initdb",
        )?;
    }
    run(
        Command::new(bin.join("pg_ctl"))
            .arg("-D")
            .arg(&data)
            .args(["-o", &format!("-h 127.0.0.1 -p {pg_port}"), "-l"])
            .arg(dev.join(format!("{}-pg.log", app.name)))
            .args(["-w", "start"]),
        "pg_ctl start",
    )?;
    // No createdb in the embedded binaries: use the app's own `pg` client.
    let create = format!(
        "const {{Client}}=require('pg');(async()=>{{const c=new Client({{connectionString:'postgres://postgres@127.0.0.1:{pg_port}/postgres'}});await c.connect();const r=await c.query(\"select 1 from pg_database where datname='pipeline'\");if(!r.rowCount)await c.query('create database pipeline');await c.end()}})().catch(e=>{{console.error(e.message);process.exit(1)}})"
    );
    run(
        Command::new("node")
            .current_dir(&oss)
            // Nothing from this shell (API keys!) reaches the app: only PATH and what is set below.
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &home)
            .args(["-e", &create]),
        "create database",
    )?;
    run(
        Command::new("npx")
            .current_dir(&oss)
            // Nothing from this shell (API keys!) reaches the app: only PATH and what is set below.
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &home)
            .args(["tsx", "pipeline/migrate.ts"])
            .envs(app.env.iter().copied())
            .env("DATABASE_URL", app.database_url()),
        "migrate",
    )?;
    for script in app.setup {
        run(
            Command::new("npx")
                .current_dir(&oss)
                .env_clear()
                .env("PATH", env::var_os("PATH").unwrap_or_default())
                .env("HOME", &home)
                .args(["tsx", script])
                .envs(app.env.iter().copied())
                .env("DATABASE_URL", app.database_url()),
            script,
        )?;
    }

    let heap = format!(
        "--heapsnapshot-signal=SIGUSR2 --diagnostic-dir={}",
        dev.join("heap").display()
    );
    let start = |name: &str, args: &[&str]| -> Result<u32> {
        let log = fs::File::create(dev.join(format!("{name}.log")))?;
        let child = Command::new(args[0])
            .args(&args[1..])
            .current_dir(&oss)
            // Nothing from this shell (API keys!) reaches the app: only PATH and what is set below.
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &home)
            .env("DATABASE_URL", app.database_url())
            .envs(app.env.iter().copied())
            .env("QUEUE_MODE", "graphile")
            .env("PROVIDER_MODE", "mock")
            .env("NEXT_TELEMETRY_DISABLED", "1")
            .env("NODE_OPTIONS", &heap)
            // HOME is empty on purpose: the app falls back to sign-ins it finds there (e.g. ~/.treg/config.json),
            // which would make real, paid provider calls despite PROVIDER_MODE=mock.
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .process_group(0)
            .spawn()
            .map_err(|e| format!("could not start {name}: {e}"))?;
        let pid = child.id();
        fs::write(dev.join(format!("{name}.pid")), pid.to_string())?;
        // Detached on purpose: `down` stops it by its pid file.
        std::mem::forget(child);
        Ok(pid)
    };
    let [web_name, worker_name] = app.names();
    let worker = start(
        &worker_name,
        &["node", "node_modules/.bin/tsx", "pipeline/worker.ts"],
    )?;
    let port = web_port.to_string();
    let web = start(
        &web_name,
        &[
            "node",
            "node_modules/next/dist/bin/next",
            "start",
            "--port",
            &port,
        ],
    )?;

    let until = Instant::now() + Duration::from_secs(90);
    while !listening(web_port) {
        if Instant::now() > until {
            return Err(format!(
                "the app did not open port {web_port} in 90 s: see .dev/{web_name}.log"
            )
            .into());
        }
        if !alive(web) {
            return Err(format!("the web server exited: see .dev/{web_name}.log").into());
        }
        thread::sleep(Duration::from_millis(300));
    }
    println!(
        "{} app: http://127.0.0.1:{web_port} (web pid {web}, worker pid {worker})",
        app.name
    );
    println!("Postgres: {}", app.database_url());
    println!("Heap snapshots: kill -USR2 <pid> → .dev/heap/");
    Ok(())
}

pub fn status(root: &Path, app: App) -> Result<()> {
    for name in app.names() {
        let pid = fs::read_to_string(root.join(format!(".dev/{name}.pid")))
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok());
        match pid {
            Some(pid) if alive(pid) => println!("{name}: running (pid {pid})"),
            _ => println!("{name}: stopped"),
        }
    }
    println!(
        "postgres: {}",
        if listening(app.pg_port) {
            "running"
        } else {
            "stopped"
        }
    );
    Ok(())
}
