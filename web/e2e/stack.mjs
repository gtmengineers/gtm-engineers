// The app as the Mac app runs it, minus the window: the built gtm-server (server + worker) on a fresh empty data
// folder and a fresh Postgres, set up with the same settings the desktop shell gives it (desktop/src-tauri/src/main.rs),
// writing with the fake AI (tools/fake-ai) instead of the person's Claude Code. Used by the walks (e2e/*.spec.ts) and
// the memory test (tools/memory-test).
//
//   GTM_SERVER_BIN   the built server (default: $CARGO_TARGET_DIR or ../target, release first, then debug)
//   GTM_DESKTOP_BIN  the built desktop app, for its AI bridge (default: $CARGO_TARGET_DIR, desktop/src-tauri/target)
//   PG_BIN           Postgres's bin folder (default: pg_config --bindir)
//
// Every folder it makes is a gtm-testpg-<pid>-<port> temp folder with a watchdog, like the Rust tests' TempPg, so a
// killed walk leaves nothing running (and `cargo test` sweeps anything older).
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, rmSync, readFileSync, appendFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { randomBytes } from "node:crypto";

const WEB = resolve(dirname(new URL(import.meta.url).pathname), "..");
const ROOT = resolve(WEB, "..");
export const FAKE_AI = join(ROOT, "tools/fake-ai/fake-ai.mjs");
const OWNER = "me@gtm-engineers.local";

export function serverBin() {
  if (process.env.GTM_SERVER_BIN) return process.env.GTM_SERVER_BIN;
  const targets = [process.env.CARGO_TARGET_DIR, join(ROOT, "target")].filter(Boolean);
  for (const t of targets) for (const p of ["release", "debug"]) { const f = join(t, p, "gtm-server"); if (existsSync(f)) return f; }
  throw new Error("No built gtm-server: run `cargo build -p gtm-server` (or set GTM_SERVER_BIN)");
}
/** The desktop app's binary: its AI bridge (--bridge-only) is what starts Claude Code / Codex for each chat answer. */
export function desktopBin() {
  if (process.env.GTM_DESKTOP_BIN) return process.env.GTM_DESKTOP_BIN;
  const targets = [process.env.CARGO_TARGET_DIR, join(ROOT, "desktop/src-tauri/target"), join(ROOT, "target")].filter(Boolean);
  for (const t of targets) for (const p of ["debug", "release"]) { const f = join(t, p, "gtm-desktop"); if (existsSync(f)) return f; }
  throw new Error("No built gtm-desktop: run `cargo build` in desktop/src-tauri (or set GTM_DESKTOP_BIN)");
}
function pgBin() {
  if (process.env.PG_BIN) return process.env.PG_BIN;
  try { return execFileSync("pg_config", ["--bindir"], { encoding: "utf8" }).trim(); } catch { throw new Error("No Postgres: set PG_BIN to its bin folder"); }
}
export const freePort = () => new Promise((res, rej) => { const s = createServer(); s.listen(0, "127.0.0.1", () => { const p = s.address().port; s.close(() => res(p)); }); s.on("error", rej); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(fn, ms, what) {
  const t = Date.now();
  for (;;) { try { const v = await fn(); if (v) return v; } catch { /* not yet */ } if (Date.now() - t > ms) throw new Error(`${what}: not ready after ${ms} ms`); await sleep(150); }
}

export class Stack {
  constructor() { this.procs = {}; this.logs = []; }

  async start({ fault } = {}) {
    this.bin = serverBin(); this.pg = pgBin();
    const pgPort = await freePort();
    this.dir = join(tmpdir(), `gtm-testpg-${process.pid}-${pgPort}`);
    rmSync(this.dir, { recursive: true, force: true });
    mkdirSync(join(this.dir, "files"), { recursive: true }); mkdirSync(join(this.dir, "home"), { recursive: true });
    // The watchdog: when this process goes, stop everything it started and delete the folder.
    this.watchdog = spawn("/bin/sh", ["-c", `trap '' INT TERM HUP; while kill -0 "$1" 2>/dev/null; do sleep 1; done; for f in "$3"/*.pid; do [ -f "$f" ] && kill -TERM -"$(cat "$f")" 2>/dev/null; done; "$2" -D "$3/data" -m immediate -t 10 stop >/dev/null 2>&1; rm -rf "$3"`, "gtm-walk-watchdog", String(process.pid), join(this.pg, "pg_ctl"), this.dir], { detached: true, stdio: "ignore" });
    this.watchdog.unref();
    execFileSync(join(this.pg, "initdb"), ["-U", "postgres", "--auth=trust", "-E", "UTF8", "-D", join(this.dir, "data")], { stdio: "ignore" });
    execFileSync(join(this.pg, "pg_ctl"), ["-D", join(this.dir, "data"), "-o", `-p ${pgPort} -k ${this.dir} -c listen_addresses=127.0.0.1`, "-w", "-l", join(this.dir, "pg.log"), "start"], { stdio: "ignore" });
    // The default database (no psql needed to make another; the desktop uses its own one the same way).
    this.dbUrl = `postgres://postgres@127.0.0.1:${pgPort}/postgres`;
    // The fake AI: claude/codex shims (the Mac's AI list asks them) and its OpenAI-style API (what the server writes with).
    this.fakeHome = join(this.dir, "fake-ai"); this.fakeBin = join(this.dir, "fake-bin");
    execFileSync(process.execPath, [FAKE_AI, "install", this.fakeBin, "--home", this.fakeHome], { stdio: "ignore" });
    if (fault) execFileSync(process.execPath, [FAKE_AI, "fault", fault, "--home", this.fakeHome]);
    const ai = this.spawn("fake-ai", process.execPath, [FAKE_AI, "serve", "--port", "0", "--home", this.fakeHome, "--bin", this.fakeBin], process.env);
    this.aiBase = await until(() => { const m = /ready on (http:\S+)\/v1/.exec(this.log("fake-ai")); return m && m[1]; }, 10_000, "fake AI");
    void ai;
    // The app's own AI bridge (the desktop binary, no window): each chat answer is one run of the CLI it finds on
    // PATH, here the fake claude / codex, which call the app's tools over MCP and resume their sessions like the
    // real ones. fake-ai's API stays for its controls (__fault, __calls, __script).
    this.desktop = desktopBin();
    this.bridgeToken = randomBytes(24).toString("hex");
    this.bridgePort = await freePort();
    mkdirSync(join(this.dir, "desktop"), { recursive: true });
    this.bridgeEnv = { PATH: `${this.fakeBin}:/usr/bin:/bin`, HOME: join(this.dir, "home"), LANG: "en_US.UTF-8", TMPDIR: tmpdir(),
      GTM_BRIDGE_TOKEN: this.bridgeToken, GTM_BRIDGE_PORT: String(this.bridgePort) };
    await this.startBridge();
    this.port = await freePort();
    this.base = `http://127.0.0.1:${this.port}`;
    this.pairCode = randomBytes(24).toString("hex");
    const key = () => randomBytes(32).toString("hex");
    this.env = {
      PATH: `${this.fakeBin}:${process.env.PATH}`, HOME: join(this.dir, "home"), LANG: "en_US.UTF-8",
      DATABASE_URL: this.dbUrl, APP_URL: this.base, PORT: String(this.port), SCREENS: "rust", RUST_ROUTES: "all", UPSTREAM: "off",
      NODE_ENV: "production", UPLOADS_DIR: join(this.dir, "files"), MIGRATIONS_DIR: join(ROOT, "migrations"),
      AUTH_MODE: "local", APP_MODE: "live", ADMIN_EMAILS: OWNER, PAIR_CODE: this.pairCode, COMPANY_NAME: "My company",
      DESKTOP_LOCAL: "1", GTM_DESKTOP: "1", GTM_RUN_MODE: "desktop", GTM_TELEMETRY: "off",
      AI_BASE_URL: `${this.bridgeBase}/v1`, AI_API_KEY: this.bridgeToken, AI_MODEL: "auto", AI_MODEL_FAST: "auto-fast",
      SEAL_MASTER_KEY: key(), ABM_SECRET_KEY: key(), ABM_TAG_SECRET: key(), GEN_KEYS_SECRET: key(), SHARED_SALT: key(),
      CONNECTIONS_SECRET_KEY: key(), X_TOKEN_KEY: key(),
    };
    execFileSync(this.bin, ["migrate"], { env: this.env, stdio: ["ignore", "ignore", "pipe"] });
    await this.startServer();
    this.startWorker();
    return this;
  }

  spawn(name, cmd, args, env) {
    const p = spawn(cmd, args, { env, stdio: ["ignore", "pipe", "pipe"], detached: true });
    const f = join(this.dir, `${name}.log`);
    const add = (d) => appendFileSync(f, d);
    p.stdout.on("data", add); p.stderr.on("data", add);
    appendFileSync(join(this.dir, `${name}.pid`), "");
    execFileSync("/bin/sh", ["-c", `echo ${p.pid} > "${join(this.dir, `${name}.pid`)}"`]);
    this.procs[name] = p;
    return p;
  }
  log(name) { try { return readFileSync(join(this.dir, `${name}.log`), "utf8"); } catch { return ""; } }

  async startBridge() {
    const before = (this.log("bridge").match(/ai bridge ready/g) || []).length;
    this.spawn("bridge", this.desktop, ["--bridge-only", `--data=${join(this.dir, "desktop")}`], this.bridgeEnv);
    this.bridgeBase = `http://127.0.0.1:${this.bridgePort}`;
    await until(() => (this.log("bridge").match(/ai bridge ready/g) || []).length > before, 15_000, "AI bridge");
  }
  /** Which AI the app uses (the Mac app's AI menu): "auto", "claude:", "codex:". */
  setAi(choice) { writeFileSync(join(this.dir, "desktop", "ai-choice.json"), JSON.stringify({ choice })); }

  /** Server and worker in one process, as the desktop app runs them (a chat run's tool token lives in that process). */
  async startServer() {
    this.spawn("server", this.bin, ["desktop"], this.env);
    await until(async () => (await fetch(`${this.base}/api/health`)).ok, 30_000, "server");
  }
  startWorker() { /* in the server's process (startServer) */ }

  /** Stops a process: TERM (a normal quit) or KILL (a crash). Waits until it's gone. */
  async stopProc(name, signal = "SIGTERM") {
    const p = this.procs[name]; if (!p || p.exitCode !== null || p.signalCode) return;
    const gone = new Promise((r) => p.once("exit", r));
    try { process.kill(-p.pid, signal); } catch { try { p.kill(signal); } catch { /* gone */ } }
    await Promise.race([gone, sleep(15_000)]);
    if (p.exitCode === null && !p.signalCode) { try { process.kill(-p.pid, "SIGKILL"); } catch { /* gone */ } await gone; }
  }
  /** A restart of the app: server and worker stop (TERM, or KILL for a crash) and start again on the same data. */
  async restart({ crash = false } = {}) {
    const sig = crash ? "SIGKILL" : "SIGTERM";
    await Promise.all([this.stopProc("server", sig), this.stopProc("worker", sig), this.stopProc("bridge", sig)]);
    await this.startBridge(); await this.startServer(); this.startWorker();
  }
  /** `only`: words of the ask it is for (else the next AI call of any kind takes it). */
  async fault(name, times, delayMs, only) {
    await fetch(`${this.aiBase}/__fault`, { method: "POST", body: JSON.stringify({ fault: name, times, delayMs, only }) });
  }
  async aiCalls() { return (await (await fetch(`${this.aiBase}/__calls`)).json()).calls; }
  async aiList() { return (await fetch(`${this.aiBase}/__ai/list`)).json(); }

  /** A signed-in cookie for the owner (the pairing code, as the desktop window signs in). */
  async cookie() {
    if (this._cookie) return this._cookie;
    const r = await fetch(`${this.base}/api/auth/pair`, { method: "POST", headers: { "content-type": "application/json", origin: this.base }, body: JSON.stringify({ code: this.pairCode }) });
    if (!r.ok) throw new Error(`pair sign-in: ${r.status} ${await r.text()}`);
    this._cookie = (r.headers.getSetCookie?.() ?? [r.headers.get("set-cookie")]).filter(Boolean).map((c) => c.split(";")[0]).join("; ");
    return this._cookie;
  }
  async api(method, path, body) {
    const r = await fetch(this.base + path, { method, headers: { cookie: await this.cookie(), "content-type": "application/json", accept: "application/json", origin: this.base }, body: body === undefined ? undefined : JSON.stringify(body) });
    const t = await r.text(); let j; try { j = JSON.parse(t); } catch { j = t; }
    return { status: r.status, body: j };
  }
  action(name, body) { return this.api("POST", `/api/a/${name}`, body); }
  view(name, q = {}) { return this.api("GET", `/api/v/${name}?${new URLSearchParams(q)}`); }

  async stop() {
    for (const n of Object.keys(this.procs)) await this.stopProc(n, "SIGTERM");
    try { execFileSync(join(this.pg, "pg_ctl"), ["-D", join(this.dir, "data"), "-m", "immediate", "-t", "10", "stop"], { stdio: "ignore" }); } catch { /* already */ }
    if (!process.env.WALK_KEEP) rmSync(this.dir, { recursive: true, force: true });
    try { process.kill(-this.watchdog.pid, "SIGKILL"); } catch { /* gone */ }
  }
}
